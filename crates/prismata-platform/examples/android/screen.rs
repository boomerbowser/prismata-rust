//! The screen of S-01 in a `PrismataView`, for `tools/emulator.sh`. The checks
//! are in `Script.java`, which asks what a keyboard and `TalkBack` would ask.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{EnvUnowned, JavaVM, errors::ThrowRuntimeExAndDefault, jni_sig, jni_str};
use prismata_a11y::Source;
use prismata_platform::android::{AndroidClipboard, AndroidKeys, AndroidPress, AndroidView};
use prismata_text::Typing;
use prismata_ui::access::Listened;
use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
use prismata_ui::{DeviceClass, EventOutcome, Feel, InputEvent, Key, KeyEvent};

use crate::shopping::Shown;

type Done<T> = jni::errors::Result<T>;

struct App {
    shown: Shown,
    view: AndroidView,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

fn app() -> Option<Rc<App>> {
    APP.with_borrow(Clone::clone)
}

struct Keys {
    vm: JavaVM,
    view: jni::refs::Global<JObject<'static>>,
}

impl AndroidKeys for Keys {
    fn press(&self, press: AndroidPress) -> bool {
        let key = match press.code {
            4 => Key::Back,
            19 => Key::Up,
            20 => Key::Down,
            21 => Key::Left,
            22 => Key::Right,
            23 => Key::Select,
            61 => Key::Tab,
            66 => Key::Enter,
            67 => Key::Backspace,
            111 => Key::Escape,
            112 => Key::Delete,
            122 => Key::Home,
            123 => Key::End,
            _ => press.letter.map_or(Key::Other, Key::Char),
        };
        let with = Modifiers {
            shift: press.meta & 1 != 0,
            alt: press.meta & 2 != 0,
            control: press.meta & 0x1000 != 0,
            meta: press.meta & 0x1_0000 != 0,
        };
        let event = KeyEvent {
            key,
            code: None,
            down: press.down,
            repeat: press.repeat,
            with,
            remote: press.remote,
        };
        let did = app().map(|app| app.shown.input(&InputEvent::Key(event)));
        did == Some(EventOutcome::Handled)
    }

    fn changed(&self) {
        let _ = self.vm.attach_current_thread(|env| {
            env.call_method(&self.view, jni_str!("soon"), jni_sig!("()V"), &[])?;
            Done::Ok(())
        });
    }
}

macro_rules! native {
    ($name:ident($env:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block) => {
        #[allow(unsafe_code, reason = "a name that Java looks up")]
        #[unsafe(no_mangle)]
        extern "system" fn $name<'l>(mut env: EnvUnowned<'l>, _: JClass<'l> $(, $a: $t)*) $(-> $r)? {
            env.with_env(|$env| -> Done<_> { $body })
                .resolve::<ThrowRuntimeExAndDefault>()
        }
    };
}

native!(Java_prismata_probe_Surface_start(env, view: JObject<'l>, context: JObject<'l>, density: jfloat, television: jboolean) {
    let clipboard = Rc::new(AndroidClipboard::new(env, &context)?);
    let (feel, device) = if television {
        (Feel::Room, DeviceClass::Tv)
    } else {
        (Feel::Android { density: density.into() }, DeviceClass::Phone)
    };
    let shown = Shown::new(feel, device, Some(clipboard));
    let source: Rc<dyn Source> = Rc::new(Listened::new(&shown.screen));
    let typing: Rc<dyn Typing> = Rc::new(shown.screen.clone());
    let keys = Rc::new(Keys { vm: env.get_java_vm()?, view: env.new_global_ref(&view)? });
    let view = AndroidView::new(env, &view, typing, source, keys)?;
    APP.set(Some(Rc::new(App { shown, view })));
    Ok(())
});

native!(Java_prismata_probe_Surface_stop(_env) {
    APP.set(None);
    Ok(())
});

native!(Java_prismata_probe_Surface_frame(_env, width: jfloat, height: jfloat) {
    if let Some(app) = app() {
        app.shown.lay_out(width.into(), height.into());
        app.view.frame();
    }
    Ok(())
});

native!(Java_prismata_probe_Surface_touch(_env, id: jlong, action: jint, x: jfloat, y: jfloat) {
    let phase = match action {
        0 | 5 => Phase::Down(Button::Primary),
        1 | 6 => Phase::Up(Button::Primary),
        2 => Phase::Move,
        _ => Phase::Cancel,
    };
    let event = PointerEvent {
        id: id.cast_unsigned(),
        kind: PointerKind::Touch,
        phase,
        x: x.into(),
        y: y.into(),
        pressure: None,
        with: Modifiers::NONE,
    };
    if let Some(app) = app() {
        let _ = app.shown.input(&InputEvent::Pointer(event));
    }
    Ok(())
});

native!(Java_prismata_probe_Surface_focusOn(_env, at: jint) -> jboolean {
    let at = usize::try_from(at).unwrap_or(usize::MAX);
    Ok(app().is_some_and(|app| app.shown.focus(at)))
});

native!(Java_prismata_probe_Surface_blur(_env) {
    if let Some(app) = app() {
        app.shown.screen.0.borrow_mut().blur();
    }
    Ok(())
});

// How everything is, as the application has it.
native!(Java_prismata_probe_Surface_line(env) -> JString<'l> {
    env.new_string(app().map_or_default(|app| app.shown.line()))
});

// The words and where they stand, a line to each: left, top, height, words.
// They stand in for the renderer (F-06).
native!(Java_prismata_probe_Surface_ink(env) -> JString<'l> {
    let mut out = String::new();
    if let Some(app) = app() {
        let root = app.shown.screen.0.borrow();
        let tree = root.tree();
        let floating = tree.layers().iter().filter_map(prismata_ui::layer::Layer::element);
        let mut waiting: Vec<_> = root.element().into_iter().chain(floating).collect();
        while let Some(id) = waiting.pop() {
            let Some(element) = tree.get(id) else { continue };
            waiting.extend(element.children());
            let words = match element.kind() {
                prismata_ui::tree::Kind::Text(words, _) => words.clone(),
                prismata_ui::tree::Kind::Field(..) => {
                    let typed = root.editor(id).map(|(e, _)| e.block().shown().to_owned());
                    typed.unwrap_or_default()
                }
                _ => continue,
            };
            let at = tree.in_window(id);
            let words = words.replace('\n', " / ");
            let _ = writeln!(out, "{}\t{}\t{}\t{words}", at.x, at.y, at.height);
        }
    }
    env.new_string(out)
});
