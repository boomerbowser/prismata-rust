//! A field, as Text Services reads and writes it (design 08 §4).
//!
//! Windows' keyboards, its emoji panel, handwriting and voice typing do not
//! send letters. Each asks to have the words to itself for a moment, reads them,
//! puts others in their place, and says which of them are not finished. All of
//! that comes here, and goes on as the library's own changes.
#![allow(
    unsafe_code,
    clippy::wildcard_imports,
    clippy::inline_always,
    reason = "Text Services' own pointers and names, and what its macro writes"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use prismata_text::typing::Standing;
use prismata_text::{Change, Rect, Typing};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_NOTIMPL, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::Com::{CoTaskMemAlloc, FORMATETC, IDataObject};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::TextServices::*;
use windows::core::{
    BOOL, BSTR, Error, GUID, HRESULT, IUnknown, Interface as _, PCWSTR, PWSTR, Ref, Result,
    implement,
};

// `textstor.h`. The bindings leave its answers out.
const NOTHING_THERE: HRESULT = HRESULT(0x8004_0205_u32.cast_signed());
const NO_LOCK: HRESULT = HRESULT(0x8004_0201_u32.cast_signed());
const NO_SUCH_PLACE: HRESULT = HRESULT(0x8004_0200_u32.cast_signed());
const NO_LAYOUT: HRESULT = HRESULT(0x8004_0206_u32.cast_signed());
const NOT_ON_A_LETTER: HRESULT = HRESULT(0x8004_0207_u32.cast_signed());
const NOT_AT_ONCE: HRESULT = HRESULT(0x8004_0208_u32.cast_signed());
const ONLY_READ: HRESULT = HRESULT(0x8004_0209_u32.cast_signed());
const LATER: HRESULT = HRESULT(0x0004_0300);
const AT_ONCE: u32 = 1;
const READS: u32 = 2;
const WRITES: u32 = 6;
const ASKS_ONLY: u32 = 2;
const READ_ONLY: u32 = 1;
const NOTHING_HIDDEN: u32 = 8;
const NEAREST: u32 = 2;
/// The only view there is.
const VIEW: u32 = 1;

thread_local! {
    static STORES: RefCell<HashMap<u64, Rc<Store>>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// What Text Services holds. It may let go of it on any thread, so there is
/// nothing in it but a number, and the store itself is only on the window's.
#[implement(ITextStoreACP, ITfContextOwnerCompositionSink, Agile = false)]
pub(super) struct Door(u64);

impl Door {
    /// The way to `store`, until it is [`close`]d.
    pub(super) fn open(store: &Rc<Store>) -> ITextStoreACP {
        STORES.with_borrow_mut(|all| all.insert(store.id, Rc::clone(store)));
        Self(store.id).into()
    }

    fn store(&self) -> Result<Rc<Store>> {
        let store = STORES.with_borrow(|all| all.get(&self.0).cloned());
        store.ok_or_else(|| Error::from(E_FAIL))
    }
}

/// Nothing comes to `store` any more.
pub(super) fn close(store: &Store) {
    STORES.with_borrow_mut(|all| all.remove(&store.id));
}

/// One field, for as long as it has the focus.
pub(super) struct Store {
    id: u64,
    typing: Rc<dyn Typing>,
    window: HWND,
    field: u64,
    scope: InputScope,
    sink: RefCell<Option<ITextStoreACPSink>>,
    /// Who has the words to themselves, and may they write.
    lock: Cell<u32>,
    /// Someone who reads asked to write once they are done.
    waits: Cell<bool>,
    asks_scope: Cell<bool>,
    /// Where something is composed that has no letters yet.
    begins: Cell<Option<usize>>,
    /// The words were changed from here, and nobody was told.
    pub(super) wrote: Cell<bool>,
    /// The library kept fewer words than Text Services was told.
    pub(super) fewer: Cell<bool>,
    changed: Rc<dyn Fn()>,
}

fn place(at: i32) -> usize {
    usize::try_from(at).unwrap_or(0)
}

fn unit(at: usize) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}

fn over(range: Range<usize>, now: usize) -> TS_TEXTCHANGE {
    TS_TEXTCHANGE {
        acpStart: unit(range.start),
        acpOldEnd: unit(range.end),
        acpNewEnd: unit(now),
    }
}

