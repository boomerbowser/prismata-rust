//! An application on an iPhone, an iPad and an Apple TV: a scene for each window,
//! and one view in it that the library draws in (S-02).
//!
//! The view stays clear of what the system draws over a window, and of its
//! keyboard. What is outside it has the system's own colour. The baseline's
//! materials run beneath those edges once a screen insets itself (`safe-area`).
//!
//! The display's clock runs only while there is a frame to draw. Whatever
//! happens starts it again, and the first tick with nothing to draw stops it.

mod view;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class};
use objc2_foundation::{NSSet, NSString};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIDevice, UIResponder, UIScene, UISceneConfiguration,
    UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIUserInterfaceIdiom, UIView,
    UIWindowScene,
};
use prismata_ui::{DeviceClass, Feel, InputEvent};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    UiKitWindowHandle, WindowHandle,
};

use crate::app::{App, Common, Error, Opener, Paints, Window};
use crate::pane::{Kind, Pane};
use crate::task::Waken;
use view::Seat;

/// What a window is drawn on: its view, which has a layer. It keeps the view for
/// as long as it is kept, and tells what it is on the main thread only.
#[derive(Clone)]
pub struct Surface(Arc<MainThreadBound<Retained<UIView>>>);

impl fmt::Debug for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Surface").finish_non_exhaustive()
    }
}

impl HasWindowHandle for Surface {
    #[allow(unsafe_code, reason = "the handle is of a view that this keeps")]
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let main = MainThreadMarker::new().ok_or(HandleError::Unavailable)?;
        let view = std::ptr::NonNull::from(&**self.0.get(main)).cast();
        let raw = RawWindowHandle::UiKit(UiKitWindowHandle::new(view));
        // SAFETY: the view lives for as long as `self`, which the handle borrows.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::uikit())
    }
}

pub(crate) fn kind() -> Kind {
    if cfg!(target_os = "tvos") {
        return Kind {
            device: DeviceClass::Tv,
            feel: Feel::Room,
        };
    }
    let pad = MainThreadMarker::new().is_some_and(|main| {
        UIDevice::currentDevice(main).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
    });
    Kind {
        device: if pad {
            DeviceClass::Tablet
        } else {
            DeviceClass::Phone
        },
        feel: Feel::Ios,
    }
}

pub(crate) type Events = ();

#[allow(clippy::unnecessary_wraps, reason = "a desktop may have no event loop")]
pub(crate) fn begin(_: bool) -> Result<(Events, Waken), Error> {
    // However often it is woken before it comes to it, it goes round once.
    let due = Arc::new(AtomicBool::new(false));
    Ok((
        (),
        Arc::new(move || {
            if !due.swap(true, Ordering::AcqRel) {
                let due = Arc::clone(&due);
                DispatchQueue::main().exec_async(move || {
                    due.store(false, Ordering::Release);
                    if let Some(running) = running() {
                        running.woken();
                    }
                });
            }
        }),
    ))
}

pub(crate) fn run(app: App) -> Result<(), Error> {
    let main = MainThreadMarker::new()
        .ok_or_else(|| Error::Loop("It has to be begun on the main thread.".to_owned()))?;
    let running = Running {
        common: app.common(),
        opener: app.opener,
        another: app.another,
        windows: RefCell::default(),
    };
    RUNNING.with(|r| {
        let _ = r.set(Rc::new(running));
    });
    let delegate = NSString::from_class(Delegate::class());
    UIApplication::main(None, Some(&delegate), main)
}

thread_local! {
    static RUNNING: OnceCell<Rc<Running>> = const { OnceCell::new() };
}

fn running() -> Option<Rc<Running>> {
    RUNNING.with(|r| r.get().cloned())
}

struct Running {
    common: Common,
    opener: Opener,
    another: Option<Box<dyn Fn() -> Window>>,
    /// By the session that the system knows each by. It takes a scene away from an
    /// application in the background, and gives another to the same session.
    windows: RefCell<HashMap<String, Rc<Open>>>,
}

/// A window that is open, whether it has a scene or not.
struct Open {
    pane: Rc<RefCell<Pane>>,
    paints: RefCell<Paints>,
    seat: RefCell<Option<Rc<Seat>>>,
}

impl Open {
    fn seat(&self) -> Option<Rc<Seat>> {
        self.seat.borrow().clone()
    }

    /// Something happened, and there may be a frame to draw.
    fn poke(&self) {
        if let Some(seat) = self.seat() {
            seat.starts();
        }
    }

    fn input(&self, event: &InputEvent) -> prismata_ui::EventOutcome {
        let now = running().map_or_default(|r| r.common.now());
        let outcome = self.pane.borrow().input(event, now);
        self.poke();
        outcome
    }

    fn set_hidden(&self, hidden: bool) {
        let now = running().map_or_default(|r| r.common.now());
        self.pane.borrow_mut().set_hidden(hidden, now);
        let Some(seat) = self.seat() else { return };
        if hidden {
            seat.stops();
        } else {
            // The person may have been in the settings meanwhile.
            seat.look_again();
            seat.starts();
        }
    }
}

impl Running {
    /// The system is short of memory.
    fn spares(&self) {
        let windows: Vec<_> = self.windows.borrow().values().cloned().collect();
        for open in windows {
            if let Some(seat) = open.seat.borrow().as_ref() {
                seat.spares();
            }
        }
    }

    fn woken(&self) {
        self.common.spawner.run();
        let windows: Vec<_> = self.windows.borrow().values().cloned().collect();
        for open in windows {
            open.pane.borrow().bring();
            open.poke();
        }
        self.ask_for_scenes();
    }

