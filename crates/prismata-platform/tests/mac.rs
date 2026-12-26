//! macOS's settings, against what the Mac's own `defaults` says. Nothing on
//! the Mac is changed: the only notice sent stays inside this process.
//!
//! It has its own `main` because `AppKit` answers on the main thread
//! only, so clippy does not see it as a test.
#![allow(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::print_stdout,
    clippy::indexing_slicing,
    reason = "a test: it may panic, count and say that it passed"
)]

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::reads_what_the_mac_says();
    mac::hears_a_notice_until_it_is_dropped();
    mac::is_refused_off_the_main_thread();
    mac::feels_a_pair_as_two_and_the_newest_cue_only();
    panels_tests::file_panels_are_set_up_as_asked();
    panels_tests::what_a_file_panel_says_is_read();
    panels_tests::sharing_answers_once_however_it_ends();
    panels_tests::an_answer_from_another_thread_comes_home();
    panels_tests::words_a_picture_and_a_pdf_print();
    panels_tests::what_cannot_open_says_why();
    panels_tests::a_panel_opens_from_where_it_was_pressed();
    menus_tests::the_menu_bar_tells_what_was_chosen();
    println!("mac: 12 passed");
}

// The panels' own code, built again here so that what is private to it can be
// tried on the main thread. Nothing here is ever shown.
#[cfg(target_os = "macos")]
use prismata_platform::{document, service};
#[cfg(target_os = "macos")]
#[path = "../src/apple/asking.rs"]
#[allow(dead_code, unreachable_pub, reason = "only parts of it are tried")]
mod asking;
#[cfg(target_os = "macos")]
#[path = "../src/apple/panels.rs"]
#[allow(dead_code, reason = "the parts that show a panel are not called")]
mod panels;

