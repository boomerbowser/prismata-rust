//! Windows' backend, on a machine made for the test. It changes the machine's
//! settings and opens its panels, so it does both only where `CI` is set.
#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "a test: it may panic, and says what it saw"
)]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    asked::settings_are_read();
    asked::nothing_opens_without_a_window();
    if std::env::var_os("CI").is_none() {
        println!("windows: 2 passed, the rest only on a machine of the test's own");
        return;
    }
    asked::each_change_is_told();
    asked::panels_open_and_answer();
    asked::words_a_picture_and_a_pdf_print();
    println!("windows: 5 passed");
}

#[cfg(windows)]
mod asked {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use prismata_platform::service::{Item, Outcome};
    use prismata_platform::settings::{Scheme, SystemSettings};
    use prismata_platform::windows::WindowsPlatform;
    use prismata_platform::{Panel, Platform, Refusal, Watcher};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, EnumThreadWindows, GetClassNameW, HWND_BROADCAST,
        IDCANCEL, IDOK, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, PostMessageW,
        SMTO_ABORTIFHUNG, SPI_SETCLIENTAREAANIMATION, SPI_SETSCREENREADER, SPIF_SENDCHANGE,
        SPIF_UPDATEINIFILE, SendMessageTimeoutW, SystemParametersInfoW, TranslateMessage,
        WINDOW_EX_STYLE, WM_COMMAND, WM_SETTINGCHANGE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    use windows::core::{BOOL, PCWSTR, w};

    type Replies = Rc<RefCell<Vec<Result<Outcome, Refusal>>>>;

    pub(super) fn settings_are_read() {
        let platform = WindowsPlatform::new(0).expect("a thread with messages");
        let now = platform.settings().read();
        println!("{:?}\n{now:?}", platform.capabilities());
        assert!(platform.capabilities().major.is_some());
        assert!(now.scheme.is_some() && now.reduced_motion.is_some());
        assert!(now.reduced_transparency.is_some() && now.forced_colours.is_some());
        // The colours of a contrast theme are there while one is on.
        assert_eq!(now.contrast.is_some(), now.forced_colours == Some(true));
        assert!(now.text_scale.is_some_and(|t| t >= 1.0));
        assert!(now.screen_reader.is_some() && now.power_saving.is_some());
        assert!(now.accent.is_some());
        assert!(now.heat.is_none() && now.more_contrast.is_none());
    }

    pub(super) fn nothing_opens_without_a_window() {
        let platform = WindowsPlatform::new(0).expect("a thread with messages");
        for panel in [
            Panel::Share {
                items: vec![Item::Text("Bread".into())],
                from: None,
            },
            Panel::ConfirmPerson {
                reason: "To see the list".into(),
            },
        ] {
            assert_eq!(*ask(&platform, panel).borrow(), [Err(Refusal::Unsupported)]);
        }
    }

    fn ask(platform: &WindowsPlatform, panel: Panel) -> Replies {
        let replies = Replies::default();
        let to = Rc::clone(&replies);
        platform.open(panel, Box::new(move |r| to.borrow_mut().push(r)));
        replies
    }

    pub(super) fn words_a_picture_and_a_pdf_print() {
        use prismata_platform::windows::printing::print_to;
        const PDF: &str = "Microsoft Print to PDF";
        let folder = std::env::var_os("PRISMATA_PRINTS").map_or_else(
            || std::env::temp_dir().join("prismata-prints"),
            PathBuf::from,
        );
        std::fs::create_dir_all(&folder).expect("a folder");
        let words: Vec<_> = (1..=200)
            .map(|n| format!("{n}. Bread and butter"))
            .collect();
        let picture = PathBuf::from("C:\\Windows\\Web\\Wallpaper\\Windows\\img0.jpg");
        let first = folder.join("words.pdf");
        for (item, name) in [
            (Item::Text(words.join("\n")), "words.pdf"),
            (Item::File(first.into()), "again.pdf"),
            (Item::File(picture.into()), "picture.pdf"),
        ] {
            let to = folder.join(name);
            print_to(&item, PDF, &to).expect("it prints");
            // The printer writes its file a while after the job is done.
            let written = until(|| {
                std::fs::read(&to)
                    .is_ok_and(|b| b.starts_with(b"%PDF") && b.trim_ascii_end().ends_with(b"%%EOF"))
            });
            assert!(written, "{name}");
            let size = std::fs::metadata(&to).expect("a file").len();
            let pages = pages(&to);
            println!("  printed {name}: {pages} pages, {size} bytes");
            // Two hundred lines, a sixth of an inch or a little more each,
            // on nine inches of a letter or a sheet of A4.
            assert!(if name == "picture.pdf" {
                pages == 1
            } else {
                (4..=6).contains(&pages)
            });
        }
        let program = PathBuf::from("C:\\Windows\\System32\\notepad.exe");
        assert!(print_to(&Item::File(program.into()), PDF, &folder.join("no.pdf")).is_err());
    }