    /// Asks the system for a scene for each window that waits. Where it gives an
    /// application only one, there is no other window.
    fn ask_for_scenes(&self) {
        let waits = self.opener.waiting.borrow().len();
        if waits == 0 || self.windows.borrow().is_empty() {
            return;
        }
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let app = UIApplication::sharedApplication(main);
        if !app.supportsMultipleScenes() {
            self.opener.waiting.borrow_mut().clear();
            return;
        }
        for _ in 0..waits {
            #[allow(deprecated, reason = "what it says to use instead is of iOS 17")]
            app.requestSceneSessionActivation_userActivity_options_errorHandler(
                None, None, None, None,
            );
        }
    }

    fn connect(&self, scene: &UIWindowScene, session: &UISceneSession, main: MainThreadMarker) {
        let id = session.persistentIdentifier().to_string();
        let was = self.windows.borrow().get(&id).cloned();
        let open = was.or_else(|| {
            let mut waiting = self.opener.waiting.borrow_mut();
            let first = (!waiting.is_empty()).then(|| waiting.remove(0));
            drop(waiting);
            let window = first.or_else(|| self.another.as_ref().map(|another| another()))?;
            let open = Rc::new(Open {
                pane: Rc::new(RefCell::new((window.make)(&self.common))),
                paints: RefCell::new(window.paints),
                seat: RefCell::default(),
            });
            scene.setTitle(Some(&NSString::from_str(&window.title)));
            self.windows.borrow_mut().insert(id, Rc::clone(&open));
            Some(open)
        });
        let Some(open) = open else {
            // The person asked for another window of an application that has none.
            UIApplication::sharedApplication(main)
                .requestSceneSessionDestruction_options_errorHandler(session, None, None);
            return;
        };
        open.pane.borrow_mut().lost();
        let seat = Seat::new(&open, scene, &self.common, main);
        *open.seat.borrow_mut() = Some(seat);
        open.poke();
    }

    fn of(&self, scene: &UIScene) -> Option<Rc<Open>> {
        let id = scene.session().persistentIdentifier().to_string();
        self.windows.borrow().get(&id).cloned()
    }
}

define_class!(
    // SAFETY: a responder that adds nothing its class forbids, with no `Drop`.
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrismataShellDelegate"]
    struct Delegate;

    // SAFETY: nothing is asked of one but what its class does already.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the methods have the types that the protocol gives them.
    unsafe impl UIApplicationDelegate for Delegate {
        /// The scene's delegate is named here, so that an application has no name
        /// of the library's to write in its `Info.plist`.
        #[unsafe(method_id(application:configurationForConnectingSceneSession:options:))]
        fn configures(
            &self,
            _: &UIApplication,
            session: &UISceneSession,
            _: &UISceneConnectionOptions,
        ) -> Retained<UISceneConfiguration> {
            configured(session, self.mtm())
        }

        #[unsafe(method(applicationDidReceiveMemoryWarning:))]
        fn short_of_memory(&self, _: &UIApplication) {
            if let Some(running) = running() {
                running.spares();
            }
        }

        /// The person closed these, or the system did for good.
        #[unsafe(method(application:didDiscardSceneSessions:))]
        fn discarded(&self, _: &UIApplication, sessions: &NSSet<UISceneSession>) {
            if let Some(running) = running() {
                for session in sessions {
                    let id = session.persistentIdentifier().to_string();
                    let gone = running.windows.borrow_mut().remove(&id);
                    drop(gone);
                }
            }
        }
    }
);

#[allow(unsafe_code, reason = "naming a class of this file's")]
fn configured(session: &UISceneSession, main: MainThreadMarker) -> Retained<UISceneConfiguration> {
    let role = session.role();
    let its = UISceneConfiguration::configurationWithName_sessionRole(None, &role, main);
    // SAFETY: the class is a scene's delegate.
    unsafe { its.setDelegateClass(Some(Scene::class())) };
    its
}

define_class!(
    // SAFETY: a responder that adds nothing its class forbids, with no `Drop`.
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrismataShellScene"]
    struct Scene;

    // SAFETY: nothing is asked of one but what its class does already.
    unsafe impl NSObjectProtocol for Scene {}

    // SAFETY: the methods have the types that the protocol gives them.
    unsafe impl UISceneDelegate for Scene {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn connects(
            &self,
            scene: &UIScene,
            session: &UISceneSession,
            _: &UISceneConnectionOptions,
        ) {
            if let (Some(running), Some(scene)) = (running(), scene.downcast_ref::<UIWindowScene>())
            {
                running.connect(scene, session, self.mtm());
            }
        }

        /// The scene is gone, and what was drawn. The window's state stays: the
        /// same session may have another scene.
        #[unsafe(method(sceneDidDisconnect:))]
        fn disconnected(&self, scene: &UIScene) {
            if let Some(open) = running().and_then(|r| r.of(scene)) {
                let seat = open.seat.borrow_mut().take();
                drop(seat);
                open.pane.borrow_mut().unseat();
            }
        }

        #[unsafe(method(sceneWillEnterForeground:))]
        fn comes(&self, scene: &UIScene) {
            if let Some(open) = running().and_then(|r| r.of(scene)) {
                open.set_hidden(false);
            }
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn goes(&self, scene: &UIScene) {
            if let Some(open) = running().and_then(|r| r.of(scene)) {
                open.set_hidden(true);
            }
        }

        /// Something of the system's is over it, as a call.
        #[unsafe(method(sceneWillResignActive:))]
        fn rests(&self, scene: &UIScene) {
            if let Some(open) = running().and_then(|r| r.of(scene)) {
                let _ = open.input(&InputEvent::Away);
            }
        }
    }
);