/// How many pixels there are to a point.
pub(super) fn scale(window: HWND) -> f64 {
    const USUAL: f64 = 96.0; // lint-tokens: allow(Windows' own count of pixels to an inch at 100%)
    // SAFETY: a number of a window. For one that is gone it is nought.
    let dots = f64::from(unsafe { GetDpiForWindow(window) });
    if dots > 0.0 { dots / USUAL } else { 1.0 }
}

impl Store {
    pub(super) fn new(
        typing: Rc<dyn Typing>,
        window: HWND,
        field: u64,
        scope: InputScope,
        changed: Rc<dyn Fn()>,
    ) -> Self {
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        Self {
            id,
            typing,
            window,
            field,
            scope,
            sink: RefCell::default(),
            lock: Cell::new(0),
            waits: Cell::new(false),
            asks_scope: Cell::new(false),
            begins: Cell::new(None),
            wrote: Cell::new(false),
            fewer: Cell::new(false),
            changed,
        }
    }

    /// How the words are, while they are still this field's.
    fn now(&self) -> Result<Standing> {
        let now = self.typing.standing().filter(|s| s.field == self.field);
        now.ok_or_else(|| Error::from(E_FAIL))
    }

    fn may(&self, what: u32) -> Result<()> {
        if self.lock.get() & what == what {
            Ok(())
        } else {
            Err(NO_LOCK.into())
        }
    }

    /// A stretch of the words, where there is one. Less than nought is the end.
    fn stretch(&self, from: i32, to: i32) -> Result<Range<usize>> {
        let length = self.now()?.length;
        let from = place(from);
        let to = if to < 0 { length } else { place(to) };
        if from > to || to > length {
            return Err(NO_SUCH_PLACE.into());
        }
        Ok(from..to)
    }

    /// Puts words in place of others. Within what is composed it is composed
    /// anew, and elsewhere the words are finished.
    fn put(&self, range: Range<usize>, words: &str) -> Result<TS_TEXTCHANGE> {
        if self.typing.entry().is_none_or(|e| e.read_only) {
            return Err(ONLY_READ.into());
        }
        let before = self.now()?;
        let empty = self.begins.get().map(|at| at..at);
        let composed = before.composing.clone().or(empty);
        let within = composed.filter(|c| c.start <= range.start && range.end <= c.end);
        let long = words.encode_utf16().count();
        if let Some(c) = within {
            let left = self.typing.words(c.start..range.start);
            let right = self.typing.words(range.end..c.end);
            let caret = range.start.saturating_sub(c.start).saturating_add(long);
            let all = format!("{left}{words}{right}");
            // With no letters left it goes on, and the library's own is over.
            self.begins.set(all.is_empty().then_some(c.start));
            self.typing.change(Change::Compose {
                words: all,
                selected: Some(caret..caret),
                over: Some(c),
            });
        } else {
            self.typing.change(Change::Insert {
                words: words.to_owned(),
                over: Some(range.clone()),
            });
        }
        self.wrote.set(true);
        let after = self.now()?.length;
        // As many as there are now, however many were asked for.
        let end = range
            .end
            .saturating_add(after)
            .saturating_sub(before.length)
            .max(range.start);
        Ok(over(range, end))
    }

    fn select(&self, anchor: usize, focus: usize) {
        self.typing.change(Change::Select { anchor, focus });
        self.wrote.set(true);
    }

    /// The stretch that a composition is of.
    fn extent(range: &ITfRange) -> Result<Range<usize>> {
        let range: ITfRangeACP = range.cast()?;
        let (mut from, mut long) = (0, 0);
        // SAFETY: two numbers of this function's own.
        unsafe { range.GetExtent(&raw mut from, &raw mut long)? };
        let from = place(from);
        Ok(from..from.saturating_add(place(long)))
    }

    fn composes(&self, range: Range<usize>) {
        if range.is_empty() {
            self.begins.set(Some(range.start));
        } else {
            self.begins.set(None);
            self.typing.change(Change::ComposeAgain(range));
        }
        self.wrote.set(true);
    }

