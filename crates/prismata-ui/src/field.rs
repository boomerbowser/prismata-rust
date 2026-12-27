//! A field that a person types in (design 08 §4).
//!
//! The words are the application's. [`field`] shows them, and says what they are
//! after each change. What is selected, what is being composed and what can be
//! taken back are the field's own, and stay while the screen is described again.
//!
//! What a system's keyboard asks and does goes through [`Typing`], which a
//! [`Shared`] root answers. The keys of a keyboard that is only keys go through
//! [`Root::input`], and letters do not: which letter a key is, is the system's
//! to say.

use core::num::NonZeroU32;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use prismata_a11y::accesskit::TextSelection;
use prismata_a11y::{Is, Says, Takes};
use prismata_text::typing::{Capitals, Change, Content, Entry, Keys, Returns, Standing, Typing};
pub use prismata_text::typing::{Clipboard, OwnClipboard};
use prismata_text::{Editor, Erase, Fonts, Go, Rect, Type, Unit};

use crate::access;
use crate::focus::Stop;
use crate::input::{Key, KeyEvent, Modifiers};
use crate::physics::Feel;
use crate::root::Root;
use crate::tree::{self, ElementId, Kind, Tree};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// How a field is, as its view says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Asks {
    kind: Type,
    entry: Entry,
    /// It is drawn as dots.
    dots: bool,
    most: Option<usize>,
    lines: NonZeroU32,
}

/// What is kept with a field's element.
#[derive(Clone)]
pub(crate) struct Kept {
    pub(crate) editor: Editor,
    asks: Asks,
    /// What the application was told last, or said itself.
    told: Rc<RefCell<String>>,
    /// What the application says instead, once what is composed is finished.
    instead: Option<String>,
    /// How far a line that is longer than its room is pushed back, in points.
    pub(crate) back: f64,
}

impl core::fmt::Debug for Kept {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut out = f.debug_struct("Kept");
        out.field("editor", &self.editor).finish_non_exhaustive()
    }
}

impl Kept {
    /// Whether it holds as many lines as are typed.
    pub(crate) fn paragraphs(&self) -> bool {
        self.asks.entry.paragraphs
    }

    /// Whether it can only be read.
    pub(crate) fn is_read_only(&self) -> bool {
        self.asks.entry.read_only
    }

    /// The caret, or where it would be, with how far it is pushed back.
    fn caret(&self, at: usize) -> Rect {
        self.pushed(self.editor.caret_of(at))
    }

    /// The caret as it is drawn, in the field.
    pub(crate) fn caret_at(&self, caret: Rect) -> Rect {
        Rect {
            width: CARET,
            ..self.pushed(caret)
        }
    }

    fn pushed(&self, caret: Rect) -> Rect {
        // At the very edge there is room for it only on this side.
        let most = (self.editor.width() - CARET).max(0.0);
        Rect {
            x: (caret.x - self.back).min(most),
            ..caret
        }
    }

    /// Pushes a line that is longer than its room as little as brings the caret
    /// into it.
    fn follow(&mut self, width: f64) {
        if self.asks.entry.paragraphs {
            self.back = 0.0;
            return;
        }
        let words = self.editor.words();
        let ends = self.editor.places(0..words.len());
        let left = ends.iter().map(|r| r.x).fold(0.0_f64, f64::min);
        let right = ends.iter().map(|r| r.x + r.width);
        // Past the edge, the caret at its end has to be seen, too. By less than
        // half a point it is not past it: letters are measured less finely.
        let right = right
            .filter(|edge| *edge > width + 0.5)
            .map(|edge| edge + CARET);
        let right = right.fold(width, f64::max);
        // The letter before the caret is seen with it: it was typed last, and in
        // a line of two directions it may be on the far side.
        let at = self.editor.ends().1;
        let before = words.get(..at).and_then(|w| w.char_indices().next_back());
        let before = before.map_or(at, |(start, _)| start);
        let letter = self.editor.places(before..at);
        let caret = self.editor.caret_of(at).x;
        let from = letter.iter().map(|r| r.x).fold(caret, f64::min);
        let to = letter.iter().map(|r| r.x + r.width);
        let to = to.fold(caret + CARET, f64::max);
        let (least, most) = (left, (right - width).max(left));
        self.back = self
            .back
            .clamp(to - width, from.max(to - width))
            .clamp(least, most);
    }
}

