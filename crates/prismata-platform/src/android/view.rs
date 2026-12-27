//! What a person types on Android, and what `TalkBack` reads there (design 08
//! §3 and §4).
//!
//! Android asks a view for both, so the library has one of its own:
//! `android/java/prismata/platform/PrismataView.java`. It hands everything on to
//! here. The handles, the magnifier and the menu around what a finger selects are
//! Android's own, put where the words are by `Handles.java`.
//!
//! Java asks back while it is told something: showing the keyboard asks what the
//! field is. So nothing is borrowed while Java is called.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JFloatArray, JIntArray, JLongArray, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};
use prismata_a11y::Source;
use prismata_text::typing::{Clipboard, Notice, Watch};
use prismata_text::{Change, Rect, Typing};

use super::reader::Reading;
use super::{Asked, Object, words};

/// A key that went down or came up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AndroidPress {
    /// Android's number for it, as in `KeyEvent`.
    pub code: i32,
    /// The letter it is, without Control. Nothing for a key that is none, and
    /// for an accent that waits for its letter.
    pub letter: Option<char>,
    /// What was held with it, as in `KeyEvent.getMetaState`.
    pub meta: i32,
    /// It is held down.
    pub repeat: bool,
    /// It is a remote's, or a controller's.
    pub remote: bool,
    /// It went down.
    pub down: bool,
}

/// What a bridge asks of whoever has the window.
pub trait AndroidKeys {
    /// A key. Returns whether it meant something: Back with nothing to go back
    /// from is the system's, and leaves the application.
    fn press(&self, press: AndroidPress) -> bool;

    /// Something was done, and a frame is to be drawn. A keyboard makes several
    /// calls for one letter, so this only asks for the frame (S-02).
    fn changed(&self);
}

/// Where the ends of what is selected stand, and the field.
type Places = [Option<Rect>; 3];

pub(super) struct Bridge {
    vm: JavaVM,
    view: Object,
    typing: Rc<dyn Typing>,
    pub(super) source: Rc<dyn Source>,
    pub(super) keys: Rc<dyn AndroidKeys>,
    watch: RefCell<Watch>,
    places: Cell<Places>,
    /// How many pixels there are to a point.
    scale: Cell<f64>,
    pub(super) reading: Reading,
}

thread_local! {
    static BRIDGES: RefCell<HashMap<jlong, Rc<Bridge>>> = RefCell::default();
    static NEXT: Cell<jlong> = const { Cell::new(1) };
}

/// A view's bridge. Nothing is held while it is used.
pub(super) fn bridge(id: jlong) -> Option<Rc<Bridge>> {
    BRIDGES.with_borrow(|all| all.get(&id).cloned())
}

/// Android's keyboard and its assistive technology, for one `PrismataView`.
pub struct AndroidView {
    id: jlong,
    bridge: Rc<Bridge>,
}

impl core::fmt::Debug for AndroidView {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AndroidView")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl AndroidView {
    /// Lets a keyboard type into what `typing` has, and `TalkBack` read `source`,
    /// through `view`, a `prismata.platform.PrismataView`.
    ///
    /// # Errors
    ///
    /// Java's own, where the object is not one.
    pub fn new(
        env: &mut Env<'_>,
        view: &JObject<'_>,
        typing: Rc<dyn Typing>,
        source: Rc<dyn Source>,
        keys: Rc<dyn AndroidKeys>,
    ) -> Asked<Self> {
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        let bridge = Rc::new(Bridge {
            vm: env.get_java_vm()?,
            view: env.new_global_ref(view)?,
            typing,
            source,
            keys,
            watch: RefCell::new(Watch::new()),
            places: Cell::default(),
            scale: Cell::new(1.0),
            reading: Reading::default(),
        });
        bridge.measure(env)?;
        BRIDGES.with_borrow_mut(|all| all.insert(id, Rc::clone(&bridge)));
        let this = Self { id, bridge };
        env.call_method(view, jni_str!("bridge"), jni_sig!("(J)V"), &[id.into()])?;
        Ok(this)
    }