    fn on_screen(&self, place: Rect) -> RECT {
        let scale = scale(self.window);
        #[allow(clippy::cast_possible_truncation, reason = "whole pixels of a screen")]
        let (left, top, right, bottom) = (
            (place.x * scale).floor() as i32,
            (place.y * scale).floor() as i32,
            ((place.x + place.width) * scale).ceil() as i32,
            ((place.y + place.height) * scale).ceil() as i32,
        );
        let mut corners = [
            POINT { x: left, y: top },
            POINT {
                x: right,
                y: bottom,
            },
        ];
        for corner in &mut corners {
            // SAFETY: a point of this function's own. One of a window that is
            // gone stays as it is.
            let _ = unsafe { ClientToScreen(self.window, corner) };
        }
        let [from, to] = corners;
        RECT {
            left: from.x,
            top: from.y,
            right: to.x,
            bottom: to.y,
        }
    }

    // ------------------------------------------------- what others changed

    fn tell(&self, what: impl FnOnce(&ITextStoreACPSink)) {
        // Nothing is told to one who has the words: they are as it left them.
        let sink = self.sink.borrow().clone().filter(|_| self.lock.get() == 0);
        if let Some(sink) = sink {
            what(&sink);
        }
    }

    /// The application changed the words, which were that long.
    pub(super) fn others(&self, before: usize) {
        let Ok(now) = self.now() else {
            return;
        };
        let all = over(0..before, now.length);
        // SAFETY: a change of this function's own.
        self.tell(|sink| {
            let _ = unsafe { sink.OnTextChange(TEXT_STORE_TEXT_CHANGE_FLAGS(0), &raw const all) };
        });
        self.selected();
    }

    pub(super) fn selected(&self) {
        // SAFETY: a call with nothing in it.
        self.tell(|sink| {
            let _ = unsafe { sink.OnSelectionChange() };
        });
    }

    pub(super) fn moved(&self) {
        // SAFETY: a call with two numbers in it.
        self.tell(|sink| {
            let _ = unsafe { sink.OnLayoutChange(TS_LC_CHANGE, VIEW) };
        });
    }

    fn grants(&self, sink: &ITextStoreACPSink, lock: u32) -> HRESULT {
        self.lock.set(lock);
        // SAFETY: a call with a number in it. It comes back here, and nothing is
        // borrowed.
        let did = unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(lock)) };
        self.lock.set(0);
        did.map_or_else(|e| e.code(), |()| HRESULT(0))
    }
}

#[allow(non_snake_case, reason = "Text Services' own names")]
impl ITextStoreACP_Impl for Door_Impl {
    fn AdviseSink(&self, _: *const GUID, sink: Ref<IUnknown>, _: u32) -> Result<()> {
        let this = self.store()?;
        *this.sink.borrow_mut() = Some(sink.ok()?.cast()?);
        Ok(())
    }

    fn UnadviseSink(&self, _: Ref<IUnknown>) -> Result<()> {
        let this = self.store()?;
        *this.sink.borrow_mut() = None;
        Ok(())
    }

    fn RequestLock(&self, flags: u32) -> Result<HRESULT> {
        let this = self.store()?;
        let sink = this.sink.borrow().clone();
        let sink = sink.ok_or_else(|| Error::from(E_FAIL))?;
        let wants = flags & WRITES;
        let has = this.lock.get();
        if has != 0 {
            if flags & AT_ONCE != 0 {
                return Ok(NOT_AT_ONCE);
            }
            if has == READS && wants == WRITES {
                this.waits.set(true);
                return Ok(LATER);
            }
            return Err(E_FAIL.into());
        }
        let did = this.grants(&sink, wants);
        while this.waits.take() {
            let _ = this.grants(&sink, WRITES);
        }
        if this.wrote.get() {
            (this.changed)();
        }
        Ok(did)
    }

    fn GetStatus(&self) -> Result<TS_STATUS> {
        let this = self.store()?;
        let reads = this.typing.entry().is_none_or(|e| e.read_only);
        Ok(TS_STATUS {
            dwDynamicFlags: if reads { READ_ONLY } else { 0 },
            dwStaticFlags: NOTHING_HIDDEN,
        })
    }

    fn QueryInsert(
        &self,
        from: i32,
        to: i32,
        _: u32,
        start: *mut i32,
        end: *mut i32,
    ) -> Result<()> {
        let this = self.store()?;
        let range = this.stretch(from, to)?;
        // SAFETY: two places of the caller's to write in.
        unsafe {
            start.write(unit(range.start));
            end.write(unit(range.end));
        }
        Ok(())
    }

