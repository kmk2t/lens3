//! The Mac app: a window with the web page of miru3d in it. It opens files and hands them to the
//! page; everything that is shown is done by the page.
#![cfg(target_os = "macos")]

mod blender;
mod menu;
#[cfg(feature = "probe")]
mod probe;
mod save;
mod server;
mod web;

use menu::Answer;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSView, NSWindow};
use server::{Server, Took};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::WindowExtMacOS;
use tao::window::WindowBuilder;
use web::Web;

/// How often the files of the model are looked at
const LOOK: Duration = Duration::from_millis(500);

pub enum Message {
    Open(Vec<PathBuf>),
    /// The user wants to choose files.
    Choose,
    /// The page has something to save: the number of its request, the id of the opened file, and
    /// the name to begin with.
    Save(u32, usize, String),
    /// What the request with this number waits for is there.
    Done(u32, Result<blender::Made, String>),
    /// The request with this number needs this Blender, which is not as its makers signed it.
    Trust(u32, PathBuf),
    /// The page shows the file with this name now.
    Shown(String),
    /// Whether the page has changes that are not saved
    Edited(bool),
    /// Without asking
    Quit,
    #[cfg(feature = "probe")]
    Probe(String),
}

fn main() {
    // <name>.app/Contents/MacOS/<this file> and <name>.app/Contents/Resources/app
    let exe = std::env::current_exe().expect("the path of the app");
    let contents = exe
        .parent()
        .and_then(|p| p.parent())
        .expect("the app bundle");
    let server = Rc::new(RefCell::new(Server::new(contents.join("Resources/app"))));

    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("miru3d")
        .with_inner_size(LogicalSize::new(1100.0, 700.0))
        .with_min_inner_size(LogicalSize::new(360.0, 420.0))
        .build(&event_loop)
        .expect("a window");
    #[cfg(feature = "probe")]
    probe::listen(event_loop.create_proxy());
    let mtm = MainThreadMarker::new().expect("the main thread");
    let menu = menu::install(event_loop.create_proxy(), mtm);
    menu::guard_quit(mtm);
    // SAFETY: the pointers are those of `window`, which outlives these references.
    let (parent, sheets) = unsafe {
        (
            &*window.ns_view().cast::<NSView>(),
            &*window.ns_window().cast::<NSWindow>(),
        )
    };
    std::thread::spawn(blender::tidy);
    let web = Rc::new(Web::new(parent, server.clone(), event_loop.create_proxy()));
    let proxy = event_loop.create_proxy();

    let open = {
        let (server, web) = (server.clone(), web.clone());
        move |paths: &[PathBuf]| {
            let took = server.borrow_mut().open(paths);
            #[cfg(feature = "probe")]
            probe::log(&format!("open {} {took:?}", paths.len()));
            match took {
                Took::Model => web.tell("open"),
                Took::More => web.tell("more"),
                Took::Nothing => {}
            }
        }
    };
    let mut next = Instant::now() + LOOK;
    event_loop.run(move |event, _, flow| {
        // Its items lead to it for as long as the app runs.
        let _ = &menu;
        match event {
            // Finder and `open -a`. At launch this comes before the page is ready.
            Event::Opened { urls } => {
                let paths = urls.iter().filter_map(|u| u.to_file_path().ok());
                open(&paths.collect::<Vec<_>>());
            }
            Event::UserEvent(Message::Open(paths)) => open(&paths),
            Event::UserEvent(Message::Choose) => {
                let proxy = proxy.clone();
                menu::choose(sheets, true, move |urls| {
                    if let Some(urls) = urls {
                        let _ = proxy.send_event(Message::Open(menu::paths(urls)));
                    }
                });
            }
            Event::UserEvent(Message::Save(id, from, name)) => {
                let web = web.clone();
                menu::save(sheets, &name, move |to| web.save(id, from, to));
            }
            Event::UserEvent(Message::Done(id, result)) => web.done(id, result),
            Event::UserEvent(Message::Trust(id, blender)) if web.asks(id) => {
                let (web, path) = (web.clone(), blender.clone());
                menu::trust(sheets, &path, move |yes| {
                    web.trust(yes.then_some(&*blender))
                });
            }
            Event::UserEvent(Message::Shown(name)) => window.set_title(&name),
            Event::UserEvent(Message::Edited(now)) => window.set_is_document_edited(now),
            // Also when the app is quit from the menu
            Event::LoopDestroyed => web.end(),
            #[cfg(feature = "probe")]
            Event::UserEvent(Message::Probe(command)) => probe::run(&command),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } if window.is_document_edited() => {
                let (web, proxy) = (web.clone(), proxy.clone());
                // Something else may be asked already.
                if sheets.attachedSheet().is_none() {
                    menu::ask(sheets, move |answer| match answer {
                        // The page asks to quit when it is done.
                        Answer::Save => web.tell("close"),
                        Answer::Drop => drop(proxy.send_event(Message::Quit)),
                        Answer::Stay => {}
                    });
                }
            }
            Event::UserEvent(Message::Quit)
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *flow = ControlFlow::Exit;
                return;
            }
            _ => {}
        }
        if next <= Instant::now() {
            next = Instant::now() + LOOK;
            if server.borrow_mut().changed() {
                #[cfg(feature = "probe")]
                probe::log("changed");
                web.tell("changed");
            }
        }
        *flow = ControlFlow::WaitUntil(next);
    });
}