/// The room that a caret needs, in points, whatever its system draws.
const CARET: f64 = 2.0;

/// A field that a person types in.
#[derive(Clone)]
pub struct Field<F> {
    words: String,
    change: F,
    asks: Asks,
    takes: Takes,
    disabled: bool,
    stop: Stop,
}

impl<F> core::fmt::Debug for Field<F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut out = f.debug_struct("Field");
        // A password is in no log.
        if self.takes != Takes::Password {
            out.field("words", &self.words);
        }
        out.field("asks", &self.asks).finish_non_exhaustive()
    }
}

/// What [`Field`] keeps.
pub struct FieldMemo {
    told: Rc<RefCell<String>>,
}

impl core::fmt::Debug for FieldMemo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FieldMemo").finish_non_exhaustive()
    }
}

/// A field with `words` in it. `change` is called with all of them after each
/// change, and puts them in the application's state. Where it puts something
/// else there, the field shows that.
///
/// It has no label and no edge: a component puts them around it.
pub fn field<S: 'static, F: Fn(&mut S, &str) + 'static>(
    words: impl Into<String>,
    change: F,
) -> Field<F> {
    Field {
        words: words.into(),
        change,
        asks: Asks {
            kind: Type::default(),
            entry: Entry::default(),
            dots: false,
            most: None,
            lines: NonZeroU32::MIN,
        },
        takes: Takes::Words,
        disabled: false,
        stop: Stop {
            text: true,
            ..Stop::default()
        },
    }
}

impl<F> Field<F> {
    /// What it takes, which says what keys a phone shows and what a screen
    /// reader calls it. A password is dots, unless it is shown.
    #[must_use]
    pub fn takes(mut self, takes: Takes) -> Self {
        self.takes = takes;
        let entry = &mut self.asks.entry;
        entry.keys = match takes {
            Takes::Words | Takes::Paragraphs | Takes::Password | Takes::Date | Takes::Time => {
                Keys::Words
            }
            Takes::Search => Keys::Search,
            Takes::Number => Keys::Number,
            Takes::Email => Keys::Email,
            Takes::Phone => Keys::Phone,
            Takes::Address => Keys::Address,
        };
        entry.returns = match takes {
            Takes::Search => Returns::Search,
            _ => entry.returns,
        };
        // Only sentences are corrected and begin with a capital.
        let sentences = matches!(takes, Takes::Words | Takes::Paragraphs);
        entry.corrects = sentences;
        entry.capitals = if sentences {
            Capitals::Sentences
        } else {
            Capitals::None
        };
        entry.secret = takes == Takes::Password;
        self.asks.dots = entry.secret;
        entry.paragraphs = takes == Takes::Paragraphs;
        self
    }

    /// What it is for, so that the system offers what it has kept.
    #[must_use]
    pub fn content(mut self, content: Content) -> Self {
        self.asks.entry.content = Some(content);
        let entry = &mut self.asks.entry;
        match content {
            Content::Name | Content::GivenName | Content::FamilyName | Content::City => {
                entry.capitals = Capitals::Words;
                entry.corrects = false;
            }
            Content::OneTimeCode => {
                entry.keys = Keys::Digits;
                entry.capitals = Capitals::None;
                entry.corrects = false;
            }
            Content::Username | Content::PostalCode | Content::Street => {
                entry.corrects = false;
                if content == Content::Username {
                    entry.capitals = Capitals::None;
                }
            }
            _ => {}
        }
        self
    }

    /// What the return key of a phone says.
    #[must_use]
    pub fn returns(mut self, returns: Returns) -> Self {
        self.asks.entry.returns = returns;
        self
    }

