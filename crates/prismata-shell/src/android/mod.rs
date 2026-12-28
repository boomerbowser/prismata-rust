//! An application on Android and Android TV: an activity for each window, and one
//! view in it that the library draws in (S-02). The Java half is
//! `android/java/prismata/shell`.
//!
//! Android makes the activity and not the application, takes a window's surface
//! away whenever it is not seen, and may make another activity for the same
//! window. What the window holds stays here all the while.

mod says;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject};
use jni::refs::Global;
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};
use prismata_platform::android::{
    AndroidClipboard, AndroidKeys, AndroidPlatform, AndroidPress, AndroidView,
};
use prismata_platform::settings::Notices;
use prismata_platform::{Platform, Watcher};
use prismata_ui::{DeviceClass, EventOutcome, Feel, InputEvent, Key, KeyEvent, SizeClass};
use raw_window_handle::{
    AndroidNdkWindowHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle,
    RawWindowHandle, WindowHandle,
};

use crate::app::{App, Common, Error, Opener, Paints, Window};
use crate::paint::Painter;
use crate::pane::{Extent, Kind, Pane, Rest};
use crate::task::Waken;

type Asked<T> = jni::errors::Result<T>;
type Object = Global<JObject<'static>>;

#[allow(unsafe_code, reason = "Android's own, for a surface of Java's")]
#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}

/// Android's own window, which counts who has it.
struct Native(NonNull<c_void>);

// SAFETY: Android counts and uses one from any thread.
#[allow(unsafe_code, reason = "what Android says of it")]
unsafe impl Send for Native {}
// SAFETY: as above.
#[allow(unsafe_code, reason = "what Android says of it")]
unsafe impl Sync for Native {}

impl Drop for Native {
    #[allow(unsafe_code, reason = "giving back what was taken")]
    fn drop(&mut self) {
        // SAFETY: it was taken once, by `ANativeWindow_fromSurface`.
        unsafe { ANativeWindow_release(self.0.as_ptr()) };
    }
}

/// What a window is drawn on. It can be handed to a graphics library, on any
/// thread. Android takes it away when the window is not seen: the painter that has
/// it is dropped then, and is not to draw on it afterwards.
#[derive(Clone)]
pub struct Surface(Arc<Native>);

impl fmt::Debug for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Surface").finish_non_exhaustive()
    }
}

impl Surface {
    #[allow(unsafe_code, reason = "Android's own, for a surface of Java's")]
    fn of(env: &Env<'_>, surface: &JObject<'_>) -> Option<Self> {
        // SAFETY: both are the ones that Java gave to this call.
        let window =
            unsafe { ANativeWindow_fromSurface(env.get_raw().cast(), surface.as_raw().cast()) };
        NonNull::new(window).map(|window| Self(Arc::new(Native(window))))
    }
}

impl HasWindowHandle for Surface {
    #[allow(unsafe_code, reason = "the handle is of a window that this keeps")]
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(self.0.0));
        // SAFETY: the window lives for as long as `self`, which the handle borrows.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}

/// Java, and the class whose object a window's view is. A class is not found by
/// its name from every thread.
#[derive(Clone)]
struct Java {
    vm: Arc<JavaVM>,
    stage: Arc<Global<JClass<'static>>>,
}

