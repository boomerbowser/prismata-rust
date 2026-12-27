//! The library's own screen in a window of Windows that is never shown. What a
//! keyboard of Text Services does is done to it, and UI Automation reads it from
//! another thread, as Narrator does from another process.
#![allow(
    unsafe_code,
    clippy::undocumented_unsafe_blocks,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::wildcard_imports,
    clippy::inline_always,
    reason = "a test: it plays Windows' part, and may panic"
)]

#[cfg(windows)]
#[path = "../examples/common/shopping.rs"]
mod shopping;

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let mut checks: Vec<(&str, fn())> = vec![
        ("words", asked::words_come_from_text_services),
        ("composing", asked::japanese_is_composed_in_place),
        ("places", asked::windows_finds_the_letters),
        ("letters", asked::letters_come_from_keys),
        ("focus", asked::the_keyboard_goes_with_the_focus),
        ("told", asked::what_the_application_changes_is_told),
        ("password", asked::a_password_is_dots_and_composes_nothing),
        ("reading", asked::the_screen_is_read_and_worked),
    ];
    if std::env::var_os("CI").is_some() {
        // It would take the place of what a person copied.
        checks.push(("clipboard", asked::the_clipboard_keeps_words));
    }
    let count = checks.len();
    // A machine like this one is far away, so every check says how it went.
    let passed = checks.into_iter().filter(|(name, check)| {
        let did = std::panic::catch_unwind(check).is_ok();
        println!("{} {name}", if did { "ok" } else { "FAILED" });
        did
    });
    let passed = passed.count();
    assert_eq!(passed, count, "some of the checks failed");
    println!("windows_window: {passed} passed");
}

#[cfg(windows)]
mod asked {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use prismata_a11y::Source;
    use prismata_platform::windows::{WindowsClipboard, WindowsKeyboard, WindowsReader};
    use prismata_text::typing::Clipboard;
    use prismata_text::{Change, Typing};
    use prismata_ui::access::Listened;
    use prismata_ui::{DeviceClass, Feel};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::UI::TextServices::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE, WNDCLASSW,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{Interface as _, Ref, Result, implement, w};

    use super::shopping::Shown;

