//! The menu bar, the panels to open and save files, and the questions of the app.

use crate::Message;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, ffi, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSApplication,
    NSApplicationTerminateReply, NSButton, NSEventModifierFlags, NSMenu, NSMenuItem,
    NSModalResponse, NSModalResponseOK, NSOpenPanel, NSSavePanel, NSWindow,
};
use objc2_foundation::{NSArray, NSLocale, NSString, NSURL, ns_string};
use std::path::{Path, PathBuf};
use tao::event_loop::EventLoopProxy;

struct Words {
    hide: &'static str,
    hide_others: &'static str,
    quit: &'static str,
    file: &'static str,
    open: &'static str,
    close: &'static str,
    window: &'static str,
    minimize: &'static str,
    unsaved: &'static str,
    unchanged: &'static str,
    /// Save, do not save, go on
    answers: [&'static str; 3],
    unsigned: &'static str,
    who: &'static str,
    /// Use it, do not use it
    uses: [&'static str; 2],
}

const EN: Words = Words {
    hide: "Hide miru3d",
    hide_others: "Hide Others",
    quit: "Quit miru3d",
    file: "File",
    open: "Open…",
    close: "Close Window",
    window: "Window",
    minimize: "Minimize",
    unsaved: "Save your changes?",
    unchanged: "Your original file is not changed.",
    answers: ["Save as GLB", "Don’t save", "Keep editing"],
    unsigned: "Use this Blender?",
    who: "It is not signed by the Blender Foundation, or was changed after that. Use it only if you built or changed it yourself.",
    uses: ["Use", "Don’t use"],
};
const JA: Words = Words {
    hide: "miru3dを隠す",
    hide_others: "ほかを隠す",
    quit: "miru3dを終了",
    file: "ファイル",
    open: "開く…",
    close: "ウインドウを閉じる",
    window: "ウインドウ",
    minimize: "しまう",
    unsaved: "変更を保存しますか？",
    unchanged: "元のファイルは変わりません。",
    answers: ["GLB で保存", "保存しない", "編集に戻る"],
    unsigned: "この Blender を使いますか？",
    who: "Blender Foundation の署名が無いか、署名のあとで変えられています。自分で組み立てたか変えたものでなければ、使わないでください。",
    uses: ["使う", "使わない"],
};

fn words() -> &'static Words {
    let first = NSLocale::preferredLanguages().firstObject();
    let japanese = first.is_some_and(|l| l.to_string().starts_with("ja"));
    if japanese { &JA } else { &EN }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = EventLoopProxy<Message>]
    pub struct Target;

    impl Target {
        #[unsafe(method(openDocument:))]
        fn open(&self, _: Option<&AnyObject>) {
            let _ = self.ivars().send_event(Message::Choose);
        }
    }
);

/// Menu items do not keep their target alive, so the caller has to.
pub fn install(proxy: EventLoopProxy<Message>, mtm: MainThreadMarker) -> Retained<Target> {
    let target = Target::alloc(mtm).set_ivars(proxy);
    let target: Retained<Target> = unsafe { msg_send![super(target), init] };
    let words = words();

    let item = |title: &str, action: Sel, key: &str| unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        )
    };
    let bar = NSMenu::new(mtm);
    let menu = |title: &str, items: &[Retained<NSMenuItem>]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for i in items {
            menu.addItem(i);
        }
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    };
    let others = item(words.hide_others, sel!(hideOtherApplications:), "h");
    others
        .setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Option);
    let open = item(words.open, sel!(openDocument:), "o");
    unsafe { open.setTarget(Some(&target)) };
    menu(
        "miru3d",
        &[
            item(words.hide, sel!(hide:), "h"),
            others,
            NSMenuItem::separatorItem(mtm),
            item(words.quit, sel!(terminate:), "q"),
        ],
    );
    let close = item(words.close, sel!(performClose:), "w");
    menu(words.file, &[open, close]);
    let minimize = item(words.minimize, sel!(performMiniaturize:), "m");
    menu(words.window, &[minimize]);
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
    target
}

/// Asks for files and folders. `done` gets nothing when the user cancels.
pub fn choose(window: &NSWindow, many: bool, done: impl Fn(Option<&NSArray<NSURL>>) + 'static) {
    let panel = NSOpenPanel::openPanel(window.mtm());
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(many);
    let chosen = panel.clone();
    let ended = RcBlock::new(move |response: NSModalResponse| {
        let urls = (response == NSModalResponseOK).then(|| chosen.URLs());
        done(urls.as_deref());
    });
    panel.beginSheetModalForWindow_completionHandler(window, &ended);
}

