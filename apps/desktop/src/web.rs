//! The web view: a `WKWebView` that gets everything from [`Server`] and hands dropped files over.

use crate::save::Saving;
use crate::server::{Reply, Server};
use crate::{Message, blender, menu};
use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSDragOperation, NSDraggingInfo, NSPasteboardTypeFileURL, NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSHTTPURLResponse, NSRect, NSString, NSURL, NSURLRequest,
    ns_string,
};
use objc2_web_kit::{
    WKFrameInfo, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKOpenPanelParameters, WKUIDelegate, WKURLSchemeHandler, WKURLSchemeTask, WKWebView,
    WKWebViewConfiguration,
};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::{self, JoinHandle};
use tao::event_loop::EventLoopProxy;

const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
    img-src 'self' blob: data:; object-src 'none'; base-uri 'none'; form-action 'none'";

struct HandlerState {
    server: Rc<RefCell<Server>>,
    proxy: EventLoopProxy<Message>,
    jobs: RefCell<Vec<Job>>,
    /// The Blender that the user wants until the app ends, whoever signed it
    trusted: RefCell<Option<PathBuf>>,
    /// Whether that question is open
    asking: Cell<bool>,
    last_job: Cell<u32>,
    /// The file that comes from the page part by part
    saving: RefCell<Option<Saving>>,
    /// The end of the last one
    ending: Cell<Option<JoinHandle<()>>>,
}

/// A request that is answered later: when Blender is done, when the user has chosen where to save,
/// or when the file is on the disk
struct Job {
    id: u32,
    task: Retained<ProtocolObject<dyn WKURLSchemeTask>>,
    url: Retained<NSURL>,
    /// The file for Blender
    blend: Option<PathBuf>,
    /// Waits for the user to say whether to use the Blender that is there
    asks: bool,
    /// Stops when the job is dropped
    running: Option<blender::Running>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HandlerState]
    struct Handler;

    unsafe impl NSObjectProtocol for Handler {}

    unsafe impl WKURLSchemeHandler for Handler {
        #[unsafe(method(webView:startURLSchemeTask:))]
        fn start(&self, _: &WKWebView, task: &ProtocolObject<dyn WKURLSchemeTask>) {
            let Some(url) = (unsafe { task.request() }).URL() else {
                return;
            };
            let path = url.path().map_or(String::new(), |p| p.to_string());
            // NSURL drops the slash at the end, which stands for the model itself.
            let slash = url
                .absoluteString()
                .is_some_and(|u| u.to_string().ends_with('/'));
            let path = if slash && !path.ends_with('/') {
                path + "/"
            } else {
                path
            };
            if let Some(name) = path.strip_prefix("/blender/") {
                #[cfg(feature = "probe")]
                crate::probe::log(&format!("blender {name}"));
                if let Err(status) = self.convert(name, task, &url) {
                    send(task, &url, Reply::empty(status));
                }
                return;
            }
            let words: Vec<&str> = path.splitn(4, '/').skip(1).collect();
            let reply = match words[..] {
                ["save", id, name] => {
                    let job = self.wait(task, &url);
                    let id = id.parse().unwrap_or(0);
                    self.ask(Message::Save(job, id, name.into()));
                    return;
                }
                ["written", size] => {
                    self.end_saving(size.parse().unwrap_or(0), self.wait(task, &url));
                    return;
                }
                ["write"] => self.write(task),
                ["discard"] => {
                    self.ivars().saving.take();
                    Reply::empty(204)
                }
                ["choose"] => self.ask(Message::Choose),
                ["edited", now] => self.ask(Message::Edited(now == "1")),
                ["quit"] => self.ask(Message::Quit),
                ["back", id] => {
                    let mut server = self.ivars().server.borrow_mut();
                    server.back_to(id.parse().unwrap_or(0));
                    Reply::empty(204)
                }
                ["shown", id] => {
                    let name = self.ivars().server.borrow().name(id.parse().unwrap_or(0));
                    name.map_or(Reply::empty(404), |n| self.ask(Message::Shown(n)))
                }
                _ => self.ivars().server.borrow_mut().answer(&path),
            };
            #[cfg(feature = "probe")]
            crate::probe::log(&format!(
                "request {} {path} {}",
                reply.status,
                reply.body.len()
            ));
            send(task, &url, reply);
        }

        // Every other task is answered before `start` returns. After this, a task must not be used.
        #[unsafe(method(webView:stopURLSchemeTask:))]
        fn stop(&self, _: &WKWebView, task: &ProtocolObject<dyn WKURLSchemeTask>) {
            let mut jobs = self.ivars().jobs.borrow_mut();
            jobs.retain(|j| !std::ptr::eq(&*j.task, task));
            #[cfg(feature = "probe")]
            crate::probe::log(&format!("stopped, {} left", jobs.len()));
        }
    }

    unsafe impl WKNavigationDelegate for Handler {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(
            &self,
            _: &WKWebView,
            action: &WKNavigationAction,
            decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let url = unsafe { action.request() }.URL();
            let own = url
                .and_then(|u| u.scheme())
                .is_some_and(|s| s.to_string() == "miru3d");
            decide.call((if own {
                WKNavigationActionPolicy::Allow
            } else {
                WKNavigationActionPolicy::Cancel
            },));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn terminated(&self, view: &WKWebView) {
            self.ivars().saving.take();
            // The page asks for the opened file again when it starts.
            unsafe { view.reload() };
        }
    }

    unsafe impl WKUIDelegate for Handler {
        // For the file inputs of the page. Without this, nothing happens on a click.
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn choose(
            &self,
            view: &WKWebView,
            options: &WKOpenPanelParameters,
            _: &WKFrameInfo,
            chosen: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            let Some(window) = view.window() else {
                return chosen.call((std::ptr::null_mut(),));
            };
            let chosen = chosen.copy();
            menu::choose(
                &window,
                unsafe { options.allowsMultipleSelection() },
                move |urls| {
                    let urls = urls.map_or(std::ptr::null(), std::ptr::from_ref);
                    chosen.call((urls.cast_mut(),));
                },
            );
        }
    }
);