#[cfg(target_os = "macos")]
mod panels_tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{
        NSModalResponseCancel, NSModalResponseOK, NSPrintInfo, NSPrintJobSavingURL, NSPrintSaveJob,
        NSSharingServiceDelegate, NSSharingServicePicker, NSSharingServicePickerDelegate,
    };
    use objc2_foundation::{
        NSArray, NSCocoaErrorDomain, NSError, NSInteger, NSPoint, NSRect, NSSize, NSString, NSURL,
        NSUserCancelledError,
    };
    use objc2_local_authentication::LAError;
    use prismata_platform::apple::MacPlatform;
    use prismata_platform::service::{Item, Outcome, Panel, Place, Platform, Refusal};

    use super::asking::{Ticket, types, unconfirmed};
    use super::panels::{Sharing, chosen, new_open_panel, place_in, printing, save_panel, set_up};

    type Replies = Rc<RefCell<Vec<Result<Outcome, Refusal>>>>;

    fn main_thread() -> MainThreadMarker {
        MainThreadMarker::new().expect("the main thread")
    }

    fn ticket() -> (Ticket, Replies) {
        let replies = Replies::default();
        let to = Rc::clone(&replies);
        let ticket = Ticket::new(Box::new(move |reply| to.borrow_mut().push(reply)));
        (ticket, replies)
    }

    pub(super) fn file_panels_are_set_up_as_asked() {
        let main = main_thread();
        let kinds = ["image/png", "video/*", "no/such-family/*", "nonsense/*"].map(String::from);
        let names: Vec<_> = types(&kinds)
            .iter()
            .map(|t| t.identifier().to_string())
            .collect();
        assert_eq!(names, ["public.png", "public.movie"]);

        // One panel, set up three ways: each new one waits for the system.
        // A busy Mac may give none, which is a refusal and no fault here.
        let Some(files) = new_open_panel(main) else {
            println!("mac: no file panel to look at; the system did not answer");
            return;
        };
        set_up(&files, Some(&kinds), true);
        assert!(files.canChooseFiles() && !files.canChooseDirectories());
        assert!(files.allowsMultipleSelection());
        assert_eq!(files.allowedContentTypes().len(), 2);
        set_up(&files, Some(&[]), false);
        assert!(files.allowedContentTypes().is_empty() && !files.allowsMultipleSelection());
        set_up(&files, None, false);
        assert!(!files.canChooseFiles() && files.canChooseDirectories());
        if let Some(save) = save_panel("List.txt", main) {
            assert_eq!(save.nameFieldStringValue().to_string(), "List.txt");
        }
    }

    pub(super) fn what_a_file_panel_says_is_read() {
        let files = vec![PathBuf::from("/list.txt").into()];
        assert_eq!(
            chosen(NSModalResponseOK, files.clone()),
            Ok(Outcome::Files(files))
        );
        assert_eq!(
            chosen(NSModalResponseCancel, Vec::new()),
            Err(Refusal::Cancelled)
        );
        assert_eq!(chosen(NSModalResponseOK, Vec::new()), Err(Refusal::Failed));
        assert_eq!(unconfirmed(LAError::UserCancel), Refusal::Cancelled);
        assert_eq!(
            unconfirmed(LAError::BiometryNotEnrolled),
            Refusal::NothingSetUp
        );
        assert_eq!(unconfirmed(LAError::AuthenticationFailed), Refusal::Denied);
    }

    #[allow(unsafe_code, reason = "making AppKit's objects")]
    pub(super) fn sharing_answers_once_however_it_ends() {
        let main = main_thread();
        let words = NSArray::from_retained_slice(&[Retained::<objc2::runtime::AnyObject>::from(
            NSString::from_str("Bread"),
        )]);
        // SAFETY: a list of one string, which the picker takes.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &words)
        };
        let (closed, told) = ticket();
        let delegate = Sharing::new(closed, main);
        delegate.sharingServicePicker_didChooseSharingService(&picker, None);
        delegate.sharingServicePicker_didChooseSharingService(&picker, None);
        assert_eq!(*told.borrow(), [Err(Refusal::Cancelled)]);

        let service = objc2_app_kit::NSSharingService::sharingServiceNamed(&NSString::from_str(
            "com.apple.share.Mail.compose",
        ));
        let service = service.expect("a Mac can write a mail");
        for (code, want) in [
            (None, Ok(Outcome::Done)),
            (Some(NSUserCancelledError), Err(Refusal::Cancelled)),
            (Some(1), Err(Refusal::Failed)),
        ] {
            let (ends, told) = ticket();
            let delegate = Sharing::new(ends, main);
            delegate.sharingServicePicker_didChooseSharingService(&picker, Some(&service));
            assert!(
                service.delegate(main).is_some(),
                "it hears how the sharing ends"
            );
            assert!(told.borrow().is_empty(), "choosing is not sharing");
            // SAFETY: the same list of strings.
            unsafe {
                match code {
                    None => delegate.sharingService_didShareItems(&service, &words),
                    Some(code) => delegate.sharingService_didFailToShareItems_error(
                        &service,
                        &words,
                        &error(code),
                    ),
                }
            }
            assert_eq!(*told.borrow(), [want]);
        }
    }

    #[allow(unsafe_code, reason = "making an error")]
    fn error(code: NSInteger) -> Retained<NSError> {
        // SAFETY: Foundation's own domain, and no further detail.
        unsafe { NSError::errorWithDomain_code_userInfo(NSCocoaErrorDomain, code, None) }
    }

    pub(super) fn an_answer_from_another_thread_comes_home() {
        let (ticket, told) = ticket();
        std::thread::spawn(move || ticket.answer_on_main(Ok(Outcome::Done)))
            .join()
            .expect("the thread ran");
        assert!(told.borrow().is_empty(), "not on that thread");
        super::mac::run(0.05);
        assert_eq!(*told.borrow(), [Ok(Outcome::Done)]);
    }

    /// Prints to a file, with no panel and no printer.
    #[allow(unsafe_code, reason = "naming the file to print to")]
    fn print_to(item: &Item, file: &Path) -> bool {
        let info = NSPrintInfo::new();
        let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        // SAFETY: the key takes a file's address.
        unsafe {
            info.setJobDisposition(NSPrintSaveJob);
            info.dictionary().insert(NSPrintJobSavingURL, &*url);
        }
        let Some(job) = printing(item, &info, main_thread()) else {
            return false;
        };
        job.setShowsPrintPanel(false);
        job.setShowsProgressPanel(false);
        job.runOperation()
    }

    pub(super) fn words_a_picture_and_a_pdf_print() {
        let dir = std::env::temp_dir().join(format!("prismata-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let pages = |file: &Path| {
            let bytes = std::fs::read(file).expect("it was printed");
            assert!(bytes.starts_with(b"%PDF"), "{}", file.display());
            bytes.len()
        };
        let (words, again, picture) = (dir.join("1.pdf"), dir.join("2.pdf"), dir.join("3.pdf"));
        assert!(print_to(&Item::Text("Bread\n".repeat(200)), &words));
        assert!(pages(&words) > 0);
        assert!(print_to(&Item::File(words.clone().into()), &again));
        assert!(pages(&again) > 0);
        let icon = PathBuf::from(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/GenericDocumentIcon.icns",
        );
        assert!(print_to(&Item::File(icon.into()), &picture));
        assert!(pages(&picture) > 0);
        // What no Mac draws is refused, not printed blank.
        assert!(!print_to(
            &Item::File(PathBuf::from("/bin/ls").into()),
            &dir.join("4.pdf")
        ));
        std::fs::remove_dir_all(&dir).expect("the folder goes");
    }

    pub(super) fn what_cannot_open_says_why() {
        let mac = MacPlatform::new().expect("the main thread");
        assert!(!mac.capabilities().notify, "a test is in no bundle");
        for (panel, want) in [
            (Panel::LeaveToNotify, Refusal::Undeclared),
            (Panel::ChoosePhotos { most: None }, Refusal::Unsupported),
            (
                Panel::Share {
                    items: vec![Item::Text("Bread".into())],
                    from: None,
                },
                Refusal::Failed,
            ),
        ] {
            let told = Replies::default();
            let to = Rc::clone(&told);
            mac.open(panel, Box::new(move |r| to.borrow_mut().push(r)));
            assert_eq!(*told.borrow(), [Err(want)]);
        }
    }

    pub(super) fn a_panel_opens_from_where_it_was_pressed() {
        let window = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(400.0, 300.0));
        let place = Place {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 44.0,
        };
        assert_eq!(
            place_in(window, true, Some(place)).origin,
            NSPoint::new(10.0, 20.0)
        );
        assert_eq!(
            place_in(window, false, Some(place)).origin,
            NSPoint::new(10.0, 236.0)
        );
        assert_eq!(
            place_in(window, true, None).origin,
            NSPoint::new(200.0, 150.0)
        );
    }
}

