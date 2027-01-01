//! Drives the app from a script, to check the real app without a hand on the mouse. Only in builds
//! with the `probe` feature, and only when `MIRU3D_PROBE` names a folder with a FIFO called `in`.
//! What happens is written to the file `out` next to it. Commands, one per line:
//!
//! - `js <code>`            runs the body of an async function in the page and writes its result
//! - `drag <x> <y> <x> <y>` presses the mouse, moves it and lets it go, in points from the top left
//! - `drop <file>`          calls what a drop of the file on the page calls, with a real pasteboard
//! - `sheet`                confirms the panel that is open. It saves into the probe folder
//! - `sheet <file>`         the same, with this path
//! - `cancel`               cancels the panel that is open
//! - `question`             writes the buttons of the question that is open, with their keys
//! - `answer <n>`           presses one of them. The first is 0
//! - `close`, `quit`        what the button of the window and the menu do
//! - `edited`               writes whether the window is marked as changed
//! - `web-process`          writes the id of the process of WebKit that runs the page, to end it
//! - `under-cursor`         moves the window so that its center is under the cursor
//! - `window`               writes the window number, for `screencapture -l`
//! - `picture <file>`       saves the question that is open, or else the window with its title bar,
//!   as a TIFF
//! - `snapshot <file>`      saves what the web view shows as a TIFF, also while the screen is locked
//!
//! With `MIRU3D_PROBE_TIMER` set, the page draws on a timer: WebKit stops `requestAnimationFrame`
//! while the window cannot be seen, for example when the screen is locked.

use crate::Message;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSButton, NSDragOperation, NSEvent, NSEventModifierFlags, NSEventType, NSImage,
    NSModalResponseCancel, NSModalResponseOK, NSPasteboard, NSSavePanel, NSView, NSWindow,
};
use objc2_foundation::{NSArray, NSError, NSPoint, NSProcessInfo, NSString, NSURL};
use objc2_web_kit::{
    WKContentWorld, WKUserScript, WKUserScriptInjectionTime, WKWebView, WKWebViewConfiguration,
};
use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use tao::event_loop::EventLoopProxy;

pub fn folder() -> Option<PathBuf> {
    std::env::var_os("MIRU3D_PROBE").map(PathBuf::from)
}

pub fn log(line: &str) {
    let Some(path) = folder().map(|f| f.join("out")) else {
        return;
    };
    if let Ok(mut out) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(out, "{line}");
    }
}

pub fn listen(proxy: EventLoopProxy<Message>) {
    let Some(path) = folder().map(|f| f.join("in")) else {
        return;
    };
    std::thread::spawn(move || {
        // Open for writing too, so that it does not end when a writer closes it.
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .expect("the FIFO");
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            let _ = proxy.send_event(Message::Probe(line));
        }
    });
}

pub fn run(command: &str) {
    let mtm = MainThreadMarker::new().expect("the main thread");
    let windows = NSApplication::sharedApplication(mtm).windows();
    let Some(window) = windows.iter().find(|w| w.isVisible()) else {
        return log("no window");
    };
    let (name, rest) = command.split_once(' ').unwrap_or((command, ""));
    match name {
        "js" => js(&window, rest, mtm),
        "drag" => drag(&window, rest),
        "drop" => drop_file(&window, rest),
        "sheet" => sheet(&window, rest),
        "cancel" => match window.attachedSheet() {
            Some(sheet) => {
                window.endSheet_returnCode(&sheet, NSModalResponseCancel);
                log("cancelled");
            }
            None => log("no sheet"),
        },
        "question" => {
            let all = buttons(&window);
            let all = all.iter().map(|b| (b.title(), b.keyEquivalent()));
            log(&format!("question {:?}", all.collect::<Vec<_>>()));
        }
        "answer" => match rest
            .parse()
            .ok()
            .and_then(|n: usize| buttons(&window).get(n).cloned())
        {
            Some(button) => {
                log(&format!("answer {}", button.title()));
                // SAFETY: a button accepts any sender.
                unsafe { button.performClick(None) };
            }
            None => log("no question"),
        },
        "close" => {
            log("close");
            window.performClose(None);
        }
        "quit" => {
            log("quit");
            NSApplication::sharedApplication(mtm).terminate(None);
        }
        "edited" => log(&format!("edited {}", window.isDocumentEdited())),
        "web-process" => {
            if let Some(view) = web_view(&window) {
                // SAFETY: a method of WebKit for tests, without arguments.
                let id: i32 = unsafe { msg_send![&*view, _webProcessIdentifier] };
                log(&format!("web-process {id}"));
            }
        }
        "snapshot" => snapshot(&window, rest),
        "picture" => picture(&window.attachedSheet().unwrap_or(window), rest),
        "window" => log(&format!("window {}", window.windowNumber())),
        "under-cursor" => {
            let (at, size) = (NSEvent::mouseLocation(), window.frame().size);
            window.setFrameOrigin(NSPoint::new(
                at.x - size.width / 2.0,
                at.y - size.height / 2.0,
            ));
            log("moved");
        }
        _ => log("unknown command"),
    }
}