    fn GetSelection(
        &self,
        which: u32,
        most: u32,
        selection: *mut TS_SELECTION_ACP,
        fetched: *mut u32,
    ) -> Result<()> {
        let this = self.store()?;
        this.may(READS)?;
        // SAFETY: a place of the caller's to write in.
        unsafe { fetched.write(0) };
        // The first, which is also the only one, or "the usual one".
        if which != 0 && which != u32::MAX || most == 0 {
            return Err(NOTHING_THERE.into());
        }
        let now = this.now()?;
        let range = now.selected();
        // SAFETY: as many of the caller's to write in as `most`, and one is
        // written.
        unsafe {
            selection.write(TS_SELECTION_ACP {
                acpStart: unit(range.start),
                acpEnd: unit(range.end),
                style: TS_SELECTIONSTYLE {
                    ase: if range.is_empty() {
                        TS_AE_NONE
                    } else if now.focus < now.anchor {
                        TS_AE_START
                    } else {
                        TS_AE_END
                    },
                    fInterimChar: false.into(),
                },
            });
            fetched.write(1);
        }
        Ok(())
    }

    fn SetSelection(&self, count: u32, selection: *const TS_SELECTION_ACP) -> Result<()> {
        let this = self.store()?;
        this.may(WRITES)?;
        if count != 1 || selection.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: one of the caller's, as it said.
        let wanted = unsafe { selection.read() };
        let range = this.stretch(wanted.acpStart, wanted.acpEnd)?;
        if wanted.style.ase == TS_AE_START {
            this.select(range.end, range.start);
        } else {
            this.select(range.start, range.end);
        }
        Ok(())
    }

    fn GetText(
        &self,
        from: i32,
        to: i32,
        words: PWSTR,
        room: u32,
        written: *mut u32,
        runs: *mut TS_RUNINFO,
        most_runs: u32,
        run_count: *mut u32,
        next: *mut i32,
    ) -> Result<()> {
        let this = self.store()?;
        this.may(READS)?;
        let range = this.stretch(from, to)?;
        let room = usize::try_from(room).unwrap_or(0);
        let units: Vec<u16> = this.typing.words(range.clone()).encode_utf16().collect();
        // Only as many as there is room for, or all where none are asked for.
        let count = if words.is_null() || room == 0 {
            0
        } else {
            units.len().min(room)
        };
        let told = if count == 0 && room == 0 {
            range.len()
        } else {
            count
        };
        // SAFETY: the caller's own room for `room` letters, one run and three
        // numbers, each as it said.
        unsafe {
            if count > 0 {
                std::ptr::copy_nonoverlapping(units.as_ptr(), words.0, count);
            }
            if !written.is_null() {
                written.write(u32::try_from(count).unwrap_or(0));
            }
            let run = most_runs > 0 && !runs.is_null() && told > 0;
            if run {
                runs.write(TS_RUNINFO {
                    uCount: u32::try_from(told).unwrap_or(0),
                    r#type: TS_RT_PLAIN,
                });
            }
            if !run_count.is_null() {
                run_count.write(u32::from(run));
            }
            if !next.is_null() {
                next.write(unit(range.start.saturating_add(told)));
            }
        }
        Ok(())
    }

    fn SetText(
        &self,
        _: u32,
        from: i32,
        to: i32,
        words: &PCWSTR,
        count: u32,
    ) -> Result<TS_TEXTCHANGE> {
        let this = self.store()?;
        this.may(WRITES)?;
        let range = this.stretch(from, to)?;
        this.put(range, &read(*words, count))
    }

    fn GetFormattedText(&self, _: i32, _: i32) -> Result<IDataObject> {
        Err(E_NOTIMPL.into())
    }

    fn GetEmbedded(&self, _: i32, _: *const GUID, _: *const GUID) -> Result<IUnknown> {
        Err(E_NOTIMPL.into())
    }

    fn QueryInsertEmbedded(&self, _: *const GUID, _: *const FORMATETC) -> Result<BOOL> {
        Ok(false.into())
    }

    fn InsertEmbedded(&self, _: u32, _: i32, _: i32, _: Ref<IDataObject>) -> Result<TS_TEXTCHANGE> {
        Err(E_NOTIMPL.into())
    }

