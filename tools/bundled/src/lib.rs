//! One screen, written once for every system. It says when it is first drawn, which
//! is what `tools/bundled.sh` waits for, and whether the library could draw it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::Duration;

use prismata_core::preferences::{Mode, Preferences};
use prismata_shell::{App, Context, Error, Painter, Picture, Renderer, Window};
use prismata_ui::act::on_press;
use prismata_ui::basic::{column, text};
use prismata_ui::field::field;
use prismata_ui::{AnyView, Is, Takes, View, says};

#[derive(Default)]
struct Order {
    name: String,
    cups: u32,
    over: bool,
}

/// How often it was asked to be drawn.
static FRAMES: AtomicU32 = AtomicU32::new(0);

fn screen(order: &mut Order) -> AnyView<Order> {
    let name = field(&order.name, |o: &mut Order, words| {
        words.clone_into(&mut o.name)
    });
    let more = on_press(text(format!("{} cups", order.cups)), |o: &mut Order| {
        o.cups = o.cups.saturating_add(1);
    });
    column((
        text("Tea"),
        says(name, Is::Field(Takes::Words)).named("Name"),
        more,
    ))
    .any()
}

/// Begins it, from `main` or from Android's activity.
pub fn begin() -> Result<(), Error> {
    let mut product = Preferences::defaults();
    product.mode = Mode::System;
    let app = begun()?;
    let opener = app.opener();
    // On a desktop a script has it rest for ten seconds, and then end by itself.
    let rests = std::env::var_os("BUNDLED_RESTS").is_some();
    let begins = move |cx: Context<Order>| {
        if rests {
            std::thread::spawn(move || {
                rest();
                cx.proxy.update(|order| order.over = true);
            });
        }
        Order::default()
    };
    let describe = move |order: &mut Order| {
        if order.over {
            opener.end();
        }
        screen(order)
    };
    let window = Window::new("Tea", begins, describe)
        .size(480.0, 320.0)
        .painter(move |surface| {
            let mut first = true;
            let mut renderer = Renderer::new(surface);
            move |picture: &Picture<'_>| {
                renderer.paint(picture);
                FRAMES.fetch_add(1, Ordering::Relaxed);
                if std::mem::take(&mut first) {
                    let mut things = 0_u32;
                    picture.each(|_, _| things += 1);
                    say(&format!(
                        "bundled: first frame {:.0}x{:.0}@{} things={things} core={} draws={} trouble={:?}",
                        picture.width,
                        picture.height,
                        picture.scale,
                        prismata_core::generated::CORE_VERSION,
                        renderer.draws(),
                        renderer.trouble(),
                    ));
                }
            }
        });
    let window = if behind() { window.unseen() } else { window };
    app.product(product).window(window).run()
}

/// Counts what is drawn in ten seconds, once the window has settled.
fn rest() {
    let mut before = 0;
    loop {
        sleep(Duration::from_secs(2));
        let now = FRAMES.load(Ordering::Relaxed);
        if now > 0 && now == before {
            break;
        }
        before = now;
    }
    say("bundled: rests");
    sleep(Duration::from_secs(10));
    let drawn = FRAMES.load(Ordering::Relaxed).saturating_sub(before);
    say(&format!("bundled: rested frames={drawn}"));
    // The script reads how long it has worked before it ends.
    sleep(Duration::from_secs(2));
}

/// On a person's own computer a script opens nothing that they would see.
fn behind() -> bool {
    std::env::var_os("BUNDLED_BEHIND").is_some()
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn begun() -> Result<App, Error> {
    if behind() { App::behind() } else { App::new() }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn begun() -> Result<App, Error> {
    App::new()
}

prismata_shell::android!(begin);

#[cfg(not(target_os = "android"))]
fn say(what: &str) {
    println!("{what}");
}

#[cfg(target_os = "android")]
fn say(what: &str) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            level: i32,
            tag: *const std::ffi::c_char,
            what: *const std::ffi::c_char,
        ) -> i32;
    }
    if let Ok(what) = std::ffi::CString::new(what) {
        // SAFETY: two strings that end, which it copies.
        unsafe { __android_log_write(4, c"bundled".as_ptr(), what.as_ptr()) };
    }
}