    /// Tells Android what the last frame changed. A host calls this after each.
    pub fn frame(&self) {
        self.bridge.ask(|env, bridge| bridge.frame(env));
    }
}

impl Drop for AndroidView {
    fn drop(&mut self) {
        self.bridge.ask(|env, bridge| {
            let none: jlong = 0;
            let view = &bridge.view;
            env.call_method(view, jni_str!("bridge"), jni_sig!("(J)V"), &[none.into()])?;
            Ok(())
        });
        BRIDGES.with_borrow_mut(|all| all.remove(&self.id));
    }
}

impl Bridge {
    /// Calls Java, and goes on where it threw: a frame is not to end the
    /// application because a keyboard was not there.
    fn ask<T>(&self, ask: impl FnOnce(&mut Env<'_>, &Self) -> Asked<T>) -> Option<T> {
        self.vm
            .attach_current_thread(|env| {
                let asked = ask(env, self);
                if asked.is_err() {
                    env.exception_clear();
                }
                asked
            })
            .ok()
    }

    /// The screen may be another than it was, with more pixels to a point.
    fn measure(&self, env: &mut Env<'_>) -> Asked<()> {
        let asked = env.call_method(&self.view, jni_str!("density"), jni_sig!("()F"), &[])?;
        let scale = f64::from(asked.f()?);
        if scale > 0.0 {
            self.scale.set(scale);
            self.source.set_scale(scale);
        }
        Ok(())
    }

    fn tell(&self, env: &mut Env<'_>, what: &jni::strings::JNIStr) -> Asked<()> {
        env.call_method(&self.view, what, jni_sig!("()V"), &[])?;
        Ok(())
    }

    fn frame(&self, env: &mut Env<'_>) -> Asked<()> {
        self.measure(env)?;
        let notices = self.watch.borrow_mut().look(&*self.typing);
        for notice in notices {
            match notice {
                Notice::Began(_) => self.tell(env, jni_str!("began"))?,
                Notice::Ended => self.tell(env, jni_str!("ended"))?,
                Notice::Words(_) => self.tell(env, jni_str!("other"))?,
                Notice::Selected(_) => self.tell(env, jni_str!("selected"))?,
                // Where all of it stands is told below.
                Notice::Moved(_) => {}
            }
        }
        let now = self.typing.standing();
        let end = |at| self.typing.caret(at);
        let places = [
            now.as_ref().and_then(|s| end(s.selected().start)),
            now.as_ref().and_then(|s| end(s.selected().end)),
            self.typing.field(),
        ];
        if self.places.replace(places) != places && now.is_some() {
            self.tell(env, jni_str!("moved"))?;
        }
        self.reading.frame(env, &self.view, &*self.source)
    }

    /// Does something to the words, which the keyboard knows of.
    pub(super) fn does(&self, change: Change) -> bool {
        let did = self.typing.change(change);
        self.watch.borrow_mut().knows(&*self.typing);
        self.keys.changed();
        did
    }

    /// Whether the field that is typed in is that one.
    pub(super) fn types_into(&self, field: u64) -> bool {
        self.typing.standing().is_some_and(|s| s.field == field)
    }

    fn point(&self, x: jfloat, y: jfloat) -> (f64, f64) {
        let scale = self.scale.get();
        (f64::from(x) / scale, f64::from(y) / scale)
    }

    #[allow(
        clippy::cast_possible_truncation,
        reason = "Android counts a view's pixels in single precision"
    )]
    fn pixels(&self, points: f64) -> jfloat {
        (points * self.scale.get()) as jfloat
    }
}

fn unit(at: usize) -> jint {
    jint::try_from(at).unwrap_or(jint::MAX)
}

fn place(at: jint) -> usize {
    usize::try_from(at).unwrap_or(0)
}