    fn InsertTextAtSelection(
        &self,
        flags: u32,
        words: &PCWSTR,
        count: u32,
        start: *mut i32,
        end: *mut i32,
        change: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        let this = self.store()?;
        let asks = flags & ASKS_ONLY != 0;
        this.may(if asks { READS } else { WRITES })?;
        let selected = this.now()?.selected();
        let did = if asks {
            over(selected.clone(), selected.end)
        } else {
            this.put(selected, &read(*words, count))?
        };
        // SAFETY: the caller's own places to write in, where it gave some.
        unsafe {
            if !start.is_null() {
                start.write(did.acpStart);
            }
            if !end.is_null() {
                end.write(did.acpNewEnd);
            }
            if !change.is_null() && !asks {
                change.write(did);
            }
        }
        Ok(())
    }

    fn InsertEmbeddedAtSelection(
        &self,
        _: u32,
        _: Ref<IDataObject>,
        _: *mut i32,
        _: *mut i32,
        _: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn RequestSupportedAttrs(&self, _: u32, count: u32, asked: *const GUID) -> Result<()> {
        let this = self.store()?;
        this.asks(count, asked);
        Ok(())
    }

    fn RequestAttrsAtPosition(&self, _: i32, count: u32, asked: *const GUID, _: u32) -> Result<()> {
        let this = self.store()?;
        this.asks(count, asked);
        Ok(())
    }

    fn RequestAttrsTransitioningAtPosition(
        &self,
        _: i32,
        _: u32,
        _: *const GUID,
        _: u32,
    ) -> Result<()> {
        let this = self.store()?;
        this.asks_scope.set(false);
        Ok(())
    }

    fn FindNextAttrTransition(
        &self,
        _: i32,
        halt: i32,
        _: u32,
        _: *const GUID,
        _: u32,
        next: *mut i32,
        found: *mut BOOL,
        offset: *mut i32,
    ) -> Result<()> {
        // All of a field is of one kind.
        // SAFETY: three places of the caller's to write in, where it gave some.
        unsafe {
            if !next.is_null() {
                next.write(halt);
            }
            if !found.is_null() {
                found.write(false.into());
            }
            if !offset.is_null() {
                offset.write(0);
            }
        }
        Ok(())
    }

    fn RetrieveRequestedAttrs(
        &self,
        most: u32,
        values: *mut TS_ATTRVAL,
        fetched: *mut u32,
    ) -> Result<()> {
        let this = self.store()?;
        let gives = this.asks_scope.take() && most > 0;
        // SAFETY: as many of the caller's to write in as `most`, and at most one
        // is written.
        unsafe {
            if gives {
                let scope: ITfInputScope = Scope(this.scope).into();
                let scope: IUnknown = scope.cast()?;
                values.write(TS_ATTRVAL {
                    idAttr: GUID_PROP_INPUTSCOPE,
                    dwOverlapId: 0,
                    varValue: VARIANT::from(scope),
                });
            }
            fetched.write(u32::from(gives));
        }
        Ok(())
    }

    fn GetEndACP(&self) -> Result<i32> {
        let this = self.store()?;
        this.may(READS)?;
        Ok(unit(this.now()?.length))
    }

    fn GetActiveView(&self) -> Result<u32> {
        Ok(VIEW)
    }

    fn GetACPFromPoint(&self, _: u32, at: *const POINT, flags: u32) -> Result<i32> {
        let this = self.store()?;
        // SAFETY: a point of the caller's.
        let mut at = unsafe { at.read() };
        // SAFETY: a point of this function's own.
        let _ = unsafe { ScreenToClient(this.window, &raw mut at) };
        let scale = scale(this.window);
        let (x, y) = (f64::from(at.x) / scale, f64::from(at.y) / scale);
        let field = this.typing.field();
        let within =
            field.is_some_and(|f| x >= f.x && x < f.x + f.width && y >= f.y && y < f.y + f.height);
        let place = this
            .typing
            .nearest((x, y))
            .filter(|_| within || flags & NEAREST != 0);
        place.map(unit).ok_or_else(|| Error::from(NOT_ON_A_LETTER))
    }

    fn GetTextExt(
        &self,
        _: u32,
        from: i32,
        to: i32,
        place: *mut RECT,
        clipped: *mut BOOL,
    ) -> Result<()> {
        let this = self.store()?;
        this.may(READS)?;
        let range = this.stretch(from, to)?;
        let caret = this.typing.caret(range.start);
        let places = this.typing.places(range);
        let all = places.into_iter().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect {
                x,
                y,
                width: (a.x + a.width).max(b.x + b.width) - x,
                height: (a.y + a.height).max(b.y + b.height) - y,
            }
        });
        let all = all.or(caret).ok_or_else(|| Error::from(NO_LAYOUT))?;
        let field = this.typing.field().unwrap_or(all);
        let whole = all.x >= field.x && all.x + all.width <= field.x + field.width;
        // SAFETY: two places of the caller's to write in.
        unsafe {
            place.write(this.on_screen(all));
            clipped.write((!whole).into());
        }
        Ok(())
    }

    fn GetScreenExt(&self, _: u32) -> Result<RECT> {
        let this = self.store()?;
        let field = this.typing.field().ok_or_else(|| Error::from(NO_LAYOUT))?;
        Ok(this.on_screen(field))
    }

    fn GetWnd(&self, _: u32) -> Result<HWND> {
        let this = self.store()?;
        Ok(this.window)
    }
}

