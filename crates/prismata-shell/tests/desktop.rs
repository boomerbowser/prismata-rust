//! The real event loop, with windows that are made and never shown. Linux needs
//! a desktop for that, and does without where there is none.
//!
//! It has its own `main` because a system gives its windows to the main thread.
#![allow(
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    reason = "a test: it may panic, and says what it saw"
)]

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() {}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn main() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{Sender, channel};
    use std::time::{Duration, Instant};

    use prismata_shell::renderer::By;
    use prismata_shell::{App, Context, Error, Painter, Picture, Proxy, Renderer, Window};
    use prismata_ui::basic::{column, text};
    use prismata_ui::tree::Kind;
    use prismata_ui::{AnyView, View};
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

    struct State {
        steps: u32,
        proxy: Proxy<Self>,
    }

    let app = match App::behind() {
        Ok(app) => app,
        Err(Error::Loop(why)) if cfg!(target_os = "linux") => {
            println!("desktop: there is none here. {why}");
            return;
        }
        Err(why) => panic!("{why}"),
    };
    let opener = app.opener();
    let drawn: Rc<RefCell<Vec<String>>> = Rc::default();
    let (tell, told): (Sender<u32>, _) = channel();
    let window = |name: &'static str, drawn: &Rc<RefCell<Vec<String>>>, tell: Sender<u32>| {
        let drawn = Rc::clone(drawn);
        Window::new(
            name,
            move |cx: Context<State>| {
                // Work beside the window, that comes home to its state.
                let proxy = cx.proxy.clone();
                cx.spawner
                    .spawn(async move { proxy.update(|s: &mut State| s.steps += 1) });
                State {
                    steps: 0,
                    proxy: cx.proxy,
                }
            },
            move |s: &mut State| -> AnyView<State> {
                if s.steps == 1 {
                    // And from another thread.
                    let proxy = s.proxy.clone();
                    std::thread::spawn(move || proxy.update(|s| s.steps = 2));
                }
                let _ = tell.send(s.steps);
                column((text(format!("{name} {}", s.steps)),)).any()
            },
        )
        .size(320.0, 240.0)
        .unseen()
        .painter(move |surface| {
            let drawn = Rc::clone(&drawn);
            assert!(surface.window_handle().is_ok() && surface.display_handle().is_ok());
            // The library's own, on the window itself.
            let again = surface.clone();
            // The second has it that there is no graphics processor.
            let mut renderer = if name == "two" {
                Renderer::without_graphics(surface)
            } else {
                Renderer::new(surface)
            };
            assert!(name == "one" || renderer.by() == Some(By::Processor));
            println!("  {renderer:?}");
            let mut lost = false;
            move |picture: &Picture<'_>| {
                // No graphics processor has a picture so wide, so the window cannot be made
                // ready for its first. The processor draws it then.
                if renderer.by() == Some(By::Graphics) && !lost {
                    let wide = Picture {
                        width: 100_000.0,
                        height: 2.0,
                        ..*picture
                    };
                    renderer.paint(&wide);
                    assert_eq!(renderer.by(), Some(By::Processor));
                    assert!(renderer.trouble().is_none(), "{:?}", renderer.trouble());
                    renderer = Renderer::new(again.clone());
                }
                // The first window loses the graphics processor of all of them once, between
                // two pictures. The second is drawn all the same.
                renderer.paint(picture);
                if renderer.by() == Some(By::Graphics) && !lost {
                    lost = true;
                    let before = renderer.found_again();
                    renderer.lose();
                    renderer.paint(picture);
                    assert!(renderer.draws(), "{:?}", renderer.trouble());
                    assert_eq!(renderer.found_again(), before + 1);
                    println!("  the graphics processor was lost and found");
                }
                renderer.spare_memory();
                let trouble = renderer.trouble();
                assert!(trouble.is_none() && renderer.draws(), "{trouble:?}");
                assert!(picture.scale >= 1.0 && picture.width > 0.0, "{picture:?}");
                picture.each(|_, element| {
                    if let Kind::Text(words, _) = element.kind() {
                        drawn.borrow_mut().push(words.clone());
                    }
                });
            }
        })
    };
    let first = window("one", &drawn, tell.clone());
    let second = window("two", &drawn, tell);

    // Opens the second once the first has been through all of it, then ends.
    let watch = Rc::clone(&drawn);
    let later = opener.clone();
    let second = RefCell::new(Some(second));
    let director = Window::new(
        "director",
        move |cx: Context<()>| {
            let proxy = cx.proxy;
            std::thread::spawn(move || {
                let began = Instant::now();
                while began.elapsed() < Duration::from_secs(20) {
                    std::thread::sleep(Duration::from_millis(20));
                    proxy.update(|()| {});
                }
                // Nothing came of it, and the test is not to hang.
                println!("desktop: FAILED, the windows did not come to their end");
                std::process::exit(3);
            });
        },
        move |(): &mut ()| -> AnyView<()> {
            let has = |what: &str| watch.borrow().iter().any(|w| w == what);
            if has("one 2")
                && let Some(second) = second.borrow_mut().take()
            {
                later.open(second);
            }
            if has("two 2") {
                later.end();
            }
            column((text("director"),)).any()
        },
    )
    .unseen();

    app.window(first).window(director).run().unwrap();
    let drawn = drawn.borrow();
    println!("  drawn {drawn:?}");
    assert!(drawn.iter().any(|w| w == "one 2") && drawn.iter().any(|w| w == "two 2"));
    // It is drawn when it changed, and not for every wake.
    assert!(drawn.len() <= 12, "{}", drawn.len());
    assert!(told.try_iter().count() <= 12);
    println!("desktop: passed");
}