    unsafe extern "system" fn usual(window: HWND, what: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(window, what, a, b) }
    }

    /// `TF_ES_SYNC` and `TF_ES_READWRITE`.
    const AT_ONCE_TO_WRITE: u32 = 1 | 6;

    struct Bench {
        shown: Shown,
        window: HWND,
        keyboard: WindowsKeyboard,
        reader: WindowsReader,
        /// How often a frame was asked for.
        asked: Rc<Cell<u32>>,
        services: ITfThreadMgr,
        client: u32,
    }

    impl Bench {
        fn new() -> Self {
            let window = unsafe {
                let program = GetModuleHandleW(None).unwrap().into();
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(usual),
                    hInstance: program,
                    lpszClassName: w!("prismata.test"),
                    ..WNDCLASSW::default()
                });
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("prismata.test"),
                    w!("Shopping"),
                    WS_OVERLAPPEDWINDOW,
                    100,
                    100,
                    600,
                    500,
                    None,
                    None,
                    Some(program),
                    None,
                )
                .unwrap()
            };
            let shown = Shown::new(Feel::Desktop, DeviceClass::Desktop, None);
            let asked = Rc::new(Cell::new(0));
            let count = Rc::clone(&asked);
            let changed: Rc<dyn Fn()> = Rc::new(move || count.set(count.get() + 1));
            let typing: Rc<dyn Typing> = Rc::new(shown.screen.clone());
            let source: Rc<dyn Source> = Rc::new(Listened::new(&shown.screen));
            let handle = window.0 as isize;
            let keyboard = WindowsKeyboard::new(handle, typing, Rc::clone(&changed)).unwrap();
            let reader = WindowsReader::new(handle, source, &changed).unwrap();
            let services: ITfThreadMgr =
                unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                    .unwrap();
            let client = unsafe { services.Activate() }.unwrap();
            let bench = Self {
                shown,
                window,
                keyboard,
                reader,
                asked,
                services,
                client,
            };
            bench.frame();
            bench
        }

        fn frame(&self) {
            self.shown.lay_out(560.0, 440.0);
            self.keyboard.frame();
            self.reader.frame();
        }

        fn focus(&self, at: usize) {
            assert!(self.shown.focus(at));
            self.frame();
        }

        fn context(&self) -> ITfContext {
            unsafe { self.services.GetFocus().unwrap().GetTop().unwrap() }
        }

        /// Has the words to itself for a moment, as a keyboard does.
        fn edit<T: 'static>(
            &self,
            does: impl FnOnce(&ITfContext, u32) -> Result<T> + 'static,
        ) -> T {
            let context = self.context();
            let out = Rc::new(RefCell::new(None));
            let (into, with) = (Rc::clone(&out), context.clone());
            DOES.set(Some(Box::new(move |cookie| {
                *into.borrow_mut() = Some(does(&with, cookie)?);
                Ok(())
            })));
            let session: ITfEditSession = Session.into();
            let did = unsafe {
                context.RequestEditSession(
                    self.client,
                    &session,
                    TF_CONTEXT_EDIT_CONTEXT_FLAGS(AT_ONCE_TO_WRITE),
                )
            };
            did.unwrap().ok().unwrap();
            self.frame();
            let done = out.borrow_mut().take();
            done.expect("it was done")
        }

        fn insert(&self, words: &'static str) {
            self.edit(move |context, cookie| unsafe {
                let at: ITfInsertAtSelection = context.cast()?;
                let range = at.InsertTextAtSelection(
                    cookie,
                    INSERT_TEXT_AT_SELECTION_FLAGS(0),
                    &wide(words),
                )?;
                range.Collapse(cookie, TF_ANCHOR_END)?;
                select(context, cookie, &range)
            });
        }

        /// All that Text Services thinks there is.
        fn all(&self) -> String {
            self.edit(|context, cookie| unsafe {
                let range = context.GetStart(cookie)?;
                let mut moved = 0;
                range.ShiftEnd(cookie, 1000, &raw mut moved, std::ptr::null())?;
                let mut units = [0; 1000];
                let mut count = 0;
                range.GetText(cookie, 0, &mut units, &raw mut count)?;
                Ok(String::from_utf16_lossy(&units[..count as usize]))
            })
        }

        fn name(&self) -> String {
            self.shown.screen.0.borrow().state().name.clone()
        }

        fn standing(&self) -> prismata_text::typing::Standing {
            self.shown.screen.standing().unwrap()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            unsafe {
                let _ = self.services.Deactivate();
                let _ = DestroyWindow(self.window);
            }
        }
    }

    type Does = Box<dyn FnOnce(u32) -> Result<()>>;
    thread_local! {
        static DOES: RefCell<Option<Does>> = const { RefCell::new(None) };
    }

    #[implement(ITfEditSession, Agile = false)]
    struct Session;

    impl ITfEditSession_Impl for Session_Impl {
        fn DoEditSession(&self, cookie: u32) -> Result<()> {
            DOES.take().expect("something to do")(cookie)
        }
    }

    /// Hears that the library put an end to what is composed.
    #[implement(ITfCompositionSink, Agile = false)]
    struct Over;

    impl ITfCompositionSink_Impl for Over_Impl {
        fn OnCompositionTerminated(&self, _: u32, _: Ref<ITfComposition>) -> Result<()> {
            Ok(())
        }
    }

    fn wide(words: &str) -> Vec<u16> {
        words.encode_utf16().collect()
    }

    fn select(context: &ITfContext, cookie: u32, range: &ITfRange) -> Result<()> {
        let to = TF_SELECTION {
            range: std::mem::ManuallyDrop::new(Some(range.clone())),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: false.into(),
            },
        };
        let did = unsafe { context.SetSelection(cookie, std::slice::from_ref(&to)) };
        drop(std::mem::ManuallyDrop::into_inner(to.range));
        did
    }

    /// What is selected, and which end of it moves.
    fn selected(context: &ITfContext, cookie: u32) -> Result<(ITfRange, TfActiveSelEnd)> {
        let mut has = [TF_SELECTION::default()];
        let mut count = 0;
        unsafe { context.GetSelection(cookie, TF_DEFAULT_SELECTION, &mut has, &raw mut count)? };
        let [has] = has;
        let range = std::mem::ManuallyDrop::into_inner(has.range);
        Ok((range.expect("a range"), has.style.ase))
    }

    pub(super) fn words_come_from_text_services() {
        let bench = Bench::new();
        bench.focus(0);
        let before = bench.asked.get();
        bench.insert("Teh");
        assert!(bench.asked.get() > before, "a frame is asked for");
        assert_eq!(bench.name(), "Teh");
        // A correction puts other words in place of those.
        bench.edit(|context, cookie| unsafe {
            let range = context.GetStart(cookie)?;
            let mut moved = 0;
            range.ShiftEnd(cookie, 3, &raw mut moved, std::ptr::null())?;
            range.SetText(cookie, 0, &wide("The"))
        });
        assert_eq!(bench.name(), "The");
        bench.insert(" 🍵");
        assert_eq!(
            (bench.name(), bench.all()),
            ("The 🍵".into(), "The 🍵".into())
        );
        assert_eq!(bench.standing().focus, 6);
    }

    pub(super) fn japanese_is_composed_in_place() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("ab");
        let kept: Rc<RefCell<Option<ITfComposition>>> = Rc::default();
        // It begins with nothing in it, as Windows' own keyboard does.
        let into = Rc::clone(&kept);
        bench.edit(move |context, cookie| unsafe {
            let (range, _) =
                selected(context, cookie).inspect_err(|e| println!("  the selection: {e}"))?;
            let of: ITfContextComposition = context.cast()?;
            let over: ITfCompositionSink = Over.into();
            let composition = of
                .StartComposition(cookie, &range, &over)
                .inspect_err(|e| println!("  the beginning: {e}"))?;
            *into.borrow_mut() = Some(composition);
            Ok(())
        });
        let put = |words: &'static str| {
            let kept = Rc::clone(&kept);
            bench.edit(move |context, cookie| unsafe {
                let range = kept.borrow().as_ref().unwrap().GetRange()?;
                range
                    .SetText(cookie, 0, &wide(words))
                    .inspect_err(|e| println!("  putting {words}: {e}"))?;
                let end = range.Clone()?;
                end.Collapse(cookie, TF_ANCHOR_END)?;
                select(context, cookie, &end)
            });
        };
        put("に");
        assert_eq!(bench.standing().composing, Some(2..3));
        put("にほん");
        assert_eq!(bench.standing().composing, Some(2..5));
        assert_eq!(bench.standing().focus, 5);
        // Only a part of what is composed is put otherwise.
        let of = Rc::clone(&kept);
        bench.edit(move |_, cookie| unsafe {
            let range = of.borrow().as_ref().unwrap().GetRange()?;
            let mut moved = 0;
            range.ShiftStart(cookie, 1, &raw mut moved, std::ptr::null())?;
            range.SetText(cookie, 0, &wide("本"))
        });
        assert_eq!(bench.shown.screen.words(0..99), "abに本");
        put("日本");
        assert_eq!(bench.standing().composing, Some(2..4));
        // The words are not the application's before they are finished.
        let of = Rc::clone(&kept);
        bench
            .edit(move |_, cookie| unsafe { of.borrow().as_ref().unwrap().EndComposition(cookie) });
        assert_eq!(bench.standing().composing, None);
        assert_eq!(
            (bench.name(), bench.all()),
            ("ab日本".into(), "ab日本".into())
        );
        // One taken back leaves nothing.
        assert!(bench.shown.screen.change(Change::Undo));
        bench.frame();
        assert_eq!(bench.all(), "ab");
    }

    pub(super) fn windows_finds_the_letters() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("Bread");
        let (whole, first) = bench.edit(|context, cookie| unsafe {
            let view = context.GetActiveView()?;
            let range = context.GetStart(cookie)?;
            let (mut moved, mut clipped) = (0, false.into());
            range.ShiftEnd(cookie, 5, &raw mut moved, std::ptr::null())?;
            let mut whole = RECT::default();
            view.GetTextExt(cookie, &range, &raw mut whole, &raw mut clipped)?;
            range.ShiftEnd(cookie, -4, &raw mut moved, std::ptr::null())?;
            let mut first = RECT::default();
            view.GetTextExt(cookie, &range, &raw mut first, &raw mut clipped)?;
            Ok((whole, first))
        });
        let mut corner = POINT::default();
        unsafe { ClientToScreen(bench.window, &raw mut corner) }.unwrap();
        let field = bench.shown.screen.field().unwrap();
        assert!(
            whole.left >= corner.x && whole.top >= corner.y,
            "{whole:?} {corner:?}"
        );
        assert!(f64::from(whole.bottom - corner.y) >= field.y, "{whole:?}");
        assert_eq!((first.left, first.top), (whole.left, whole.top));
        assert!(first.right < whole.right && first.right > first.left);
    }

    pub(super) fn letters_come_from_keys() {
        let bench = Bench::new();
        assert!(!bench.keyboard.letter(u16::from(b'a')), "there is no field");
        bench.focus(0);
        for unit in wide("T🍵") {
            assert!(bench.keyboard.letter(unit));
        }
        // Backspace and the return key are told as keys, and not as letters.
        assert!(!bench.keyboard.letter(8) && !bench.keyboard.letter(13));
        bench.frame();
        assert_eq!((bench.name(), bench.all()), ("T🍵".into(), "T🍵".into()));
    }

    pub(super) fn the_keyboard_goes_with_the_focus() {
        let bench = Bench::new();
        let has = || unsafe { bench.services.GetFocus() }.ok();
        bench.focus(0);
        let first = has().expect("a field has the keyboard");
        bench.insert("Milk");
        bench.focus(2);
        let second = has().expect("another has it");
        assert_ne!(first, second);
        assert_eq!(bench.all(), "");
        bench.insert("one");
        assert_eq!(bench.name(), "Milk");
        assert_eq!(bench.shown.screen.0.borrow().state().notes, "one");
        bench.shown.screen.0.borrow_mut().blur();
        bench.frame();
        assert_ne!(has(), Some(second), "it goes with the focus");
    }

    pub(super) fn what_the_application_changes_is_told() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("Milk");
        bench
            .shown
            .screen
            .0
            .borrow_mut()
            .update(|s| s.name = "Sugar and tea".into());
        bench.frame();
        assert_eq!(bench.all(), "Sugar and tea");
        assert!(bench.shown.screen.change(Change::Select {
            anchor: 5,
            focus: 0
        }));
        bench.frame();
        let chosen = bench.edit(|context, cookie| unsafe {
            let (range, ase) = selected(context, cookie)?;
            let mut count = 0;
            let mut units = [0; 50];
            range.GetText(cookie, 0, &mut units, &raw mut count)?;
            Ok((String::from_utf16_lossy(&units[..count as usize]), ase))
        });
        assert_eq!(chosen, ("Sugar".into(), TF_AE_START));
    }

    pub(super) fn a_password_is_dots_and_composes_nothing() {
        let bench = Bench::new();
        bench.focus(1);
        for unit in wide("cat") {
            assert!(bench.keyboard.letter(unit));
        }
        bench.frame();
        assert_eq!(bench.all(), "•••");
        assert_eq!(bench.shown.screen.0.borrow().state().secret, "cat");
        let off = unsafe {
            let of: ITfCompartmentMgr = bench.context().cast().unwrap();
            let off = of
                .GetCompartment(&GUID_COMPARTMENT_KEYBOARD_DISABLED)
                .unwrap();
            i32::try_from(&off.GetValue().unwrap()).unwrap()
        };
        assert_eq!(off, 1);
    }

    /// Asks from another thread, while this one answers.
    fn ask<T: Send + 'static>(
        bench: &Bench,
        asks: impl FnOnce(&IUIAutomation, &IUIAutomationElement) -> Result<T> + Send + 'static,
    ) -> T {
        let window = bench.window.0 as isize;
        let thread = std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let top = uia.ElementFromHandle(HWND(window as *mut _)).unwrap();
            asks(&uia, &top).unwrap()
        });
        let began = Instant::now();
        while !thread.is_finished() {
            assert!(began.elapsed() < Duration::from_secs(60), "nobody answered");
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
            }
            bench.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        thread.join().unwrap()
    }

    fn told(words: &windows::core::BSTR) -> String {
        String::from_utf16_lossy(words)
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Heard {
        name: String,
        kind: UIA_CONTROLTYPE_ID,
        inside: String,
        place: (i32, i32),
    }

    fn read(bench: &Bench) -> Vec<Heard> {
        ask(bench, |uia, top| unsafe {
            let all = top.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition()?)?;
            let walker = uia.ControlViewWalker()?;
            (0..all.Length()?)
                .map(|at| {
                    let one = all.GetElement(at)?;
                    let around = walker.GetParentElement(&one)?;
                    let place = |id| -> Result<i32> {
                        Ok(i32::try_from(&one.GetCurrentPropertyValue(id)?).unwrap_or(0))
                    };
                    Ok(Heard {
                        name: told(&one.CurrentName()?),
                        kind: one.CurrentControlType()?,
                        inside: told(&around.CurrentName()?),
                        place: (
                            place(UIA_PositionInSetPropertyId)?,
                            place(UIA_SizeOfSetPropertyId)?,
                        ),
                    })
                })
                .collect()
        })
    }

    fn press(bench: &Bench, name: &'static str, inside: &'static str) {
        ask(bench, move |uia, top| unsafe {
            let all = top.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition()?)?;
            let walker = uia.ControlViewWalker()?;
            for at in 0..all.Length()? {
                let one = all.GetElement(at)?;
                let around = walker.GetParentElement(&one)?.CurrentName()?;
                if told(&one.CurrentName()?) == name && told(&around) == inside {
                    let press: IUIAutomationInvokePattern =
                        one.GetCurrentPatternAs(UIA_InvokePatternId)?;
                    return press.Invoke();
                }
            }
            panic!("no {name} in {inside}");
        });
        // It comes back through this thread's own messages.
        ask(bench, |_, _| Ok(()));
    }

    pub(super) fn the_screen_is_read_and_worked() {
        let bench = Bench::new();
        let all = read(&bench);
        for heard in &all {
            println!("  {heard:?}");
        }
        let find = |name: &str, kind| {
            all.iter()
                .find(|h| h.name == name && h.kind == kind)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        find("Item name", UIA_EditControlTypeId);
        find("Add", UIA_ButtonControlTypeId);
        let bread = find("Bread", UIA_ListItemControlTypeId);
        assert_eq!((bread.place, bread.inside.as_str()), ((1, 3), "Items"));
        // What a swipe would do has a button of its own in each.
        let acts = all
            .iter()
            .filter(|h| h.name == "Remove" && h.kind == UIA_ButtonControlTypeId);
        let inside: Vec<_> = acts.map(|h| h.inside.as_str()).collect();
        for item in ["Bread", "نعناع", "お茶"] {
            assert!(inside.contains(&item), "{inside:?}");
        }
        press(&bench, "Remove", "Bread");
        let all = read(&bench);
        assert!(all.iter().any(|h| h.name == "Keep"), "{all:?}");
        assert!(
            all.iter().all(|h| h.name != "Add"),
            "beneath a dialog is nothing"
        );
    }

    pub(super) fn the_clipboard_keeps_words() {
        let bench = Bench::new();
        let board = WindowsClipboard::new(bench.window.0 as isize);
        board.put("one\ntwo 🍵");
        assert_eq!(board.words().as_deref(), Some("one\ntwo 🍵"));
        board.put("");
        assert_eq!(board.words().as_deref(), Some(""));
    }
}