impl Java {
    /// Asks, and goes on where Java threw.
    fn ask<T>(&self, ask: impl FnOnce(&mut Env<'_>) -> Asked<T>) -> Option<T> {
        self.vm
            .attach_current_thread(|env| {
                let asked = ask(env);
                if asked.is_err() {
                    env.exception_clear();
                }
                asked
            })
            .ok()
    }
}

thread_local! {
    static JAVA: RefCell<Option<Java>> = const { RefCell::new(None) };
    /// What the device is, which only an activity can say.
    static KIND: Cell<Kind> = const { Cell::new(PHONE) };
    /// Every application that has a window here or waits for one. There is one, but
    /// for the moment that the last window of one closes and it is begun again.
    static ALL: RefCell<Vec<Rc<Running>>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<jlong> = const { Cell::new(0) };
}

const PHONE: Kind = Kind {
    device: DeviceClass::Phone,
    feel: Feel::Android { density: 1.0 },
};

pub(crate) fn kind() -> Kind {
    KIND.get()
}

pub(crate) type Events = ();

pub(crate) fn begin(_: bool) -> Result<(Events, Waken), Error> {
    let java = JAVA.with_borrow(Clone::clone).ok_or_else(|| {
        Error::Loop("An activity begins an application, by `prismata_shell::android!`.".to_owned())
    })?;
    let waken = move || {
        // However often it is woken before it comes to it, it goes round once.
        if !DUE.swap(true, Ordering::AcqRel) {
            java.ask(|env| {
                env.call_static_method(&*java.stage, jni_str!("wake"), jni_sig!("()V"), &[])?;
                Ok(())
            });
        }
    };
    Ok(((), Arc::new(waken)))
}

static DUE: AtomicBool = AtomicBool::new(false);

#[allow(clippy::unnecessary_wraps, reason = "a desktop's may fail")]
pub(crate) fn run(app: App) -> Result<(), Error> {
    let running = Running {
        common: app.common(),
        opener: app.opener,
        another: app.another,
        windows: RefCell::default(),
    };
    ALL.with_borrow_mut(|all| all.push(Rc::new(running)));
    Ok(())
}

struct Running {
    common: Common,
    opener: Opener,
    another: Option<Box<dyn Fn() -> Window>>,
    windows: RefCell<HashMap<jlong, Rc<Open>>>,
}

/// A window that is open, whether it has an activity or not.
struct Open {
    running: std::rc::Weak<Running>,
    pane: Rc<RefCell<Pane>>,
    paints: RefCell<Paints>,
    seat: RefCell<Option<Rc<Seat>>>,
}

/// Everything that a window has only while it has an activity.
struct Seat {
    java: Java,
    stage: Object,
    /// None while Android has the surface.
    painter: RefCell<Option<Box<dyn Painter>>>,
    view: AndroidView,
    platform: AndroidPlatform,
    watcher: RefCell<Watcher>,
    /// The system says that a setting may have changed.
    noticed: Rc<Cell<bool>>,
    _notices: Notices,
}

impl Seat {
    fn tell(&self, what: &jni::strings::JNIStr) {
        self.java.ask(|env| {
            env.call_method(&self.stage, what, jni_sig!("()V"), &[])?;
            Ok(())
        });
    }
}

impl Open {
    fn seat(&self) -> Option<Rc<Seat>> {
        self.seat.borrow().clone()
    }

    fn now(&self) -> std::time::Duration {
        self.running
            .upgrade()
            .map_or_default(|running| running.common.now())
    }

    /// Something happened, and there may be a frame to draw.
    fn poke(&self) {
        if let Some(seat) = self.seat() {
            seat.tell(jni_str!("soon"));
        }
    }

    fn input(&self, event: &InputEvent) -> EventOutcome {
        self.pane.borrow().input(event, self.now())
    }

    /// Draws what changed. What is next is in milliseconds, and nothing less than
    /// nought.
    fn frame(&self, extent: Extent) -> jlong {
        let Some(seat) = self.seat() else { return -1 };
        if seat.noticed.take() {
            let settings = seat.watcher.borrow_mut().look(seat.platform.settings());
            if let Some(settings) = settings {
                self.pane.borrow().set_settings(settings);
            }
        }
        let now = self.now();
        let drew = {
            let mut painter = seat.painter.borrow_mut();
            // Without a surface there is nothing to draw on, and it asks again
            // when there is.
            let Some(painter) = painter.as_deref_mut() else {
                return -1;
            };
            let mut pane = self.pane.borrow_mut();
            pane.resize(extent);
            pane.frame(now, painter)
        };
        // The pane is let go of first: the system asks back while it is told.
        if drew {
            seat.view.frame();
        }
        let rest = self.pane.borrow().rest();
        match rest {
            Rest::Frame => 0,
            // Not before then, and at least one, for nought is a frame.
            Rest::Until(at) => {
                let after = at.saturating_sub(now).as_millis();
                jlong::try_from(after)
                    .unwrap_or(jlong::MAX)
                    .saturating_add(1)
            }
            Rest::Idle => -1,
        }
    }
}

impl Running {
    fn has_more(&self) -> bool {
        self.another.is_some() || !self.opener.waiting.borrow().is_empty()
    }

    fn windows(&self) -> Vec<Rc<Open>> {
        self.windows.borrow().values().cloned().collect()
    }

    fn woken(&self) {
        self.common.spawner.run();
        let windows = self.windows();
        for open in &windows {
            open.pane.borrow().bring();
            open.poke();
        }
        if self.opener.ends.take() {
            for seat in windows.iter().filter_map(|open| open.seat()) {
                seat.tell(jni_str!("end"));
            }
            return;
        }
        let waits = self.opener.waiting.borrow().len();
        let Some(seat) = windows.iter().find_map(|open| open.seat()) else {
            return;
        };
        if waits > 0 && KIND.get().device != DeviceClass::Tablet {
            self.opener.waiting.borrow_mut().clear();
            return;
        }
        for _ in 0..waits {
            seat.tell(jni_str!("another"));
        }
    }

