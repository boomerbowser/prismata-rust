//! A window with a field in it, that says what is typed. `tools/linux-desktop.sh`
//! types into it as a person, an input method and a clipboard do.
#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod common;

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() {}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn main() {
    use std::num::NonZeroU32;
    use std::time::Duration;

    use prismata_shell::{App, Picture};

    let seconds = std::env::args().skip_while(|a| a != "--seconds").nth(1);
    let seconds: Option<u64> = seconds.and_then(|s| s.parse().ok());
    let app = App::new().unwrap();
    let opener = app.opener();
    let spawns = move |cx: prismata_shell::Context<common::State>| {
        if let Some(seconds) = seconds {
            let (tell, told) = ended();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(seconds));
                tell();
            });
            cx.spawner.spawn(async move {
                told.await;
                opener.end();
            });
        }
    };
    let window = common::window("one", spawns)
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

/// Something that is told once, on another thread, and waited for here.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn ended() -> (impl FnOnce() + Send, impl Future<Output = ()>) {
    use std::sync::{Arc, Mutex};
    use std::task::{Poll, Waker};
    let told: Arc<Mutex<(bool, Option<Waker>)>> = Arc::default();
    let tells = Arc::clone(&told);
    let tell = move || {
        let mut told = tells.lock().unwrap();
        told.0 = true;
        if let Some(waker) = told.1.take() {
            waker.wake();
        }
    };
    let wait = std::future::poll_fn(move |cx| {
        let mut told = told.lock().unwrap();
        if told.0 {
            return Poll::Ready(());
        }
        told.1 = Some(cx.waker().clone());
        Poll::Pending
    });
    (tell, wait)
}
