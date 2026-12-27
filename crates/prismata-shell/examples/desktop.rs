//! A window with a field in it, that says what is typed. `tools/linux-desktop.sh`
//! types into it as a person, an input method and a clipboard do.
//!
//! It draws nothing: there is no renderer yet (F-06).
#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() {}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn main() {
    use std::num::NonZeroU32;
    use std::time::Duration;

    use prismata_shell::{App, Context, Picture, Window};
    use prismata_ui::act::on_press;
    use prismata_ui::basic::{column, text};
    use prismata_ui::field::field;
    use prismata_ui::{AnyView, Is, Takes, View, says};

    #[derive(Default)]
    struct State {
        name: String,
        notes: String,
        pressed: u32,
    }

    let seconds = std::env::args().skip_while(|a| a != "--seconds").nth(1);
    let seconds: Option<u64> = seconds.and_then(|s| s.parse().ok());
    let app = App::new().unwrap();
    let opener = app.opener();
    let window = Window::new(
        "Prismata Rust",
        move |cx: Context<State>| {
            if let Some(seconds) = seconds {
                let proxy = cx.proxy;
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(seconds));
                    proxy.update(|s: &mut State| s.pressed = u32::MAX);
                });
            }
            State::default()
        },
        move |s: &mut State| -> AnyView<State> {
            if s.pressed == u32::MAX {
                opener.end();
            }
            println!(
                "name={:?} notes={:?} pressed={}",
                s.name, s.notes, s.pressed
            );
            let name = field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name)).asks(1);
            let notes = field(&s.notes, |s: &mut State, w| w.clone_into(&mut s.notes));
            let press = on_press(text("Press"), |s: &mut State| {
                s.pressed = s.pressed.saturating_add(1);
            });
            column((
                says(name, Is::Field(Takes::Words)).named("Name"),
                says(notes, Is::Field(Takes::Words)).named("Notes"),
                press,
            ))
            .any()
        },
    )
    .size(400.0, 300.0)
    .painter(|surface| {
        // A window of Wayland's is not there before something was drawn on it.
        let context = softbuffer::Context::new(surface.clone()).unwrap();
        let mut on = softbuffer::Surface::new(&context, surface).unwrap();
        move |picture: &Picture<'_>| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a window's pixels are few enough"
            )]
            let pixels = |points: f64| NonZeroU32::new((points * picture.scale).round() as u32);
            if let (Some(wide), Some(tall)) = (pixels(picture.width), pixels(picture.height)) {
                on.resize(wide, tall).unwrap();
                on.buffer_mut().unwrap().present().unwrap();
            }
        }
    });
    app.window(window).run().unwrap();
    println!("ended");
}