    /// Makes a window for an activity that has none.
    fn make(self: &Rc<Self>) -> Option<(jlong, Rc<Open>)> {
        let mut waiting = self.opener.waiting.borrow_mut();
        let first = (!waiting.is_empty()).then(|| waiting.remove(0));
        drop(waiting);
        let window = first.or_else(|| self.another.as_ref().map(|another| another()))?;
        let open = Rc::new(Open {
            running: Rc::downgrade(self),
            pane: Rc::new(RefCell::new((window.make)(&self.common))),
            paints: RefCell::new(window.paints),
            seat: RefCell::default(),
        });
        // An activity that Android kept from an earlier process names a window of
        // that one, which is not to be taken for one of these.
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let since = since.map_or(1, |s| jlong::try_from(s.as_micros()).unwrap_or(1));
        let id = NEXT.get().saturating_add(1).max(since);
        NEXT.set(id);
        self.windows.borrow_mut().insert(id, Rc::clone(&open));
        Some((id, open))
    }
}

fn all() -> Vec<Rc<Running>> {
    ALL.with_borrow(Clone::clone)
}

fn open(id: jlong) -> Option<Rc<Open>> {
    all()
        .iter()
        .find_map(|running| running.windows.borrow().get(&id).cloned())
}

struct Keys(std::rc::Weak<Open>);

impl AndroidKeys for Keys {
    fn press(&self, press: AndroidPress) -> bool {
        let Some(open) = self.0.upgrade() else {
            return false;
        };
        let outcome = open.input(&InputEvent::Key(KeyEvent {
            key: says::key(press.code, press.letter),
            code: None,
            down: press.down,
            repeat: press.repeat,
            with: says::modifiers(press.meta),
            remote: press.remote,
        }));
        open.poke();
        outcome == EventOutcome::Handled
    }