    /// How many pages Windows finds in a PDF.
    fn pages(file: &std::path::Path) -> u32 {
        use windows::Data::Pdf::PdfDocument;
        use windows::Storage::StorageFile;
        // Windows takes no path with a forward slash in it.
        let file = std::path::absolute(file).expect("a path");
        StorageFile::GetFileFromPathAsync(&file.as_path().into())
            .and_then(|f| f.join())
            .and_then(|f| PdfDocument::LoadFromFileAsync(&f)?.join())
            .and_then(|d| d.PageCount())
            .expect("a PDF")
    }

    /// Runs this thread's messages until `done`, or ten seconds.
    fn until(mut done: impl FnMut() -> bool) -> bool {
        let began = Instant::now();
        while !done() {
            if began.elapsed() > Duration::from_secs(10) {
                return false;
            }
            let mut message = MSG::default();
            // SAFETY: this thread's own messages.
            #[allow(unsafe_code, reason = "running messages")]
            unsafe {
                while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    #[allow(unsafe_code, reason = "changing the test machine's settings")]
    fn number(path: PCWSTR, name: PCWSTR, value: u32, area: PCWSTR) {
        // SAFETY: a number of four bytes, and a text that outlives the call.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path,
                name,
                REG_DWORD.0,
                Some((&raw const value).cast()),
                4,
            )
            .ok()
            .expect("the registry takes it");
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(area.0 as isize),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
        }
    }

    #[allow(unsafe_code, reason = "changing the test machine's settings")]
    fn switch(
        what: windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_ACTION,
        on: bool,
        by_pointer: bool,
    ) {
        let value = usize::from(on);
        // SAFETY: one takes its value as the pointer itself, the other as a
        // number, which is how each is documented.
        unsafe {
            SystemParametersInfoW(
                what,
                if by_pointer { 0 } else { u32::from(on) },
                by_pointer.then_some(value as *mut core::ffi::c_void),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
            .expect("Windows takes it");
        }
    }

    pub(super) fn each_change_is_told() {
        let platform = WindowsPlatform::new(0).expect("a thread with messages");
        let changes = Rc::new(RefCell::new(Vec::<SystemSettings>::new()));
        let theme = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let colours = w!("ImmersiveColorSet");
        let text = w!("Software\\Microsoft\\Accessibility");
        let heard = Rc::new(RefCell::new(0_u32));
        let count = Rc::clone(&heard);
        let notices = platform
            .settings()
            .on_notice(Box::new(move || *count.borrow_mut() += 1));
        // The machine may be made with animations off.
        switch(SPI_SETCLIENTAREAANIMATION, true, true);
        until(|| false_after(300));
        assert_eq!(platform.settings().read().reduced_motion, Some(false));
        let mut watcher = Watcher::new(platform.settings());
        let mut told = |what: &str, change: &dyn Fn(), want: &dyn Fn(&SystemSettings) -> bool| {
            let before = *heard.borrow();
            change();
            let right = until(|| {
                if *heard.borrow() == before {
                    return false;
                }
                if let Some(now) = watcher.look(platform.settings()) {
                    changes.borrow_mut().push(now);
                }
                want(&platform.settings().read())
            });
            assert!(right, "{what}: {:?}", platform.settings().read());
            println!("  told: {what}");
        };
        told(
            "dark",
            &|| number(theme, w!("AppsUseLightTheme"), 0, colours),
            &|s| s.scheme == Some(Scheme::Dark),
        );
        told(
            "light",
            &|| number(theme, w!("AppsUseLightTheme"), 1, colours),
            &|s| s.scheme == Some(Scheme::Light),
        );
        told(
            "less transparency",
            &|| number(theme, w!("EnableTransparency"), 0, colours),
            &|s| s.reduced_transparency == Some(true),
        );
        told(
            "larger text",
            &|| number(text, w!("TextScaleFactor"), 150, w!("Accessibility")),
            &|s| s.text_scale == Some(1.5),
        );
        told(
            "less motion",
            &|| switch(SPI_SETCLIENTAREAANIMATION, false, true),
            &|s| s.reduced_motion == Some(true),
        );
        told(
            "a screen reader",
            &|| switch(SPI_SETSCREENREADER, true, false),
            &|s| s.screen_reader == Some(true),
        );
        assert!(!changes.borrow().is_empty());

        // Back, and silent once nobody listens.
        switch(SPI_SETSCREENREADER, false, false);
        switch(SPI_SETCLIENTAREAANIMATION, true, true);
        number(theme, w!("EnableTransparency"), 1, colours);
        until(|| false_after(300));
        drop(notices);
        let last = *heard.borrow();
        number(text, w!("TextScaleFactor"), 100, w!("Accessibility"));
        until(|| false_after(300));
        assert_eq!(*heard.borrow(), last, "a dropped listener was called");
    }

    /// True once `ms` have gone since the first of a row of calls.
    fn false_after(ms: u64) -> bool {
        thread_local! { static SINCE: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) }; }
        let since = SINCE.get().unwrap_or_else(Instant::now);
        let over = since.elapsed() > Duration::from_millis(ms);
        SINCE.set((!over).then_some(since));
        over
    }