#[cfg(target_os = "macos")]
mod menus_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSControlStateValueOn, NSEventModifierFlags};
    use prismata_platform::apple::MacMenus;
    use prismata_platform::menus::{
        Action, Key, Menu, MenuItem, MenuRole, Shortcut, SystemAction, SystemMenus,
    };

    fn action(id: u64, label: &str, shortcut: Option<Shortcut>) -> Action {
        Action {
            id,
            label: label.into(),
            shortcut,
            enabled: true,
            checked: false,
        }
    }

    /// This process is no application in the Dock, so its bar is never seen.
    pub(super) fn the_menu_bar_tells_what_was_chosen() {
        let told = Rc::new(RefCell::new(Vec::new()));
        let ear = Rc::clone(&told);
        let undo = Shortcut::primary(Key::Character('Z')).shift();
        let list = [
            Menu {
                label: "Shop".into(),
                role: None,
                items: vec![
                    MenuItem::System(SystemAction::HideOthers, "Hide others".into()),
                    MenuItem::Separator,
                    MenuItem::Action(action(70, "Redo", Some(undo))),
                    MenuItem::Action(Action {
                        enabled: false,
                        checked: true,
                        ..action(71, "Sort", None)
                    }),
                ],
            },
            Menu {
                label: "Window".into(),
                role: Some(MenuRole::Windows),
                items: vec![MenuItem::Menu(Menu {
                    label: "Move".into(),
                    role: None,
                    items: vec![MenuItem::Action(action(72, "Left", None))],
                })],
            },
        ];
        let menus = MacMenus::new().expect("the main thread");
        menus
            .set(&list, Rc::new(move |id| ear.borrow_mut().push(id)))
            .expect("a Mac has a menu bar");

        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let bar = app.mainMenu().expect("the bar");
        assert_eq!(bar.numberOfItems(), 2);
        let shop = bar.itemAtIndex(0).and_then(|i| i.submenu()).expect("Shop");
        let redo = shop.itemAtIndex(2).expect("Redo");
        assert_eq!(redo.keyEquivalent().to_string(), "z");
        assert_eq!(
            redo.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        let sort = shop.itemAtIndex(3).expect("Sort");
        assert!(!sort.isEnabled() && sort.state() == NSControlStateValueOn);
        shop.performActionForItemAtIndex(2);
        let window = bar
            .itemAtIndex(1)
            .and_then(|i| i.submenu())
            .expect("Window");
        assert!(app.windowsMenu().is_some_and(|w| w == window));
        let inner = window
            .itemAtIndex(0)
            .and_then(|i| i.submenu())
            .expect("Move");
        inner.performActionForItemAtIndex(0);
        assert_eq!(*told.borrow(), [70, 72]);
        app.setMainMenu(None);
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::{Cell, RefCell};
    use std::process::Command;
    use std::rc::Rc;
    use std::time::Instant;

    use objc2_foundation::{
        NSDate, NSNotificationCenter, NSProcessInfoPowerStateDidChangeNotification, NSRunLoop,
    };
    use prismata_core::haptics::Cue;
    use prismata_platform::apple::{MacHaptics, MacSettings};
    use prismata_platform::service::Haptics;
    use prismata_platform::settings::{Scheme, Settings};
    use prismata_platform::{Refusal, Watcher};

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

    /// Nothing reaches the trackpad: the patterns come here.
    pub(super) fn feels_a_pair_as_two_and_the_newest_cue_only() {
        let felt = Rc::new(RefCell::new(Vec::new()));
        let hand = Rc::clone(&felt);
        let started = Instant::now();
        let haptics = MacHaptics::performing(move |p| {
            hand.borrow_mut()
                .push((started.elapsed().as_secs_f64() * 1000.0, p));
        })
        .expect("the main thread");
        assert_eq!(haptics.play(Cue::Tap), Err(Refusal::Unsupported));

        let pair = Cue::Attention.mac();
        haptics.play(Cue::Attention).expect("a Mac has it");
        assert_eq!(felt.borrow().len(), 1, "the second waits");
        // The system may hold back a timer of a process that is not in front,
        // and more so on a busy Mac, so how late it comes proves nothing.
        let patience = Instant::now();
        while felt.borrow().len() < 2 && patience.elapsed().as_secs() < 5 {
            run(0.05);
        }
        let times: Vec<_> = felt.take();
        assert_eq!(times.len(), 2);
        let apart = times[1].0 - times[0].0;
        assert!(apart >= pair[1].0, "{apart} ms");
        assert_eq!([times[0].1, times[1].1], [pair[0].1, pair[1].1]);

        haptics.play(Cue::Attention).expect("a Mac has it");
        haptics.play(Cue::Drop).expect("a Mac has it");
        run(0.4);
        let felt: Vec<_> = felt.take().into_iter().map(|(_, p)| p).collect();
        assert_eq!(felt, [pair[0].1, Cue::Drop.mac()[0].1]);
    }

    pub(super) fn run(seconds: f64) {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(seconds));
    }

    /// The power notice, to this process alone.
    fn send() {
        // SAFETY: a constant string Foundation exports, sent with no object.
        #[allow(unsafe_code, reason = "sending Foundation's own notice")]
        unsafe {
            NSNotificationCenter::defaultCenter()
                .postNotificationName_object(NSProcessInfoPowerStateDidChangeNotification, None);
        }
        run(0.05);
    }
}