    fn changed(&self) {
        if let Some(open) = self.0.upgrade() {
            open.poke();
        }
    }
}

/// Begins the application, for [`android!`](crate::android). `env` and `class` are
/// what Java calls a native method with.
#[doc(hidden)]
#[allow(unsafe_code, reason = "what Java calls with")]
pub fn application<E: fmt::Display>(env: *mut c_void, begins: impl FnOnce() -> Result<(), E>) {
    // SAFETY: Java calls a native method with its environment, on this thread.
    let mut env = unsafe { EnvUnowned::from_raw(env.cast()) };
    env.with_env(|env| -> Asked<()> {
        let stage = env.find_class(jni_str!("prismata/shell/Stage"))?;
        let java = Java {
            vm: Arc::new(env.get_java_vm()?),
            stage: Arc::new(env.new_global_ref(stage)?),
        };
        JAVA.set(Some(java));
        if let Err(why) = begins() {
            // An application that cannot begin says why in Android's log.
            env.throw(why.to_string())?;
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

fn seat(
    env: &mut Env<'_>,
    open: &Rc<Open>,
    stage: &JObject<'_>,
    activity: &JObject<'_>,
    services: &JObject<'_>,
) -> Asked<Option<Seat>> {
    let Some(java) = JAVA.with_borrow(Clone::clone) else {
        return Ok(None);
    };
    let platform = AndroidPlatform::new(env, services)?;
    let clipboard = AndroidClipboard::new(env, activity)?;
    let watcher = Watcher::new(platform.settings());
    let pane = open.pane.borrow();
    pane.set_settings(watcher.last());
    pane.set_language(platform.settings().language());
    pane.set_clipboard(Rc::new(clipboard));
    let noticed = Rc::new(Cell::new(false));
    let (notes, whose) = (Rc::clone(&noticed), Rc::downgrade(open));
    let telling = platform.settings().on_notice(Box::new(move || {
        notes.set(true);
        if let Some(open) = whose.upgrade() {
            open.poke();
        }
    }));
    let keys = Rc::new(Keys(Rc::downgrade(open)));
    let view = AndroidView::new(env, stage, pane.typing(), pane.source(), keys)?;
    Ok(Some(Seat {
        java,
        stage: env.new_global_ref(stage)?,
        painter: RefCell::default(),
        view,
        platform,
        watcher: RefCell::new(watcher),
        noticed,
        _notices: telling,
    }))
}

/// A method of `Stage` that Java finds by its name. A panic becomes an exception
/// there.
macro_rules! native {
    ($name:ident($env:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block) => {
        #[allow(unsafe_code, reason = "a name that Java looks up")]
        #[unsafe(no_mangle)]
        extern "system" fn $name<'l>(mut env: EnvUnowned<'l>, _: JClass<'l> $(, $a: $t)*) $(-> $r)? {
            env.with_env(|$env| -> Asked<_> { $body })
                .resolve::<ThrowRuntimeExAndDefault>()
        }
    };
}

native!(Java_prismata_shell_Stage_needs(_env, window: jlong) -> jboolean {
    Ok(open(window).is_none() && !all().iter().any(|running| running.has_more()))
});

native!(Java_prismata_shell_Stage_begin(
    env,
    stage: JObject<'l>,
    activity: JObject<'l>,
    services: JObject<'l>,
    window: jlong,
    television: jboolean,
    narrowest: jint
) -> jlong {
    let scale = env.call_method(&stage, jni_str!("density"), jni_sig!("()F"), &[])?.f()?;
    KIND.set(if television {
        Kind { device: DeviceClass::Tv, feel: Feel::Room }
    } else {
        // The device, and not the window: what the narrower of its sides is.
        let compact = SizeClass::of(narrowest.into()) == SizeClass::Compact;
        Kind {
            device: if compact { DeviceClass::Phone } else { DeviceClass::Tablet },
            feel: Feel::Android { density: scale.into() },
        }
    });
    let was = open(window).map(|open| (window, open));
    let made = was.or_else(|| all().iter().find_map(Running::make));
    let Some((id, open)) = made else { return Ok(0) };
    open.pane.borrow_mut().lost();
    let seat = seat(env, &open, &stage, &activity, &services)?;
    *open.seat.borrow_mut() = seat.map(Rc::new);
    Ok(id)
});

native!(Java_prismata_shell_Stage_leave(_env, window: jlong, ends: jboolean) {
    if let Some(open) = open(window) {
        let seat = open.seat.borrow_mut().take();
        drop(seat);
        open.pane.borrow_mut().unseat();
    }
    if ends {
        for running in all() {
            let gone = running.windows.borrow_mut().remove(&window);
            drop(gone);
        }
        // One whose windows are all closed is over, and its state with it.
        let over = ALL.with_borrow_mut(|all| {
            let (go, stay) = std::mem::take(all)
                .into_iter()
                .partition::<Vec<_>, _>(|r| r.windows.borrow().is_empty());
            *all = stay;
            go
        });
        drop(over);
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_seen(_env, window: jlong, seen: jboolean) {
    if let Some(open) = open(window) {
        let now = open.now();
        open.pane.borrow_mut().set_hidden(!seen, now);
        // The person may have been in the settings meanwhile.
        if seen && let Some(seat) = open.seat() {
            seat.noticed.set(true);
        }
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_surface(env, window: jlong, surface: JObject<'l>) {
    let Some(open) = open(window) else { return Ok(()) };
    let Some(seat) = open.seat() else { return Ok(()) };
    // The one before is dropped here, before Android has its surface back.
    let was = seat.painter.borrow_mut().take();
    drop(was);
    if !surface.is_null()
        && let Some(surface) = Surface::of(env, &surface)
    {
        let painter = (open.paints.borrow_mut())(surface);
        *seat.painter.borrow_mut() = Some(painter);
        open.pane.borrow_mut().lost();
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_frame(_env, window: jlong, width: jfloat, height: jfloat, density: jfloat) -> jlong {
    Ok(open(window).map_or(-1, |open| {
        open.frame(Extent {
            width: width.into(),
            height: height.into(),
            scale: density.into(),
        })
    }))
});

native!(Java_prismata_shell_Stage_pointer(
    _env,
    window: jlong,
    id: jint,
    tool: jint,
    action: jint,
    button: jint,
    x: jfloat,
    y: jfloat,
    pressure: jfloat,
    meta: jint
) {
    let touch = says::Touch { id, tool, action, button, at: (x.into(), y.into()), pressure: pressure.into(), meta };
    if let (Some(open), Some(event)) = (open(window), says::pointer(touch)) {
        let _ = open.input(&InputEvent::Pointer(event));
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_wheel(_env, window: jlong, x: jfloat, y: jfloat, by_x: jfloat, by_y: jfloat) {
    if let Some(open) = open(window) {
        let _ = open.input(&InputEvent::Wheel(says::wheel((x.into(), y.into()), (by_x.into(), by_y.into()))));
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_away(_env, window: jlong) {
    if let Some(open) = open(window) {
        let _ = open.input(&InputEvent::Away);
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_spare(_env, window: jlong) {
    if let Some(open) = open(window)
        && let Some(seat) = open.seat()
        && let Some(painter) = seat.painter.borrow_mut().as_deref_mut()
    {
        painter.spare_memory();
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_back(_env, window: jlong) {
    if let Some(open) = open(window) {
        let _ = open.input(&InputEvent::Key(KeyEvent::down(Key::Back)));
        let _ = open.input(&InputEvent::Key(KeyEvent::down(Key::Back).up()));
    }
    Ok(())
});

native!(Java_prismata_shell_Stage_goesBack(_env, window: jlong) -> jboolean {
    Ok(open(window).is_some_and(|open| open.pane.borrow().goes_back()))
});

native!(Java_prismata_shell_Stage_woken(_env) {
    DUE.store(false, Ordering::Release);
    for running in all() {
        running.woken();
    }
    Ok(())
});