impl Store {
    fn asks(&self, count: u32, asked: *const GUID) {
        let count = usize::try_from(count).unwrap_or(0);
        let asked = if asked.is_null() || count == 0 {
            &[]
        } else {
            // SAFETY: as many of the caller's as it said.
            unsafe { std::slice::from_raw_parts(asked, count) }
        };
        self.asks_scope.set(asked.contains(&GUID_PROP_INPUTSCOPE));
    }
}

fn read(words: PCWSTR, count: u32) -> String {
    let count = usize::try_from(count).unwrap_or(0);
    if words.is_null() || count == 0 {
        return String::new();
    }
    // SAFETY: as many letters of the caller's as it said.
    let units = unsafe { std::slice::from_raw_parts(words.0, count) };
    String::from_utf16_lossy(units)
}

#[allow(non_snake_case, reason = "Text Services' own names")]
impl ITfContextOwnerCompositionSink_Impl for Door_Impl {
    fn OnStartComposition(&self, composition: Ref<ITfCompositionView>) -> Result<BOOL> {
        let this = self.store()?;
        // SAFETY: the composition that Text Services gave.
        let range = unsafe { composition.ok()?.GetRange()? };
        this.composes(Store::extent(&range)?);
        Ok(true.into())
    }

    fn OnUpdateComposition(&self, _: Ref<ITfCompositionView>, range: Ref<ITfRange>) -> Result<()> {
        let this = self.store()?;
        if let Some(range) = range.as_ref() {
            let range = Store::extent(range)?;
            let has = this.typing.standing().and_then(|s| s.composing);
            if has.as_ref() != Some(&range) {
                this.composes(range);
            }
        }
        Ok(())
    }

    fn OnEndComposition(&self, _: Ref<ITfCompositionView>) -> Result<()> {
        let this = self.store()?;
        this.begins.set(None);
        let before = this.now().map(|s| s.length);
        this.typing.change(Change::Finish);
        this.wrote.set(true);
        if before.ok() != this.now().map(|s| s.length).ok() {
            // More was composed than the field takes.
            this.fewer.set(true);
        }
        Ok(())
    }
}

/// What a field is for, in Windows' words.
#[implement(ITfInputScope)]
struct Scope(InputScope);

#[allow(non_snake_case, reason = "Text Services' own names")]
impl ITfInputScope_Impl for Scope_Impl {
    fn GetInputScopes(&self, scopes: *mut *mut InputScope, count: *mut u32) -> Result<()> {
        // SAFETY: room for one, which the caller frees, and two places of the
        // caller's to write in.
        unsafe {
            let room: *mut InputScope = CoTaskMemAlloc(size_of::<InputScope>()).cast();
            if room.is_null() {
                return Err(E_FAIL.into());
            }
            room.write(self.0);
            scopes.write(room);
            count.write(1);
        }
        Ok(())
    }

    fn GetPhrase(&self, _: *mut *mut BSTR, count: *mut u32) -> Result<()> {
        // SAFETY: a place of the caller's to write in.
        unsafe { count.write(0) };
        Err(E_NOTIMPL.into())
    }

    fn GetRegularExpression(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetSRGS(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetXML(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }
}