fn stretch(from: jint, to: jint) -> Range<usize> {
    place(from)..place(to).max(place(from))
}

/// Android's clipboard. It is read only when a person pastes.
pub struct AndroidClipboard {
    vm: JavaVM,
    context: Object,
    /// Where the library's own Java is found. A class is not found by its name
    /// from every thread, and an object always knows its own.
    board: jni::refs::Global<JClass<'static>>,
}

impl core::fmt::Debug for AndroidClipboard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AndroidClipboard").finish_non_exhaustive()
    }
}

impl AndroidClipboard {
    /// The clipboard of `context`: an activity, or the application.
    ///
    /// # Errors
    ///
    /// Java's own, where the library's classes are not in the application.
    pub fn new(env: &mut Env<'_>, context: &JObject<'_>) -> Asked<Self> {
        let board = env.find_class(jni_str!("prismata/platform/Board"))?;
        Ok(Self {
            vm: env.get_java_vm()?,
            context: env.new_global_ref(context)?,
            board: env.new_global_ref(board)?,
        })
    }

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

impl Clipboard for AndroidClipboard {
    fn words(&self) -> Option<String> {
        self.ask(|env| {
            let context = env.new_local_ref(&self.context)?;
            let words = env
                .call_static_method(
                    &self.board,
                    jni_str!("words"),
                    jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"),
                    &[(&context).into()],
                )?
                .l()?;
            if words.is_null() {
                return Ok(None);
            }
            let words = env.cast_local::<JString<'_>>(words)?;
            words.try_to_string(env).map(Some)
        })
        .flatten()
    }

    fn put(&self, words: &str) {
        self.ask(|env| {
            let context = env.new_local_ref(&self.context)?;
            let words = env.new_string(words)?;
            env.call_static_method(
                &self.board,
                jni_str!("put"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
                &[(&context).into(), (&words).into()],
            )?;
            Ok(())
        });
    }
}

// ------------------------------------------------------------- Java's side

/// A method of `PrismataView` that Java finds by its name. A panic becomes an
/// exception there, and does not cross into Java as one.
macro_rules! native {
    ($name:ident($env:ident, $bridge:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block) => {
        #[allow(unsafe_code, reason = "a name that Java looks up")]
        #[unsafe(no_mangle)]
        extern "system" fn $name<'l>(
            mut env: EnvUnowned<'l>,
            _: JClass<'l>,
            id: jlong
            $(, $a: $t)*
        ) $(-> $r)? {
            env.with_env(|$env| -> Asked<_> {
                let Some($bridge) = $crate::android::view::bridge(id) else {
                    return Ok(Default::default());
                };
                $body
            })
            .resolve::<ThrowRuntimeExAndDefault>()
        }
    };
}
pub(super) use native;

native!(Java_prismata_platform_PrismataView_standing(env, bridge) -> JLongArray<'l> {
    let Some(now) = bridge.typing.standing() else {
        return Ok(JLongArray::default());
    };
    let composed = now.composing.clone().map_or((-1, -1), |c| (unit(c.start), unit(c.end)));
    let selected = now.selected();
    let all = [
        // Java only asks whether it is the same.
        now.field.cast_signed(),
        unit(now.length).into(),
        unit(selected.start).into(),
        unit(selected.end).into(),
        composed.0.into(),
        composed.1.into(),
    ];
    let out = JLongArray::new(env, all.len())?;
    out.set_region(env, 0, &all)?;
    Ok(out)
});

native!(Java_prismata_platform_PrismataView_entry(env, bridge) -> JIntArray<'l> {
    let Some(entry) = bridge.typing.entry() else {
        return Ok(JIntArray::default());
    };
    let all = [
        words::kind(entry),
        words::options(entry),
        entry.read_only.into(),
        entry.secret.into(),
    ];
    let out = JIntArray::new(env, all.len())?;
    out.set_region(env, 0, &all)?;
    Ok(out)
});

