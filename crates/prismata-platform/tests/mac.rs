//! macOS's settings, against what the Mac's own `defaults` says. Nothing on
//! the Mac is changed: the only notice sent stays inside this process.
//!
//! It has its own `main` because `AppKit` answers on the main thread
//! only, so clippy does not see it as a test.
#![allow(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::print_stdout,
    reason = "a test: it may panic, count and say that it passed"
)]

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::reads_what_the_mac_says();
    mac::hears_a_notice_until_it_is_dropped();
    mac::is_refused_off_the_main_thread();
    println!("mac: 3 passed");
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::Cell;
    use std::process::Command;
    use std::rc::Rc;

    use objc2_foundation::{
        NSDate, NSNotificationCenter, NSProcessInfoPowerStateDidChangeNotification, NSRunLoop,
    };
    use prismata_platform::Watcher;
    use prismata_platform::apple::MacSettings;
    use prismata_platform::settings::{Scheme, Settings};

    /// What `defaults read` prints, or nothing where the key was never set.
    fn defaults(domain: &str, key: &str) -> Option<String> {
        let out = Command::new("defaults")
            .args(["read", domain, key])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    pub(super) fn reads_what_the_mac_says() {
        let now = MacSettings::new().expect("the main thread").read();
        let dark = defaults("-g", "AppleInterfaceStyle").as_deref() == Some("Dark");
        assert_eq!(
            now.scheme,
            Some(if dark { Scheme::Dark } else { Scheme::Light })
        );
        for (key, value) in [
            ("reduceMotion", now.reduced_motion),
            ("reduceTransparency", now.reduced_transparency),
            ("increaseContrast", now.more_contrast),
            ("voiceOverOnOffKey", now.screen_reader),
        ] {
            let said = defaults("com.apple.universalaccess", key).as_deref() == Some("1");
            assert_eq!(value, Some(said), "{key}");
        }
        // What the Mac has no setting for is not "off".
        assert_eq!((now.text_scale, now.forced_colours), (None, None));
        assert!(now.heat.is_some() && now.power_saving.is_some());
        let accent = now.accent.expect("an accent colour");
        for part in [accent.red, accent.green, accent.blue] {
            assert!((0.0..=1.0).contains(&part), "{accent:?}");
        }
    }

    pub(super) fn hears_a_notice_until_it_is_dropped() {
        let settings = MacSettings::new().expect("the main thread");
        let heard = Rc::new(Cell::new(0));
        let count = Rc::clone(&heard);
        let notices = settings.on_notice(Box::new(move || count.set(count.get() + 1)));
        let mut watcher = Watcher::new(&settings);
        send();
        assert_eq!(heard.get(), 1);
        // Told, and nothing changed: that is no change.
        assert_eq!(watcher.look(&settings), None);
        drop(notices);
        send();
        assert_eq!(heard.get(), 1, "a dropped listener was called");
    }

    pub(super) fn is_refused_off_the_main_thread() {
        let there = std::thread::spawn(|| MacSettings::new().is_none()).join();
        assert!(there.expect("the thread ran"));
    }

    /// The power notice, to this process alone.
    fn send() {
        // SAFETY: a constant string Foundation exports, sent with no object.
        #[allow(unsafe_code, reason = "sending Foundation's own notice")]
        unsafe {
            NSNotificationCenter::defaultCenter()
                .postNotificationName_object(NSProcessInfoPowerStateDidChangeNotification, None);
        }
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
    }
}