impl Handler {
    /// Leaves it to the event loop: a panel must not open in the middle of a call from WebKit.
    fn ask(&self, message: Message) -> Reply {
        let _ = self.ivars().proxy.send_event(message);
        Reply::empty(204)
    }

    /// Starts Blender with the opened file. Without it, this gives the status to answer with.
    fn convert(
        &self,
        name: &str,
        task: &ProtocolObject<dyn WKURLSchemeTask>,
        url: &Retained<NSURL>,
    ) -> Result<(), u16> {
        let state = self.ivars();
        let file = state.server.borrow().blend(name).ok_or(404u16)?;
        let blender = blender::find().ok_or(501u16)?;
        let id = self.wait(task, url);
        if let Some(job) = state.jobs.borrow_mut().iter_mut().find(|j| j.id == id) {
            job.blend = Some(file);
        }
        self.run(id, &blender);
        Ok(())
    }

    /// Starts Blender for a request that waits, if the page still wants that.
    fn run(&self, id: u32, blender: &Path) {
        let state = self.ivars();
        let mut jobs = state.jobs.borrow_mut();
        let Some(job) = jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        let Some(file) = &job.blend else { return };
        let trusted = state.trusted.borrow().as_deref() == Some(blender);
        let (proxy, path) = (state.proxy.clone(), blender.to_owned());
        job.running = Some(blender::start(blender, trusted, file, move |result| {
            let _ = proxy.send_event(match result {
                Ok(made) => Message::Done(id, Ok(made)),
                Err(blender::Failure::Said(reason)) => Message::Done(id, Err(reason)),
                Err(blender::Failure::Unsigned) => Message::Trust(id, path),
            });
        }));
    }

    /// Keeps a request, to answer it later by the number that this gives.
    fn wait(&self, task: &ProtocolObject<dyn WKURLSchemeTask>, url: &Retained<NSURL>) -> u32 {
        let state = self.ivars();
        let id = state.last_job.get() + 1;
        state.last_job.set(id);
        state.jobs.borrow_mut().push(Job {
            id,
            task: objc2::Message::retain(task),
            url: url.clone(),
            blend: None,
            asks: false,
            running: None,
        });
        id
    }

    /// Answers a request that waits, if the page still wants that.
    fn answer(&self, id: u32, reply: Reply) {
        let mut jobs = self.ivars().jobs.borrow_mut();
        let Some(at) = jobs.iter().position(|j| j.id == id) else {
            return;
        };
        let job = jobs.remove(at);
        // WebKit may ask for the next thing at once.
        drop(jobs);
        #[cfg(feature = "probe")]
        crate::probe::log(&format!("answered {} {}", reply.status, reply.body.len()));
        send(&job.task, &job.url, reply);
    }