    /// Which letters are capitals without being asked for.
    #[must_use]
    pub fn capitals(mut self, capitals: Capitals) -> Self {
        self.asks.entry.capitals = capitals;
        self
    }

    /// Whether words are corrected and suggested.
    #[must_use]
    pub fn corrects(mut self, corrects: bool) -> Self {
        self.asks.entry.corrects = corrects;
        self
    }

    /// A password that the person asked to see. They can read it, copy it and have
    /// it read aloud, because they asked. It is still nobody else's: the system's
    /// keyboard sees dots and learns nothing, and it is in no log.
    #[must_use]
    pub fn shown(mut self, shown: bool) -> Self {
        if self.takes == Takes::Password {
            self.asks.dots = !shown;
        }
        self
    }

    /// It takes no more letters than this, as a person counts them.
    #[must_use]
    pub fn most(mut self, letters: usize) -> Self {
        self.asks.most = Some(letters);
        self
    }

    /// What it asks of a keyboard.
    #[must_use]
    pub fn entry(&self) -> Entry {
        self.asks.entry
    }

    /// It is at least this many lines tall. With more in it, it is taller.
    #[must_use]
    pub fn lines(mut self, least: NonZeroU32) -> Self {
        self.asks.lines = least;
        self
    }

    /// How its words are set.
    #[must_use]
    pub fn set(mut self, kind: Type) -> Self {
        self.asks.kind = kind;
        self
    }

    /// It can be read, selected and copied, and not changed.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.asks.entry.read_only = read_only;
        self
    }

    /// It can be seen and not used.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.stop.disabled = disabled;
        self.disabled = disabled;
        self
    }

    /// The focus comes to it before its neighbours.
    #[must_use]
    pub fn first(mut self, first: bool) -> Self {
        self.stop.first = first;
        self
    }

    /// It takes the focus whenever `times` is another number than it was, and
    /// not nought ([`PrismataForm::asks`]).
    ///
    /// [`PrismataForm::asks`]: crate::prismata_form::PrismataForm::asks
    #[must_use]
    pub fn asks(mut self, times: u32) -> Self {
        self.stop.asks = times;
        self
    }

    /// What it is called among what floats with it, or on the screen
    /// ([`OnPress::named`]).
    ///
    /// [`OnPress::named`]: crate::act::OnPress::named
    #[must_use]
    pub fn named(mut self, name: u64) -> Self {
        self.stop.name = Some(name);
        self
    }

    fn says(&self) -> Says {
        Says {
            // The adapters make dots of a password themselves, and this one was
            // asked for.
            is: Some(Is::Field(
                if self.takes == Takes::Password && !self.asks.dots {
                    Takes::Words
                } else {
                    self.takes
                },
            )),
            read_only: self.asks.entry.read_only,
            ..Says::default()
        }
    }

    fn kind(&self) -> Kind {
        Kind::Field(self.asks.kind, self.asks.lines)
    }
}

impl<S: 'static, F: Fn(&mut S, &str) + 'static> View<S> for Field<F> {
    type Memo = FieldMemo;

    fn build(&self, _: &S, cx: &mut BuildCx<'_>) -> (ElementId, FieldMemo) {
        let element = cx.insert(self.kind(), Vec::new());
        let told = Rc::new(RefCell::new(self.words.clone()));
        cx.keep_field(element, self.asks, &told);
        cx.set_stop(element, Some(self.stop));
        cx.set_says(element, self.says());
        (element, FieldMemo { told })
    }

    fn rebuild(
        &self,
        prev: &Self,
        _: &S,
        memo: &mut FieldMemo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self.asks != prev.asks {
            cx.set_field(element, self.kind(), self.asks);
        }
        if self.stop != prev.stop {
            cx.set_stop(element, Some(self.stop));
        }
        cx.set_says(element, self.says());
        if *memo.told.borrow() != self.words {
            memo.told.borrow_mut().clone_from(&self.words);
            cx.set_field_words(element, &self.words);
        }
        element
    }

