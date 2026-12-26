//! Says what `apple::TouchSettings` and `apple::TouchHaptics` read on an
//! iPhone, an iPad or an Apple TV, and again at every change. Run by
//! `tools/simulator.sh`, which changes the settings and checks what is said.
#![allow(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a probe: what it prints is its result"
)]

#[cfg(not(any(target_os = "ios", target_os = "tvos")))]
fn main() {}

#[cfg(any(target_os = "ios", target_os = "tvos"))]
fn main() {
    probe::run();
}

#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod probe {
    use std::cell::{OnceCell, RefCell};
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::NSObjectProtocol;
    use objc2::{
        ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    };
    use objc2_foundation::NSString;
    use objc2_ui_kit::{
        UIApplication, UIApplicationDelegate, UIResponder, UIScene, UISceneConnectionOptions,
        UISceneDelegate, UISceneSession, UIView, UIViewController, UIWindow, UIWindowScene,
    };
    use prismata_platform::Watcher;
    use prismata_platform::apple::TouchSettings;
    use prismata_platform::settings::{Notices, Settings, SystemSettings};

    #[derive(Default)]
    struct Shown {
        window: OnceCell<Retained<UIWindow>>,
        notices: OnceCell<Notices>,
    }

    define_class!(
        // SAFETY: a responder that adds nothing its class forbids.
        #[unsafe(super(UIResponder))]
        #[thread_kind = MainThreadOnly]
        #[name = "PrismataProbeApp"]
        struct App;

        unsafe impl NSObjectProtocol for App {}

        unsafe impl UIApplicationDelegate for App {}
    );

    define_class!(
        // SAFETY: a responder that adds nothing its class forbids.
        #[unsafe(super(UIResponder))]
        #[thread_kind = MainThreadOnly]
        #[name = "PrismataProbeScene"]
        #[ivars = Shown]
        struct Scene;

        impl Scene {
            #[unsafe(method_id(init))]
            #[allow(unsafe_code, reason = "making an Objective-C object")]
            fn init(this: objc2::rc::Allocated<Self>) -> Retained<Self> {
                let this = this.set_ivars(Shown::default());
                // SAFETY: the responder's own initialiser.
                unsafe { msg_send![super(this), init] }
            }
        }

        unsafe impl NSObjectProtocol for Scene {}

        unsafe impl UISceneDelegate for Scene {
            #[unsafe(method(scene:willConnectToSession:options:))]
            fn connected(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
                self.show(scene);
            }
        }
    );

    impl Scene {
        fn show(&self, scene: &UIScene) {
            let main = self.mtm();
            let scene = scene
                .downcast_ref::<UIWindowScene>()
                .expect("a window scene");
            let window = UIWindow::initWithWindowScene(UIWindow::alloc(main), scene);
            let controller = UIViewController::new(main);
            let view = UIView::new(main);
            controller.setView(Some(&view));
            window.setRootViewController(Some(&controller));
            window.makeKeyAndVisible();

            let settings = Rc::new(TouchSettings::new(view.clone()));
            say("settings", &settings.read());
            let watcher = RefCell::new(Watcher::new(&*settings));
            let asked = Rc::clone(&settings);
            let notices = settings.on_notice(Box::new(move || {
                if let Some(now) = watcher.borrow_mut().look(&*asked) {
                    say("changed", &now);
                }
            }));
            let shown = self.ivars();
            let _ = shown.notices.set(notices);
            let _ = shown.window.set(window);
            #[cfg(target_os = "ios")]
            {
                touch(view.clone());
                panels(&view);
            }
            println!("ready");
        }
    }

    fn say(what: &str, now: &SystemSettings) {
        println!("{what} {now:?}");
    }

    /// No simulator has a motor, so what is shown is that the system takes
    /// every one of core's patterns, and that a cue is refused, not failed.
    #[cfg(target_os = "ios")]
    fn touch(view: Retained<UIView>) {
        use prismata_core::haptics::Cue;
        use prismata_platform::apple::{TouchHaptics, taps::patterns};
        use prismata_platform::service::Haptics;
        let haptics = TouchHaptics::new(view);
        println!("available {}", haptics.available());
        for cue in Cue::ALL {
            println!(
                "cue {} {:?} {:?}",
                cue.as_str(),
                patterns(&cue.pattern())
                    .map(|p| p.len())
                    .map_err(|e| e.code()),
                haptics.play(*cue)
            );
        }
    }

    /// Opens the panel named after `--open`, and says what comes back.
    #[cfg(target_os = "ios")]
    fn panels(view: &Retained<UIView>) {
        use std::cell::Cell;
        use std::ptr::NonNull;

        use objc2_foundation::NSTimer;
        use prismata_platform::apple::TouchPlatform;
        use prismata_platform::service::{Item, Panel, Platform};
        let Some(name) = std::env::args().skip_while(|a| a != "--open").nth(1) else {
            return;
        };
        let words = || Item::Text("Bread and butter".into());
        let panel = match name.as_str() {
            "file" => Panel::OpenFile {
                kinds: Vec::new(),
                many: true,
            },
            "folder" => Panel::ChooseFolder,
            "save" => Panel::SaveFile {
                name: "List.txt".into(),
            },
            "photos" => Panel::ChoosePhotos { most: Some(2) },
            "share" => Panel::Share {
                items: vec![words()],
                from: None,
            },
            "print" => Panel::Print { item: words() },
            "notify" => Panel::LeaveToNotify,
            _ => Panel::ConfirmPerson {
                reason: "To see the list".into(),
            },
        };
        let platform = TouchPlatform::new(view);
        println!("has {}", platform.capabilities().has(&panel));
        let asked = Cell::new(Some((platform, panel)));
        // The window has to be up before anything is shown over it.
        let block = block2::RcBlock::new(move |_: NonNull<NSTimer>| {
            if let Some((platform, panel)) = asked.take() {
                println!("opening {name}");
                let name = name.clone();
                platform.open(
                    panel,
                    Box::new(move |reply| {
                        println!("reply {name} {reply:?}");
                        if let Ok(prismata_platform::service::Outcome::Files(files)) = reply {
                            for file in files {
                                if name == "save" {
                                    // The place is empty until the application writes to it.
                                    let to = file.path().map(|p| std::fs::write(p, "Bread"));
                                    println!("wrote {to:?}");
                                }
                                let size =
                                    file.path().map(|p| std::fs::metadata(p).map(|m| m.len()));
                                println!("file {file:?} {size:?}");
                            }
                        }
                    }),
                );
            }
        });
        // SAFETY: the timer fires on the main run loop, where it was made.
        #[allow(unsafe_code, reason = "a block that runs on the thread it was made on")]
        let _ =
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.0, false, &block) };
    }

    pub(super) fn run() {
        let main = MainThreadMarker::new().expect("the main thread");
        // The scene's class is named in the property list, so it has to exist.
        let _ = Scene::class();
        UIApplication::main(None, Some(&NSString::from_class(App::class())), main);
    }
}
