//! The probe on an iPhone, an iPad and an Apple TV. `tools/simulator.sh` runs it,
//! and tells it what to do by lines in a pipe.
#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod common;

#[cfg(not(any(target_os = "ios", target_os = "tvos")))]
fn main() {}

#[cfg(any(target_os = "ios", target_os = "tvos"))]
fn main() {
    use std::io::BufRead;

    use prismata_shell::App;

    let app = App::new().unwrap();
    let opener = app.opener();
    probe::OPENER.with(|o| *o.borrow_mut() = Some(opener));
    let window = common::window("one", |cx| {
        let proxy = cx.proxy;
        std::thread::spawn(move || {
            // A pipe of the Mac's, which a simulator can read.
            let Some(pipe) = std::env::args().nth(1) else {
                return;
            };
            let lines = std::io::BufReader::new(std::fs::File::open(pipe).unwrap()).lines();
            for line in lines.map_while(Result::ok) {
                probe::told(line.trim(), &proxy);
            }
        });
    });
    app.product(common::product())
        .window(common::counted(window, "one"))
        .run()
        .unwrap();
}

#[cfg(any(target_os = "ios", target_os = "tvos"))]
#[allow(unsafe_code, reason = "it calls what the system calls")]
mod probe {
    use std::cell::RefCell;

    use dispatch2::DispatchQueue;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message, msg_send};
    use objc2_foundation::NSString;
    use objc2_ui_kit::{UIApplication, UIApplicationState, UIView};
    use prismata_shell::{Opener, Proxy};

    use super::common::{self, State, say};

    thread_local! {
        pub(crate) static OPENER: RefCell<Option<Opener>> = const { RefCell::new(None) };
    }

    /// The view that the system types into.
    fn typed_in(view: &UIView) -> Option<Retained<UIView>> {
        if view.isFirstResponder() {
            return Some(view.retain());
        }
        view.subviews().iter().find_map(|v| typed_in(&v))
    }

    /// Does one thing of the script, on its own thread.
    pub(crate) fn told(line: &str, proxy: &Proxy<State>) {
        let (what, with) = line.split_once(' ').unwrap_or((line, ""));
        let with = with.to_owned();
        match what {
            // As the keyboard does: to whatever is typed into.
            "type" => DispatchQueue::main().exec_async(move || {
                let app = UIApplication::sharedApplication(MainThreadMarker::new().unwrap());
                let words = NSString::from_str(&with);
                #[allow(deprecated, reason = "a probe has one window, or two alike")]
                let typed_in = app.windows().iter().find_map(|w| typed_in(&w));
                say(&format!("typed {}", typed_in.is_some()));
                if let Some(view) = typed_in {
                    let _: () = unsafe { msg_send![&*view, insertText: &*words] };
                }
            }),
            "where" => DispatchQueue::main().exec_async(|| {
                let app = UIApplication::sharedApplication(MainThreadMarker::new().unwrap());
                let behind = app.applicationState() == UIApplicationState::Background;
                say(if behind { "behind" } else { "in front" });
            }),
            // What the Simulator's menu does. It is no call for an application to make, and this
            // one goes to nobody.
            "short" => DispatchQueue::main().exec_async(|| {
                let app = UIApplication::sharedApplication(MainThreadMarker::new().unwrap());
                // SAFETY: it takes nothing and gives nothing.
                let _: () = unsafe { msg_send![&*app, _performMemoryWarning] };
            }),
            // Work beside the window, from this thread.
            "work" => proxy.update(move |s| s.notes = with),
            "open" => DispatchQueue::main().exec_async(|| {
                OPENER.with(|o| {
                    let window = common::counted(common::window("two", |_| ()), "two");
                    o.borrow().as_ref().unwrap().open(window);
                });
            }),
            #[cfg(target_os = "ios")]
            "turn" => DispatchQueue::main().exec_async(|| {
                use objc2::AnyThread;
                use objc2_ui_kit::{
                    UIInterfaceOrientationMask, UIWindowScene, UIWindowSceneGeometryPreferencesIOS,
                };
                let main = MainThreadMarker::new().unwrap();
                let wants = UIWindowSceneGeometryPreferencesIOS::initWithInterfaceOrientations(
                    UIWindowSceneGeometryPreferencesIOS::alloc(),
                    UIInterfaceOrientationMask::LandscapeRight,
                );
                for scene in UIApplication::sharedApplication(main).connectedScenes() {
                    if let Ok(scene) = scene.downcast::<UIWindowScene>() {
                        scene.requestGeometryUpdateWithPreferences_errorHandler(&wants, None);
                    }
                }
            }),
            _ => say(&format!("unknown {what}")),
        }
    }
}