fn web_view(window: &NSWindow) -> Option<Retained<WKWebView>> {
    let views = window.contentView()?.subviews();
    views.iter().find_map(|v| v.downcast::<WKWebView>().ok())
}

/// Called before the page is loaded.
pub fn prepare(config: &WKWebViewConfiguration, mtm: MainThreadMarker) {
    if std::env::var_os("MIRU3D_PROBE_TIMER").is_none() {
        return;
    }
    let code = "window.requestAnimationFrame = (f) => setTimeout(() => f(performance.now()), 16);\
        window.cancelAnimationFrame = clearTimeout;";
    unsafe {
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
            WKUserScript::alloc(mtm),
            &NSString::from_str(code),
            WKUserScriptInjectionTime::AtDocumentStart,
            true,
        );
        config.userContentController().addUserScript(&script);
    }
}

define_class!(
    // Stands in for `NSDraggingInfo`: has only what the web view asks for.
    // SAFETY: NSObject has no subclassing requirements, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Retained<NSPasteboard>]
    struct Dragging;

    impl Dragging {
        #[unsafe(method_id(draggingPasteboard))]
        fn pasteboard(&self) -> Retained<NSPasteboard> {
            self.ivars().clone()
        }
    }
);

fn drop_file(window: &NSWindow, file: &str) {
    let Some(view) = web_view(window) else {
        return log("no web view");
    };
    // macOS offers a drop only to views that asked for one of its types.
    let types = view.registeredDraggedTypes();
    let asked = types.iter().any(|t| t.to_string() == "public.file-url");
    log(&format!("asks for files: {asked} {types:?}"));
    let board = NSPasteboard::pasteboardWithUniqueName();
    let url = NSURL::fileURLWithPath(&NSString::from_str(file));
    let written = board.writeObjects(&NSArray::from_slice(&[ProtocolObject::from_ref(&*url)]));
    let info = Dragging::alloc(view.mtm()).set_ivars(board.clone());
    // SAFETY: these are the methods of `NSDraggingDestination`.
    unsafe {
        let info: Retained<Dragging> = msg_send![super(info), init];
        let offered: NSDragOperation = msg_send![&*view, draggingEntered: &*info];
        let taken: bool = msg_send![&*view, performDragOperation: &*info];
        log(&format!("dropped {written} {offered:?} {taken}"));
    }
    board.clearContents();
}

/// The buttons of the question over the window, from the first answer to the last
fn buttons(window: &NSWindow) -> Vec<Retained<NSButton>> {
    fn collect(view: &NSView, all: &mut Vec<Retained<NSButton>>) {
        for view in view.subviews() {
            collect(&view, all);
            // The first answer has the tag 1000.
            if let Ok(button) = view.downcast::<NSButton>()
                && button.tag() >= 1000
            {
                all.push(button);
            }
        }
    }
    let mut all = vec![];
    if let Some(view) = window.attachedSheet().and_then(|s| s.contentView()) {
        collect(&view, &mut all);
    }
    all.sort_by_key(|b| b.tag());
    all
}

thread_local! {
    static CHOSEN: Cell<Option<PathBuf>> = const { Cell::new(None) };
}