    /// Presses a button of the file dialog once it is up. The dialog runs this
    /// thread's messages itself, so another thread watches for it.
    fn press(button: i32) -> std::thread::JoinHandle<bool> {
        // SAFETY: the number of this thread.
        #[allow(unsafe_code, reason = "naming this thread")]
        let thread = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::spawn(move || {
            for _ in 0..200 {
                std::thread::sleep(Duration::from_millis(50));
                let mut found = HWND::default();
                // SAFETY: the callback writes one window to `found`, which
                // outlives the call; then a button press to that dialog.
                #[allow(unsafe_code, reason = "finding and pressing the dialog")]
                unsafe {
                    let _ =
                        EnumThreadWindows(thread, Some(dialog), LPARAM((&raw mut found) as isize));
                    if !found.is_invalid() {
                        // It takes a press only once it has finished opening.
                        std::thread::sleep(Duration::from_millis(1500));
                        let id = usize::try_from(button).unwrap_or(0);
                        let _ = PostMessageW(Some(found), WM_COMMAND, WPARAM(id), LPARAM(0));
                        return true;
                    }
                }
            }
            false
        })
    }

    #[allow(unsafe_code, reason = "a callback of Windows'")]
    unsafe extern "system" fn dialog(window: HWND, to: LPARAM) -> BOOL {
        let mut name = [0u16; 32];
        // SAFETY: a buffer whose length goes with it, and the place the caller
        // gave for the answer.
        unsafe {
            let long = usize::try_from(GetClassNameW(window, &mut name)).unwrap_or(0);
            let name = String::from_utf16_lossy(name.get(..long).unwrap_or_default());
            if name == "#32770" && IsWindowVisible(window).as_bool() {
                *(to.0 as *mut HWND) = window;
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    pub(super) fn panels_open_and_answer() {
        // SAFETY: an ordinary window of a class Windows has.
        #[allow(unsafe_code, reason = "making a window")]
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Prismata"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                0,
                0,
                640,
                480,
                None,
                None,
                None,
                None,
            )
            .expect("a window")
        };
        let platform = WindowsPlatform::new(window.0 as isize).expect("a thread with messages");
        let one = |panel: Panel, button: Option<i32>| {
            let name = format!("{panel:?}");
            let presser = button.map(press);
            let replies = ask(&platform, panel);
            assert!(until(|| !replies.borrow().is_empty()), "{name}: no answer");
            if let Some(presser) = presser {
                assert!(presser.join().expect("the thread ran"), "{name}: no dialog");
            }
            let reply = replies.borrow().first().cloned().expect("an answer");
            println!("  {name}: {reply:?}");
            reply
        };
        let open = |kinds: &[&str]| Panel::OpenFile {
            kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
            many: true,
        };
        let no = Err(Refusal::Cancelled);
        assert_eq!(one(open(&["image/*", "text/plain"]), Some(IDCANCEL.0)), no);
        assert_eq!(one(Panel::ChooseFolder, Some(IDCANCEL.0)), no);
        assert_eq!(
            one(Panel::ChoosePhotos { most: Some(2) }, Some(IDCANCEL.0)),
            no
        );

        let folder = std::env::temp_dir().join(format!("prismata-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let file: PathBuf = folder.join("List.txt");
        let save = Panel::SaveFile {
            name: file.to_string_lossy().into_owned(),
        };
        let Ok(Outcome::Files(files)) = one(save, Some(IDOK.0)) else {
            panic!("nothing was saved");
        };
        let [saved] = files.as_slice() else {
            panic!("{files:?}");
        };
        assert_eq!(saved.name(), "List.txt");
        assert_eq!(
            saved.path().and_then(|p| p.parent()).map(|p| p.file_name()),
            Some(folder.file_name())
        );
        std::fs::remove_dir_all(&folder).expect("the folder goes");

        // Sharing is not tried: a Windows Server has no panel for it, and says
        // nothing at all.

        // A program with no name Windows knows, on a machine with no face,
        // finger or number set up.
        assert_eq!(one(Panel::LeaveToNotify, None), Err(Refusal::Undeclared));
        let confirm = Panel::ConfirmPerson {
            reason: "To see the list".into(),
        };
        assert_eq!(one(confirm, None), Err(Refusal::NothingSetUp));
    }
}