    fn write(&self, task: &ProtocolObject<dyn WKURLSchemeTask>) -> Reply {
        let mut saving = self.ivars().saving.borrow_mut();
        let Some(file) = &mut *saving else {
            return Reply::empty(409);
        };
        let data = unsafe { task.request() }.HTTPBody();
        let written = data.map_or(Ok(()), |d| file.write(&d.to_vec()));
        match written {
            Ok(()) => Reply::empty(204),
            Err(e) => {
                *saving = None;
                Reply::text(500, e.to_string())
            }
        }
    }

    /// Not here: until everything is on the disk, the window would stand still.
    fn end_saving(&self, size: u64, job: u32) {
        let state = self.ivars();
        let Some(saving) = state.saving.take() else {
            return self.answer(job, Reply::empty(409));
        };
        let proxy = state.proxy.clone();
        state.ending.set(Some(thread::spawn(move || {
            let done = saving.finish(size);
            let nothing = blender::Made {
                glb: vec![],
                elsewhere: vec![],
            };
            let result = done.map(|()| nothing).map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Done(job, result));
        })));
    }
}

fn send(task: &ProtocolObject<dyn WKURLSchemeTask>, url: &NSURL, reply: Reply) {
    let length = reply.body.len().to_string();
    let elsewhere: Vec<String> = reply.elsewhere.iter().map(|n| percent(n)).collect();
    let headers = NSDictionary::from_retained_objects(
        &[
            ns_string!("Content-Type"),
            ns_string!("Content-Length"),
            ns_string!("Content-Security-Policy"),
            ns_string!("Cache-Control"),
            ns_string!("X-Content-Type-Options"),
            ns_string!("X-Elsewhere"),
        ],
        &[
            reply.mime,
            &length,
            POLICY,
            "no-store",
            "nosniff",
            &elsewhere.join(","),
        ]
        .map(NSString::from_str),
    );
    let response = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(
        NSHTTPURLResponse::alloc(),
        url,
        reply.status as isize,
        Some(ns_string!("HTTP/1.1")),
        Some(&headers),
    );
    let Some(response) = response else { return };
    unsafe {
        task.didReceiveResponse(&response);
        task.didReceiveData(&NSData::from_vec(reply.body));
        task.didFinish();
    }
}

/// For a header, which has no other letters: `木 1.png` is `%E6%9C%A8%201%2Epng`.
fn percent(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() {
            out.push(b.into());
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

define_class!(
    // `WKWebView` takes the drops on it, so the window never sees them, and the page is not told
    // the path of a file. This class takes them first.
    // SAFETY: WKWebView may be subclassed, and this type has no Drop.
    #[unsafe(super(WKWebView, NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = EventLoopProxy<Message>]
    struct View;

    impl View {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            accepts(info)
        }
        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            accepts(info)
        }
        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _: Option<&ProtocolObject<dyn NSDraggingInfo>>) {}
        #[unsafe(method(prepareForDragOperation:))]
        fn prepare(&self, _: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            true
        }
        #[unsafe(method(performDragOperation:))]
        fn perform(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let paths = dropped(info);
            let any = !paths.is_empty();
            if any {
                let _ = self.ivars().send_event(Message::Open(paths));
            }
            any
        }
        #[unsafe(method(concludeDragOperation:))]
        fn conclude(&self, _: Option<&ProtocolObject<dyn NSDraggingInfo>>) {}
    }
);

fn accepts(info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
    if dropped(info).is_empty() {
        NSDragOperation::None
    } else {
        NSDragOperation::Copy
    }
}

fn dropped(info: &ProtocolObject<dyn NSDraggingInfo>) -> Vec<PathBuf> {
    let Some(items) = info.draggingPasteboard().pasteboardItems() else {
        return vec![];
    };
    items
        .iter()
        .filter_map(|item| {
            let text = item.stringForType(unsafe { NSPasteboardTypeFileURL })?;
            // The Finder may give a URL with a file number in place of the path.
            let path = NSURL::URLWithString(&text)?.filePathURL()?.path()?;
            Some(PathBuf::from(path.to_string()))
        })
        .collect()
}

pub struct Web {
    pub view: Retained<WKWebView>,
    // The web view does not keep its delegates alive.
    handler: Retained<Handler>,
}