    fn teardown(&self, _: &mut FieldMemo, cx: &mut BuildCx<'_>, element: ElementId) {
        cx.remove(element);
    }

    fn event(
        &self,
        memo: &mut FieldMemo,
        _: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        if event == ViewEvent::Typed {
            let words = memo.told.borrow().clone();
            (self.change)(state, &words);
            return EventOutcome::Handled;
        }
        EventOutcome::Ignored
    }
}

// ------------------------------------------------------------------ the tree

impl Tree {
    pub(crate) fn field(&self, id: ElementId) -> Option<&Kept> {
        self.fields.get(&id)
    }

    fn style_of(&self, id: ElementId, kind: Type) -> prismata_text::Style {
        self.theme(id).style(kind)
    }

    pub(crate) fn keep_field(&mut self, id: ElementId, asks: Asks, told: &Rc<RefCell<String>>) {
        let fonts = self.fonts();
        let style = self.style_of(id, asks.kind);
        let mut editor = Editor::new(&fonts, "", &style, 0.0).most(asks.most);
        if asks.entry.paragraphs {
            editor = editor.paragraphs(&fonts);
        }
        editor = editor.secret(&fonts, asks.entry.secret);
        editor.set_secret(&fonts, asks.dots);
        editor.set_words(&fonts, &told.borrow());
        let kept = Kept {
            editor,
            asks,
            told: Rc::clone(told),
            instead: None,
            back: 0.0,
        };
        self.fields.insert(id, kept);
    }

    /// The view asks for something else of the same field.
    pub(crate) fn set_field(&mut self, id: ElementId, kind: Kind, asks: Asks) {
        let fonts = self.fonts();
        let style = self.style_of(id, asks.kind);
        let Some(kept) = self.fields.get_mut(&id) else {
            return;
        };
        let was = std::mem::replace(&mut kept.asks, asks);
        let editor = &mut kept.editor;
        if was.most != asks.most {
            editor.set_most(asks.most);
        }
        if (was.dots, was.entry.secret) != (asks.dots, asks.entry.secret) {
            // Once it is a password, it is in no log.
            editor.set_secret(&fonts, asks.entry.secret || asks.dots);
            editor.set_secret(&fonts, asks.dots);
        }
        if was.entry.paragraphs != asks.entry.paragraphs {
            editor.set_paragraphs(&fonts, asks.entry.paragraphs);
        }
        if was.kind != asks.kind {
            editor.set_style(&fonts, &style);
        }
        self.set_kind(id, kind);
    }

    /// The application has other words than it was told.
    pub(crate) fn set_field_words(&mut self, id: ElementId, words: &str) {
        let fonts = self.fonts();
        let Some(kept) = self.fields.get_mut(&id) else {
            return;
        };
        if kept.editor.composing().is_some() {
            // Taking away what a keyboard has not finished would break it off.
            kept.instead = Some(words.to_owned());
            return;
        }
        kept.editor.set_words(&fonts, words);
        self.mark(id, tree::Change::ALL);
    }

    /// Sets the fields in other typefaces.
    pub(crate) fn set_fields_anew(&mut self) {
        let fonts = self.fonts();
        let ids: Vec<_> = self.fields.keys().copied().collect();
        for id in ids {
            let kind = self.fields.get(&id).map(|k| k.asks.kind);
            let style = self.style_of(id, kind.unwrap_or_default());
            if let Some(kept) = self.fields.get_mut(&id) {
                kept.editor.set_style(&fonts, &style);
            }
            self.mark(id, tree::Change::ALL);
        }
    }

    /// Sets the fields anew for the width they have and the theme they are in.
    pub(crate) fn fit_fields(&mut self) {
        let fonts = self.fonts();
        let ids: Vec<_> = self.fields.keys().copied().collect();
        for id in ids {
            let width = self.get(id).map_or_default(tree::Element::frame).width;
            let kind = self.fields.get(&id).map(|k| k.asks.kind);
            let style = self.style_of(id, kind.unwrap_or_default());
            if let Some(kept) = self.fields.get_mut(&id) {
                kept.editor.fit(&fonts, &style, width);
                kept.follow(width);
            }
        }
    }
}