pub fn paths(urls: &NSArray<NSURL>) -> Vec<PathBuf> {
    urls.iter()
        .filter_map(|u| Some(PathBuf::from(u.path()?.to_string())))
        .collect()
}

/// Asks where to save. `done` gets nothing when the user cancels.
pub fn save(window: &NSWindow, name: &str, done: impl Fn(Option<PathBuf>) + 'static) {
    let panel = NSSavePanel::savePanel(window.mtm());
    panel.setNameFieldStringValue(&NSString::from_str(name));
    #[cfg(feature = "probe")]
    if let Some(folder) = crate::probe::folder() {
        let folder = NSString::from_str(&folder.to_string_lossy());
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&folder)));
    }
    let chosen = panel.clone();
    let ended = RcBlock::new(move |response: NSModalResponse| {
        let ok = response == NSModalResponseOK;
        let path = chosen.URL().filter(|_| ok).and_then(|u| u.path());
        let path = path.map(|p| PathBuf::from(p.to_string()));
        #[cfg(feature = "probe")]
        let path = path.map(crate::probe::chosen);
        done(path);
    });
    panel.beginSheetModalForWindow_completionHandler(window, &ended);
}

pub enum Answer {
    Save,
    Drop,
    Stay,
}

/// Asks what to do with the changes that are not saved.
pub fn ask(window: &NSWindow, done: impl Fn(Answer) + 'static) {
    let words = words();
    let (alert, [_, _, stay]) = alert(window, words.unsaved, words.unchanged, words.answers);
    stay.setKeyEquivalent(ns_string!("\u{1b}"));
    let ended = RcBlock::new(move |response: NSModalResponse| {
        done(match response {
            r if r == NSAlertFirstButtonReturn => Answer::Save,
            r if r == NSAlertSecondButtonReturn => Answer::Drop,
            _ => Answer::Stay,
        });
    });
    alert.beginSheetModalForWindow_completionHandler(window, Some(&ended));
}

/// Asks whether to run a Blender that others may have made. `done` gets whether the user wants it.
pub fn trust(window: &NSWindow, app: &Path, done: impl Fn(bool) + 'static) {
    let words = words();
    let who = format!("{}\n\n{}", words.who, app.display());
    let (alert, [run, leave]) = alert(window, words.unsigned, &who, words.uses);
    // Return does nothing: this is not to be answered in passing.
    run.setKeyEquivalent(ns_string!(""));
    leave.setKeyEquivalent(ns_string!("\u{1b}"));
    let ended = RcBlock::new(move |r: NSModalResponse| done(r == NSAlertFirstButtonReturn));
    alert.beginSheetModalForWindow_completionHandler(window, Some(&ended));
}

fn alert<const N: usize>(
    window: &NSWindow,
    title: &str,
    text: &str,
    answers: [&str; N],
) -> (Retained<NSAlert>, [Retained<NSButton>; N]) {
    let alert = NSAlert::new(window.mtm());
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(text));
    let buttons = answers.map(|a| alert.addButtonWithTitle(&NSString::from_str(a)));
    (alert, buttons)
}

/// Lets a window with changes that are not saved stop every way to quit: the menu, the Dock, and
/// the end of the session. It is closed in place of that, which asks.
pub fn guard_quit(mtm: MainThreadMarker) {
    extern "C-unwind" fn should_terminate(
        _: &AnyObject,
        _: Sel,
        app: &NSApplication,
    ) -> NSApplicationTerminateReply {
        let Some(window) = app.windows().iter().find(|w| w.isDocumentEdited()) else {
            return NSApplicationTerminateReply::TerminateNow;
        };
        // It can be asked to quit from the Dock while nothing of it is seen.
        app.unhide(None);
        window.deminiaturize(None);
        window.makeKeyAndOrderFront(None);
        window.performClose(None);
        NSApplicationTerminateReply::TerminateCancel
    }
    let app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = app.delegate() else {
        return;
    };
    let class = AsRef::<AnyObject>::as_ref(&*delegate).class();
    // SAFETY: `applicationShouldTerminate:` takes an object and returns an unsigned integer, as the
    // function does. The class is the one of tao, which does not have this method.
    let added = unsafe {
        type Method =
            extern "C-unwind" fn(&AnyObject, Sel, &NSApplication) -> NSApplicationTerminateReply;
        let function = std::mem::transmute::<Method, Imp>(should_terminate);
        ffi::class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            sel!(applicationShouldTerminate:),
            function,
            c"Q@:@".as_ptr(),
        )
    };
    assert!(added.as_bool(), "tao answers `applicationShouldTerminate:`");
    // The app looks only now at what its delegate can do.
    app.setDelegate(None);
    app.setDelegate(Some(&delegate));
}