impl Web {
    /// Fills `parent` with the page.
    pub fn new(
        parent: &NSView,
        server: Rc<RefCell<Server>>,
        proxy: EventLoopProxy<Message>,
    ) -> Web {
        let mtm = MainThreadMarker::from(parent);
        let handler = Handler::alloc(mtm).set_ivars(HandlerState {
            server,
            proxy: proxy.clone(),
            jobs: RefCell::default(),
            trusted: RefCell::default(),
            asking: Cell::default(),
            last_job: Cell::default(),
            saving: RefCell::default(),
            ending: Cell::default(),
        });
        let handler: Retained<Handler> = unsafe { msg_send![super(handler), init] };
        let config = unsafe { WKWebViewConfiguration::new(mtm) };
        #[cfg(feature = "probe")]
        crate::probe::prepare(&config, mtm);
        let view = View::alloc(mtm).set_ivars(proxy);
        let frame: NSRect = parent.bounds();
        let view: Retained<View> = unsafe {
            config.setURLSchemeHandler_forURLScheme(
                Some(ProtocolObject::from_ref(&*handler)),
                ns_string!("miru3d"),
            );
            msg_send![super(view), initWithFrame: frame, configuration: &*config]
        };
        let view = view.into_super();
        // The web view asks only for older names of this type.
        let types = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        view.registerForDraggedTypes(&types);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        parent.addSubview(&view);
        let web = Web { view, handler };
        unsafe {
            web.view
                .setNavigationDelegate(Some(ProtocolObject::from_ref(&*web.handler)));
            web.view
                .setUIDelegate(Some(ProtocolObject::from_ref(&*web.handler)));
            if let Some(url) = NSURL::URLWithString(ns_string!("miru3d://app/")) {
                web.view.loadRequest(&NSURLRequest::requestWithURL(&url));
            }
        }
        web
    }

    /// Gives the page what it waits for.
    pub fn done(&self, id: u32, result: Result<blender::Made, String>) {
        let reply = match result {
            Ok(made) => Reply {
                status: 200,
                mime: "application/octet-stream",
                body: made.glb,
                elsewhere: made.elsewhere,
            },
            Err(reason) => Reply::text(500, reason),
        };
        self.handler.answer(id, reply);
    }

    /// Has a request wait until `trust`. Gives whether to ask the user for that: not when the page
    /// has given it up, or when the question is open for the request before it.
    pub fn asks(&self, id: u32) -> bool {
        let state = self.handler.ivars();
        let mut jobs = state.jobs.borrow_mut();
        let Some(job) = jobs.iter_mut().find(|j| j.id == id) else {
            return false;
        };
        job.asks = true;
        !state.asking.replace(true)
    }

    /// Goes on with what waits, now that the user has said whether to use this Blender.
    pub fn trust(&self, blender: Option<&Path>) {
        let state = self.handler.ivars();
        state.asking.set(false);
        if let Some(blender) = blender {
            state.trusted.replace(Some(blender.to_owned()));
        }
        let mut jobs = state.jobs.borrow_mut();
        let asked = jobs
            .iter_mut()
            .filter_map(|j| std::mem::take(&mut j.asks).then_some(j.id));
        let asked: Vec<u32> = asked.collect();
        drop(jobs);
        for id in asked {
            match blender {
                Some(blender) => self.handler.run(id, blender),
                None => self.handler.answer(id, Reply::empty(403)),
            }
        }
    }

    /// Starts to write what was made of the file with the id `from`, now that the user has chosen
    /// where to, and tells the page.
    pub fn save(&self, id: u32, from: usize, to: Option<PathBuf>) {
        let state = self.handler.ivars();
        // The page can have ended while the user was looking for a place.
        if !state.jobs.borrow().iter().any(|j| j.id == id) {
            return;
        }
        let reply = match to {
            None => Reply::empty(204),
            Some(to) if state.server.borrow().is_original(from, &to) => Reply::empty(409),
            Some(to) => match Saving::start(&to) {
                Ok(saving) => {
                    state.saving.replace(Some(saving));
                    Reply::empty(200)
                }
                Err(e) => Reply::text(500, e.to_string()),
            },
        };
        self.handler.answer(id, reply);
    }

    /// Stops every Blender that still runs, and leaves no file that is not whole.
    pub fn end(&self) {
        let state = self.handler.ivars();
        state.jobs.take();
        state.saving.take();
        if let Some(ending) = state.ending.take() {
            let _ = ending.join();
        }
    }

    /// Tells the page about `event`. Lost when the page is still loading, which is fine: the page
    /// asks for the opened file when it is ready.
    pub fn tell(&self, event: &'static str) {
        let code = format!("dispatchEvent(new Event('miru3d:{event}'))");
        let code = NSString::from_str(&code);
        unsafe { self.view.evaluateJavaScript_completionHandler(&code, None) };
    }
}
