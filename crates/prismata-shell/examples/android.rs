//! The probe on Android and Android TV. `tools/shell.sh` runs it.
#![allow(
    clippy::unwrap_used,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(target_os = "android")]
mod common;

#[cfg(target_os = "android")]
use std::{
    sync::Mutex,
    sync::atomic::{AtomicBool, Ordering},
    task::{Poll, Waker},
};

#[cfg(target_os = "android")]
fn begin() -> Result<(), prismata_shell::Error> {
    use std::io::{BufRead, BufReader};
    use std::os::android::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener};

    use prismata_shell::App;

    let app = App::new()?;
    let opener = app.opener();
    let window = common::window("one", move |cx| {
        cx.spawner.spawn(ends(opener));
        // Work beside the window, for each line that the script sends.
        std::thread::spawn(move || {
            let here = SocketAddr::from_abstract_name("prismata-shell").unwrap();
            let Ok(listener) = UnixListener::bind_addr(&here) else {
                return;
            };
            for from in listener.incoming().map_while(Result::ok) {
                for line in BufReader::new(from).lines().map_while(Result::ok) {
                    if line == "end" {
                        END.store(true, Ordering::Release);
                        if let Some(waker) = WAKER.lock().unwrap().take() {
                            waker.wake();
                        }
                        // The next one of this process listens.
                        return;
                    }
                    cx.proxy.update(move |s| s.notes = line);
                }
            }
        });
    });
    app.product(common::product())
        .window(common::counted(window, "one"))
        .run()
}

#[cfg(target_os = "android")]
prismata_shell::android!(begin);

#[cfg(target_os = "android")]
static END: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "android")]
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Ends the application when the script says so.
#[cfg(target_os = "android")]
async fn ends(opener: prismata_shell::Opener) {
    std::future::poll_fn(|cx| {
        *WAKER.lock().unwrap() = Some(cx.waker().clone());
        if END.swap(false, Ordering::AcqRel) {
            return Poll::Ready(());
        }
        Poll::Pending
    })
    .await;
    opener.end();
}

/// Android's own log, where the script reads it.
#[cfg(target_os = "android")]
#[allow(unsafe_code, reason = "Android's log")]
pub(crate) fn log(what: &str) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            level: i32,
            tag: *const std::ffi::c_char,
            what: *const std::ffi::c_char,
        ) -> i32;
    }
    let what = std::ffi::CString::new(what).unwrap();
    // SAFETY: two strings that end, which it copies.
    unsafe { __android_log_write(4, c"prismata".as_ptr(), what.as_ptr()) };
}