// ------------------------------------------------------------------- changing

/// The change that a key means in a field, on the system that `feel` is of.
/// Nothing for a letter, and for a key that means something else.
#[must_use]
pub fn change_of(key: &KeyEvent, feel: Feel, paragraphs: bool) -> Option<Change> {
    let apple = matches!(feel, Feel::Mac | Feel::Ios);
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = key.with;
    // The key that makes a shortcut, and the one that goes by words.
    let (command, word) = if apple {
        (meta, alt)
    } else {
        (control, control)
    };
    let other = if apple { control } else { alt || meta };
    let go = |to| Some(Change::Go { to, extend: shift });
    if other {
        return None;
    }
    match key.key {
        Key::Left if apple && command => go(Go::LineStart),
        Key::Right if apple && command => go(Go::LineEnd),
        Key::Left if word => go(Go::WordLeft),
        Key::Right if word => go(Go::WordRight),
        Key::Left => go(Go::Left),
        Key::Right => go(Go::Right),
        Key::Up if apple && command => go(Go::Start),
        Key::Down if apple && command => go(Go::End),
        Key::Up if apple && word => go(Go::ParagraphStart),
        Key::Down if apple && word => go(Go::ParagraphEnd),
        // On a Mac they go to the ends of a single line. Elsewhere they are for
        // what is around it, as a list that it opens.
        Key::Up if (paragraphs || apple) && !command => go(Go::Up),
        Key::Down if (paragraphs || apple) && !command => go(Go::Down),
        // A Mac's scroll, and do not move the caret.
        Key::Home if !apple => go(if word { Go::Start } else { Go::LineStart }),
        Key::End if !apple => go(if word { Go::End } else { Go::LineEnd }),
        Key::Backspace if apple && command => Some(Change::Erase(Erase::LineBack)),
        Key::Backspace if word => Some(Change::Erase(Erase::WordBack)),
        Key::Backspace => Some(Change::Erase(Erase::Back)),
        Key::Delete if shift && !apple && !word => Some(Change::Cut),
        Key::Delete if apple && command => Some(Change::Erase(Erase::LineForward)),
        Key::Delete if word => Some(Change::Erase(Erase::WordForward)),
        Key::Delete => Some(Change::Erase(Erase::Forward)),
        Key::Enter if paragraphs && !command => Some(Change::Return),
        Key::Char(c) if command && !(apple && alt) => match c.to_ascii_lowercase() {
            'a' => Some(Change::SelectAll),
            'c' => Some(Change::Copy),
            'x' => Some(Change::Cut),
            'v' => Some(Change::Paste),
            'z' if shift => Some(Change::Redo),
            'z' => Some(Change::Undo),
            'y' if !apple => Some(Change::Redo),
            _ => None,
        },
        _ => None,
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// The typefaces that fields are set in. A host gives the ones it draws
    /// with; until then there is Manrope alone.
    pub fn set_fonts(&mut self, fonts: Rc<Fonts>) {
        self.tree.set_fonts(fonts);
    }

    /// The system's clipboard. Until a host gives one, words that are copied
    /// stay in the application.
    pub fn set_clipboard(&mut self, clipboard: Rc<dyn Clipboard>) {
        self.clipboard = clipboard;
    }

    /// The field that has the focus.
    pub(crate) fn typed_in(&self) -> Option<ElementId> {
        let at = self.focus()?;
        (self.tree.field(at).is_some() && !self.is_disabled(at)).then_some(at)
    }

    /// The words of a field, for what draws it: the lines, the caret and what is
    /// selected, and how far a line longer than its room is pushed back.
    pub fn editor(&self, field: ElementId) -> Option<(&Editor, f64)> {
        self.tree.field(field).map(|k| (&k.editor, k.back))
    }

    /// Does something to the words of the field that has the focus. Returns
    /// whether anything came of it.
    pub fn change(&mut self, change: Change) -> bool {
        self.typed_in()
            .is_some_and(|field| self.change_in(field, change))
    }

    pub(crate) fn change_in(&mut self, id: ElementId, change: Change) -> bool {
        let fonts = self.tree.fonts();
        let Some(kept) = self.tree.fields.get_mut(&id) else {
            return false;
        };
        let entry = kept.asks.entry;
        let editor = &mut kept.editor;
        let before = (editor.revision(), editor.ends(), editor.composing());
        let reads = matches!(
            change,
            Change::Select { .. } | Change::SelectAll | Change::Go { .. } | Change::Copy
        );
        if entry.read_only && !reads {
            return false;
        }
        let place =
            |e: &Editor, range: Range<usize>| e.from_utf16(range.start)..e.from_utf16(range.end);
        let mut did = false;
        match change {
            Change::Insert { words, over } => {
                if let Some(over) = over.map(|o| place(editor, o)) {
                    // What was composed is part of what is replaced, or is done.
                    editor.commit(&fonts);
                    editor.select(over.start, over.end);
                }
                if editor.composing().is_some() {
                    // What was composed is these words now.
                    let end = words.len();
                    editor.compose(&fonts, &words, Some(end..end));
                    editor.commit(&fonts);
                } else {
                    editor.insert(&fonts, &words);
                }
            }
            Change::Compose {
                words,
                selected,
                over,
            } => {
                let over = over.map(|o| place(editor, o));
                compose(editor, &fonts, &words, selected, over);
            }
            Change::ComposeAgain(range) => match place(editor, range) {
                range if range.is_empty() => editor.commit(&fonts),
                range => editor.compose_again(&fonts, range),
            },
            Change::Finish => editor.commit(&fonts),
            Change::Select { anchor, focus } => {
                let (anchor, focus) = (editor.from_utf16(anchor), editor.from_utf16(focus));
                editor.select(anchor, focus);
            }
            Change::SelectAll => editor.select_all(),
            Change::Go { to, extend } => {
                editor.commit(&fonts);
                editor.go(to, extend);
                // At the end of the words the key was still the field's.
                did = true;
            }
            Change::Erase(erase) => {
                editor.erase(&fonts, erase);
                did = true;
            }
            Change::EraseAround { before, after } => {
                let whole = editor.composing().unwrap_or_else(|| editor.selected());
                let (from, to) = (editor.to_utf16(whole.start), editor.to_utf16(whole.end));
                let after = place(editor, to..to.saturating_add(after));
                editor.replace(&fonts, after, "");
                let before = place(editor, from.saturating_sub(before)..from);
                editor.replace(&fonts, before, "");
            }
            Change::Undo => did = editor.undo(&fonts),
            Change::Redo => did = editor.redo(&fonts),
            Change::Copy | Change::Cut => {
                let copied = editor.copied().filter(|w| !w.is_empty());
                if let Some(words) = copied {
                    self.clipboard.put(words);
                    did = true;
                    if change == Change::Cut {
                        editor.erase(&fonts, Erase::Back);
                    }
                }
            }
            Change::Paste => {
                if let Some(words) = self.clipboard.words() {
                    editor.commit(&fonts);
                    editor.insert(&fonts, &words);
                }
            }
            Change::Return if entry.paragraphs => editor.insert(&fonts, "\n"),
            Change::Return => {
                editor.commit(&fonts);
                self.changed_in(id, before.0, true);
                return self.send(id, ViewEvent::Submit) == EventOutcome::Handled;
            }
            _ => {}
        }
        let after = (editor.revision(), editor.ends(), editor.composing());
        let moved = before != after;
        if moved {
            self.changed_in(id, before.0, true);
        }
        did || moved
    }

    /// What follows from another state of a field: it is drawn and read anew,
    /// the caret is in view, and the application has the words.
    fn changed_in(&mut self, id: ElementId, before: u64, follow: bool) {
        let width = self.tree.get(id).map_or_default(tree::Element::frame).width;
        let Some(kept) = self.tree.fields.get_mut(&id) else {
            return;
        };
        kept.follow(width);
        let paragraphs = kept.asks.entry.paragraphs;
        let typed = kept.editor.revision() != before;
        if typed {
            kept.editor.words().clone_into(&mut kept.told.borrow_mut());
        }
        // It is put back where something is still composed.
        let instead = kept.instead.take();
        let seen = tree::Change::PAINT.and(tree::Change::ACCESS);
        self.tree.mark(id, seen);
        if typed && paragraphs {
            self.tree.mark(id, tree::Change::LAYOUT);
        }
        if typed {
            let _ = self.send(id, ViewEvent::Typed);
        } else if let Some(instead) = instead {
            self.tree.set_field_words(id, &instead);
        }
        if follow {
            self.follow_caret(id);
        }
    }

    /// Scrolls whatever a field is in, so that its caret is seen.
    fn follow_caret(&mut self, id: ElementId) {
        let at = self.tree.in_window(id);
        if let Some(kept) = self.tree.field(id) {
            let caret = kept.caret(kept.editor.ends().1);
            let place = crate::layout::Frame {
                x: at.x + caret.x,
                y: at.y + caret.y,
                width: CARET,
                height: caret.height,
            };
            self.bring_place(id, place);
        }
    }

    /// Finishes what is composed in a field that no longer has the focus.
    pub(crate) fn leave_field(&mut self, id: ElementId) {
        let _ = self.change_in(id, Change::Finish);
    }

    /// Presses at a point of the window, in a field.
    pub(crate) fn press_in(&mut self, id: ElementId, point: (f64, f64), unit: Unit, extend: bool) {
        self.point_in(id, point, |editor, at| {
            if extend {
                editor.press_extending(at);
            } else {
                editor.press(at, unit);
            }
        });
    }

    /// Goes on selecting from there.
    pub(crate) fn drag_in(&mut self, id: ElementId, point: (f64, f64)) {
        self.point_in(id, point, Editor::drag);
    }

    fn point_in(
        &mut self,
        id: ElementId,
        point: (f64, f64),
        does: impl FnOnce(&mut Editor, (f64, f64)),
    ) {
        let _ = self.change_in(id, Change::Finish);
        let f = self.tree.in_window(id);
        let Some(kept) = self.tree.fields.get_mut(&id) else {
            return;
        };
        let at = (point.0 - f.x + kept.back, point.1 - f.y);
        let before = (kept.editor.revision(), kept.editor.ends());
        does(&mut kept.editor, at);
        if before.1 != kept.editor.ends() {
            self.changed_in(id, before.0, true);
        }
    }

    /// Selects as assistive technology asks, by what it was told of the lines.
    pub(crate) fn select_as_told(&mut self, id: ElementId, selection: &TextSelection) -> bool {
        let Some(kept) = self.tree.fields.get_mut(&id) else {
            return false;
        };
        let place = |position| access::place_in(id, &kept.editor, position);
        let ends = place(selection.anchor).zip(place(selection.focus));
        let Some((anchor, focus)) = ends else {
            return false;
        };
        let before = kept.editor.revision();
        kept.editor.select_shown(anchor, focus);
        self.changed_in(id, before, true);
        true
    }
}

/// Shows words that are not finished, in place of `over` where that is said.
fn compose(
    editor: &mut Editor,
    fonts: &Fonts,
    words: &str,
    selected: Option<Range<usize>>,
    over: Option<Range<usize>>,
) {
    if let Some(over) = over
        && editor.composing() != Some(over.clone())
    {
        editor.commit(fonts);
        editor.select(over.start, over.end);
    }
    let selected = selected.map(|s| utf16(words, s.start)..utf16(words, s.end));
    editor.compose(fonts, words, selected);
}

/// A place in words that a system counted in UTF-16, in bytes.
fn utf16(words: &str, at: usize) -> usize {
    let mut count = 0_usize;
    for (byte, c) in words.char_indices() {
        if count.saturating_add(c.len_utf16()) > at {
            return byte;
        }
        count = count.saturating_add(c.len_utf16());
    }
    words.len()
}

// ------------------------------------------------------- what a keyboard sees

/// A root that a host and a system's keyboard both hold.
///
/// The system may ask while the library is at work, as when a callback of the
/// application's opens a panel. There is no answer then.
#[derive(Debug)]
pub struct Shared<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(pub Rc<RefCell<Root<S, V, F>>>);

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Clone for Shared<S, V, F> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Shared<S, V, F> {
    /// Shares a root.
    pub fn new(root: Root<S, V, F>) -> Self {
        Self(Rc::new(RefCell::new(root)))
    }

    /// The field that has the focus, and where it stands.
    fn kept<R>(&self, read: impl FnOnce(&Kept, crate::layout::Frame, u64) -> R) -> Option<R> {
        let root = self.0.try_borrow().ok()?;
        let id = root.typed_in()?;
        let kept = root.tree.field(id)?;
        Some(read(kept, root.tree.in_window(id), id.to_bits()))
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Typing for Shared<S, V, F> {
    fn entry(&self) -> Option<Entry> {
        self.kept(|kept, _, _| kept.asks.entry)
    }

    fn standing(&self) -> Option<Standing> {
        self.kept(|kept, _, field| {
            let e = &kept.editor;
            let (anchor, focus) = e.ends();
            Standing {
                field,
                revision: e.revision(),
                length: e.to_utf16(e.words().len()),
                anchor: e.to_utf16(anchor),
                focus: e.to_utf16(focus),
                composing: e
                    .composing()
                    .map(|r| e.to_utf16(r.start)..e.to_utf16(r.end)),
            }
        })
    }

    fn words(&self, range: Range<usize>) -> String {
        let words = self.kept(|kept, _, _| {
            let e = &kept.editor;
            let range = e.from_utf16(range.start)..e.from_utf16(range.end);
            let words = e.words().get(range).unwrap_or_default();
            if kept.asks.entry.secret {
                // As long as they are, or what the system counts would be wrong.
                let dots = words.encode_utf16().count();
                "•".repeat(dots)
            } else {
                words.to_owned()
            }
        });
        words.unwrap_or_default()
    }

    fn change(&self, change: Change) -> bool {
        let Ok(mut root) = self.0.try_borrow_mut() else {
            return false;
        };
        root.change(change)
    }

    fn places(&self, range: Range<usize>) -> Vec<Rect> {
        let places = self.kept(|kept, at, _| {
            let e = &kept.editor;
            let range = e.from_utf16(range.start)..e.from_utf16(range.end);
            let places = e.places(range).into_iter();
            let seen = places.map(|r| Rect {
                x: r.x - kept.back + at.x,
                y: r.y + at.y,
                ..r
            });
            seen.collect()
        });
        places.unwrap_or_default()
    }

    fn caret(&self, place: usize) -> Option<Rect> {
        self.kept(|kept, at, _| {
            let caret = kept.caret(kept.editor.from_utf16(place));
            Rect {
                x: caret.x + at.x,
                y: caret.y + at.y,
                ..caret
            }
        })
    }

    fn nearest(&self, (x, y): (f64, f64)) -> Option<usize> {
        self.kept(|kept, at, _| {
            let e = &kept.editor;
            e.to_utf16(e.at((x - at.x + kept.back, y - at.y)))
        })
    }

    fn word(&self, at: usize) -> Range<usize> {
        let word = self.kept(|kept, _, _| {
            let e = &kept.editor;
            let word = e.word(e.from_utf16(at));
            e.to_utf16(word.start)..e.to_utf16(word.end)
        });
        word.unwrap_or_default()
    }

    fn after(&self, at: usize, go: Go) -> usize {
        let after = self.kept(|kept, _, _| {
            let e = &kept.editor;
            e.to_utf16(e.after(e.from_utf16(at), go))
        });
        after.unwrap_or(at)
    }

    fn field(&self) -> Option<Rect> {
        self.kept(|_, at, _| Rect {
            x: at.x,
            y: at.y,
            width: at.width,
            height: at.height,
        })
    }
}