native!(Java_prismata_platform_PrismataView_words(env, bridge, from: jint, to: jint) -> JString<'l> {
    env.new_string(bridge.typing.words(stretch(from, to)))
});

native!(Java_prismata_platform_PrismataView_insert(env, bridge, words: JString<'l>) {
    let words = words.try_to_string(env)?;
    // A keyboard may send the return key as a letter.
    bridge.does(if words == "\n" {
        Change::Return
    } else {
        Change::Insert { words, over: None }
    });
    Ok(())
});

native!(Java_prismata_platform_PrismataView_compose(env, bridge, words: JString<'l>) {
    let words = words.try_to_string(env)?;
    let end = words.encode_utf16().count();
    bridge.does(Change::Compose {
        words,
        selected: Some(end..end),
        over: None,
    });
    Ok(())
});

native!(Java_prismata_platform_PrismataView_composeAgain(_env, bridge, from: jint, to: jint) {
    bridge.does(Change::ComposeAgain(stretch(from, to)));
    Ok(())
});

native!(Java_prismata_platform_PrismataView_select(_env, bridge, from: jint, to: jint) {
    bridge.does(Change::Select {
        anchor: place(from),
        focus: place(to),
    });
    Ok(())
});

native!(Java_prismata_platform_PrismataView_eraseAround(_env, bridge, before: jint, after: jint) {
    bridge.does(Change::EraseAround {
        before: place(before),
        after: place(after),
    });
    Ok(())
});

native!(Java_prismata_platform_PrismataView_act(_env, bridge, what: jint) -> jboolean {
    let change = match what {
        0 => Change::Copy,
        1 => Change::Cut,
        2 => Change::Paste,
        3 => Change::SelectAll,
        4 => Change::Return,
        5 => Change::Undo,
        6 => Change::Redo,
        7 => Change::Finish,
        _ => return Ok(false),
    };
    Ok(bridge.does(change))
});

native!(Java_prismata_platform_PrismataView_caret(env, bridge, at: jint) -> JFloatArray<'l> {
    let Some(caret) = bridge.typing.caret(place(at)) else {
        return Ok(JFloatArray::default());
    };
    let all = [
        bridge.pixels(caret.x),
        bridge.pixels(caret.y),
        bridge.pixels(caret.y + caret.height),
    ];
    let out = JFloatArray::new(env, all.len())?;
    out.set_region(env, 0, &all)?;
    Ok(out)
});

native!(Java_prismata_platform_PrismataView_field(env, bridge) -> JFloatArray<'l> {
    let Some(field) = bridge.typing.field() else {
        return Ok(JFloatArray::default());
    };
    let all = [
        bridge.pixels(field.x),
        bridge.pixels(field.y),
        bridge.pixels(field.x + field.width),
        bridge.pixels(field.y + field.height),
    ];
    let out = JFloatArray::new(env, all.len())?;
    out.set_region(env, 0, &all)?;
    Ok(out)
});

native!(Java_prismata_platform_PrismataView_nearest(_env, bridge, x: jfloat, y: jfloat) -> jint {
    Ok(bridge.typing.nearest(bridge.point(x, y)).map_or(-1, unit))
});

native!(Java_prismata_platform_PrismataView_key(
    _env, bridge, code: jint, letter: jint, meta: jint, repeat: jboolean, remote: jboolean,
    down: jboolean
) -> jboolean {
    let letter = u32::try_from(letter).ok().and_then(char::from_u32);
    let did = bridge.keys.press(AndroidPress {
        code,
        letter: letter.filter(|c| !c.is_control()),
        meta,
        repeat,
        remote,
        down,
    });
    if did {
        // What a key did is told to the keyboard, and it does not begin again.
        bridge.watch.borrow_mut().knows(&*bridge.typing);
        bridge.keys.changed();
    }
    Ok(did)
});
