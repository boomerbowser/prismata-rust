//! The application that every probe is: two fields and a button, written once. It
//! says what is typed, and of what size each frame is that it is asked to draw.
//! It draws nothing: there is no renderer yet (F-06).

use std::cell::Cell;
use std::rc::Rc;

use prismata_core::preferences::{Mode, Preferences};
use prismata_shell::{Context, Window};
use prismata_ui::act::on_press;
use prismata_ui::basic::{column, text};
use prismata_ui::field::field;
use prismata_ui::{AnyView, Is, Takes, View, says};

#[derive(Default)]
pub(crate) struct State {
    pub name: String,
    pub notes: String,
    pub pressed: u32,
}

/// What the probe's product sets: it is light or dark as the system is.
#[allow(dead_code, reason = "a desktop's probe looks the same always")]
pub(crate) fn product() -> Preferences {
    let mut product = Preferences::defaults();
    product.mode = Mode::System;
    product
}

/// Says it where the script on the other side reads it.
pub(crate) fn say(what: &str) {
    #[cfg(not(target_os = "android"))]
    println!("{what}");
    #[cfg(target_os = "android")]
    crate::log(what);
}

/// A window of it. `begins` has the way back to its state.
pub(crate) fn window(name: &'static str, begins: impl FnOnce(Context<State>) + 'static) -> Window {
    Window::new(
        name,
        move |cx: Context<State>| {
            begins(cx);
            State::default()
        },
        move |s: &mut State| -> AnyView<State> {
            let State {
                name: of,
                notes: more,
                pressed,
            } = s;
            say(&format!(
                "{name}: name={of:?} notes={more:?} pressed={pressed}"
            ));
            let of = field(&*of, |s: &mut State, w| w.clone_into(&mut s.name)).asks(1);
            let more = field(&*more, |s: &mut State, w| w.clone_into(&mut s.notes));
            let press = on_press(text("Press"), |s: &mut State| {
                s.pressed = s.pressed.saturating_add(1);
            });
            column((
                says(of, Is::Field(Takes::Words)).named("Name"),
                says(more, Is::Field(Takes::Words)).named("Notes"),
                press,
            ))
            .any()
        },
    )
}

/// One that says each frame it is asked for, by number.
#[allow(dead_code, reason = "a desktop's probe draws, and says nothing of it")]
pub(crate) fn counted(window: Window, name: &'static str) -> Window {
    let count = Rc::new(Cell::new(0_u32));
    window.painter(move |surface| {
        use raw_window_handle::HasWindowHandle;
        let has = surface.window_handle().is_ok();
        say(&format!("{name}: surface {has}"));
        Says {
            name,
            count: Rc::clone(&count),
        }
    })
}

/// A painter that says what it is asked for, and draws nothing.
struct Says {
    name: &'static str,
    count: Rc<Cell<u32>>,
}

impl prismata_shell::Painter for Says {
    fn paint(&mut self, p: &prismata_shell::Picture<'_>) {
        let (name, count) = (self.name, &self.count);
        count.set(count.get().saturating_add(1));
        let dark = p.theme.used().mode == Mode::Dark;
        say(&format!(
            "{name}: frame {} {:.0}x{:.0}@{} dark={dark} reads={}",
            count.get(),
            p.width,
            p.height,
            p.scale,
            p.theme.reader_name().unwrap_or("nothing")
        ));
    }

    fn spare_memory(&mut self) {
        say(&format!("{}: spares memory", self.name));
    }
}