/// What `sheet` said, in place of what the panel says: it does not take a name from outside while
/// it is open.
pub fn chosen(path: PathBuf) -> PathBuf {
    CHOSEN.take().unwrap_or(path)
}

fn sheet(window: &NSWindow, file: &str) {
    let panel = window
        .attachedSheet()
        .and_then(|s| s.downcast::<NSSavePanel>().ok());
    let Some(panel) = panel else {
        return log("no sheet");
    };
    log(&format!("sheet {}", panel.nameFieldStringValue()));
    if !file.is_empty() {
        CHOSEN.set(Some(file.into()));
    }
    // Not `ok:`, which raises when nobody clicked in the panel.
    window.endSheet_returnCode(&panel, NSModalResponseOK);
    log(&format!(
        "confirmed {:?}",
        panel.URL().and_then(|u| u.path())
    ));
}

fn picture(window: &NSWindow, file: &str) {
    // SAFETY: the view above the content is the one with the title bar.
    let frame = window
        .contentView()
        .and_then(|v| unsafe { v.superview() }.or(Some(v)));
    let tiff = frame.and_then(|view| {
        let all = view.bounds();
        let image = view.bitmapImageRepForCachingDisplayInRect(all)?;
        view.cacheDisplayInRect_toBitmapImageRep(all, &image);
        image.TIFFRepresentation()
    });
    let saved = tiff.is_some_and(|t| std::fs::write(file, t.to_vec()).is_ok());
    log(&format!("picture {saved}"));
}

fn snapshot(window: &NSWindow, file: &str) {
    let Some(view) = web_view(window) else {
        return log("no web view");
    };
    let file = PathBuf::from(file);
    let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit passes a valid image or null.
        let tiff = unsafe { image.as_ref() }.and_then(|i| i.TIFFRepresentation());
        let saved = tiff.is_some_and(|t| std::fs::write(&file, t.to_vec()).is_ok());
        log(&format!("snapshot {saved}"));
    });
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &done) };
}

fn js(window: &NSWindow, code: &str, mtm: MainThreadMarker) {
    let Some(view) = web_view(window) else {
        return log("no web view");
    };
    let done = RcBlock::new(|value: *mut AnyObject, error: *mut NSError| {
        // SAFETY: WebKit passes valid objects or null.
        match unsafe { (value.as_ref(), error.as_ref()) } {
            (_, Some(e)) => log(&format!("error {e:?}")),
            (Some(v), _) => match v.downcast_ref::<NSString>() {
                Some(text) => log(&format!("js {text}")),
                None => log(&format!("js {v:?}")),
            },
            _ => log("js"),
        }
    });
    unsafe {
        view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
            &NSString::from_str(code),
            None,
            None,
            &WKContentWorld::pageWorld(mtm),
            Some(&done),
        );
    }
}

fn drag(window: &NSWindow, args: &str) {
    let n: Vec<f64> = args.split(' ').filter_map(|v| v.parse().ok()).collect();
    let &[x0, y0, x1, y1] = &n[..] else {
        return log("drag needs 4 numbers");
    };
    let Some(view) = web_view(window) else {
        return log("no web view");
    };
    let height = window.contentView().map_or(0.0, |v| v.frame().size.height);
    let send = |kind: NSEventType, t: f64| {
        let at = NSPoint::new(x0 + (x1 - x0) * t, height - (y0 + (y1 - y0) * t));
        let time = NSProcessInfo::processInfo().systemUptime();
        let flags = NSEventModifierFlags::empty();
        let number = window.windowNumber();
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, at, flags, time, number, None, 0, 1, 1.0,
        );
        if let Some(event) = event {
            // Not through the window: it keeps the first click while the app is not in front.
            match kind {
                NSEventType::LeftMouseDown => view.mouseDown(&event),
                NSEventType::LeftMouseUp => view.mouseUp(&event),
                _ => view.mouseDragged(&event),
            }
        }
    };
    send(NSEventType::LeftMouseDown, 0.0);
    for step in 1..=10 {
        send(NSEventType::LeftMouseDragged, f64::from(step) / 10.0);
    }
    send(NSEventType::LeftMouseUp, 1.0);
    log("dragged");
}
