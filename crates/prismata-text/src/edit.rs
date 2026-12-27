//! Text that a person selects, types and changes (design 08 §4 and §5).
//!
//! An [`Editor`] holds the words, what is selected and what is being composed.
//! It takes no input itself: a host turns keys, fingers and what the system's
//! keyboard says into calls of it (F-11), and a component draws what it says
//! of the caret and the selection.
//!
//! The caret moves as the letters are seen, and what is selected is a stretch
//! of the words as they are read. In a line of Arabic and English the two are
//! not the same.
//!
//! Places in the words are in bytes. The systems count in UTF-16, and
//! [`Editor::to_utf16`] and [`Editor::from_utf16`] change one into the other.

use std::ops::Range;
use std::rc::Rc;

use icu_segmenter::GraphemeClusterSegmenter;
use parley::editing::{Cursor, Selection};
use parley::layout::{Affinity, Cluster};

use crate::block::{Block, Rect, Room};
use crate::fonts::Fonts;
use crate::style::{Style, Wrap};

/// What stands for each letter of a password.
const DOT: char = '•';

/// How many changes can be undone.
const REMEMBERED: usize = 200;

/// How far a caret goes, or how much is erased.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Go {
    /// One letter, as a person counts them, to the left.
    Left,
    /// One to the right.
    Right,
    /// A word to the left.
    WordLeft,
    /// A word to the right.
    WordRight,
    /// The line above, as far across as the caret was before the first of
    /// these.
    Up,
    /// The line below.
    Down,
    /// Where the line begins.
    LineStart,
    /// Where it ends.
    LineEnd,
    /// Where the paragraph begins.
    ParagraphStart,
    /// Where it ends.
    ParagraphEnd,
    /// Before everything.
    Start,
    /// After everything.
    End,
}

/// What is erased where nothing is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Erase {
    /// What was typed last before the caret: an accent by itself, and an emoji
    /// or a line's end as a whole.
    Back,
    /// The letter after the caret.
    Forward,
    /// Back to where a word begins.
    WordBack,
    /// On to where the next begins.
    WordForward,
    /// Back to where the line begins.
    LineBack,
    /// On to where it ends.
    LineForward,
}

/// How much is selected at once: by one, two and three clicks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Nothing: the caret goes there.
    Letter,
    /// The word there.
    Word,
    /// The paragraph.
    Paragraph,
}

/// One change, both ways.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    at: usize,
    removed: String,
    added: String,
    /// What was selected before it: the end that stays, then the end that
    /// moves.
    before: (usize, usize),
}

/// Words that the system's keyboard has not finished with.
#[derive(Debug, Clone, PartialEq)]
struct Composing {
    range: Range<usize>,
    /// What they replaced, for undoing.
    removed: String,
    before: (usize, usize),
}

/// A letter where it is seen.
struct Seen {
    text: Range<usize>,
    left: f64,
    right: f64,
    /// It is read from the right.
    from_right: bool,
}

/// What kind of change came last, so that letters typed one after the other
/// are undone together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    Typed,
    Erased,
    Other,
}

/// Letters that stand one after the other on one line and are read one way: what
/// assistive technology reads at once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stretch {
    /// Which line they are on, from the top.
    pub line: usize,
    /// Where they begin in what is shown, in bytes.
    pub start: usize,
    /// What they are. Those of a password are dots.
    pub words: String,
    /// How long each letter is, in bytes.
    pub lengths: Vec<u8>,
    /// Where each stands, from the edge that they are read from.
    pub places: Vec<f32>,
    /// How wide each is.
    pub widths: Vec<f32>,
    /// Which of them begin a word.
    pub begins: Vec<u8>,
    /// They are read from the right.
    pub from_right: bool,
    /// Where all of them stand, from the block's top left.
    pub place: Rect,
}

/// The most letters in one [`Stretch`]: they are counted in a byte.
const STRETCH: usize = 200;

/// Text that a person changes.
#[derive(Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that a field is or is not"
)]
pub struct Editor {
    words: String,
    /// In what is shown, which for a password is dots.
    selection: Selection,
    /// How far across the caret was before it went up or down.
    column: Option<f64>,
    /// How much a press selected at once, and a drag goes on by.
    unit: Unit,
    /// What that press selected, in what is shown.
    pressed: Range<usize>,
    composing: Option<Composing>,
    hides_caret: bool,
    style: Style,
    width: f64,
    secret: bool,
    /// It was dots at some time, and is in no log even while it can be read.
    private: bool,
    paragraphs: bool,
    most: Option<usize>,
    past_spaces: bool,
    block: Rc<Block>,
    past: Vec<Change>,
    future: Vec<Change>,
    last: Last,
    revision: u64,
}

impl core::fmt::Debug for Editor {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut out = f.debug_struct("Editor");
        // A password is in no log.
        if !self.private {
            out.field("words", &self.words);
        }
        out.field("selected", &self.selected())
            .field("composing", &self.composing())
            .finish_non_exhaustive()
    }
}

/// Where each letter begins, as a person counts them, and the end.
fn letters(words: &str) -> Vec<usize> {
    if words.is_empty() {
        return vec![0];
    }
    GraphemeClusterSegmenter::new().segment_str(words).collect()
}

/// The nearest place at or before `at` that is between two characters.
fn whole(words: &str, at: usize) -> usize {
    let mut at = at.min(words.len());
    while !words.is_char_boundary(at) {
        at = at.saturating_sub(1);
    }
    at
}

/// How much of the letters from `at` can be taken without going past `most`
/// bytes or into the middle of a character.
fn whole_before(words: &str, from: usize, at: usize, most: usize) -> usize {
    let at = at.max(from);
    let end = whole(words, at.saturating_add(most));
    end.saturating_sub(at)
}

/// As much of `added` as there is room for in place of `range` of `words`, where
/// there may be no more than `most` letters.
fn fitting(most: Option<usize>, words: &str, range: &Range<usize>, added: &str) -> String {
    let Some(most) = most else {
        return added.to_owned();
    };
    let with = |added: &str| {
        let mut all = words.to_owned();
        all.replace_range(range.clone(), added);
        letters(&all).len().saturating_sub(1)
    };
    // Words that were too many already may be changed and not added to.
    let most = most.max(with(""));
    let part = |at: usize| added.get(..at).unwrap_or_default();
    let places = letters(added);
    let fits = places.iter().rev().find(|at| with(part(**at)) <= most);
    part(fits.copied().unwrap_or(0)).to_owned()
}

/// Whether a letter of several characters is one thing to a person: an emoji
/// of several parts, a flag, or a line's end.
fn is_one_thing(letter: &str) -> bool {
    letter.chars().any(|c| {
        matches!(c, '\n' | '\u{200d}' | '\u{fe0f}' | '\u{20e3}'
            // Flags, the colours of skin, and the flags of regions.
            | '\u{1f1e6}'..='\u{1f1ff}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
    })
}

impl Editor {
    /// One line of `words` in `style`, `width` points wide. The caret is after
    /// them.
    #[must_use]
    pub fn new(fonts: &Fonts, words: &str, style: &Style, width: f64) -> Self {
        let mut editor = Self {
            words: String::new(),
            selection: Selection::default(),
            column: None,
            unit: Unit::Letter,
            pressed: 0..0,
            composing: None,
            hides_caret: false,
            style: style.clone(),
            width,
            secret: false,
            private: false,
            paragraphs: false,
            most: None,
            past_spaces: cfg!(windows),
            block: Rc::new(fonts.block("", style, Room::Widest)),
            past: Vec::new(),
            future: Vec::new(),
            last: Last::Other,
            revision: 0,
        };
        editor.set_style(fonts, style);
        editor.set_words(fonts, words);
        editor
    }

    /// It holds as many lines as are typed, and words go on to the next where
    /// one is full.
    #[must_use]
    pub fn paragraphs(mut self, fonts: &Fonts) -> Self {
        self.paragraphs = true;
        let style = self.style.clone();
        self.set_style(fonts, &style);
        self
    }

    /// It is a password: each letter is a dot, nothing of it can be copied, and
    /// no change of it is remembered.
    #[must_use]
    pub fn secret(mut self, fonts: &Fonts, secret: bool) -> Self {
        self.set_secret(fonts, secret);
        self
    }

    /// It takes no more letters than this, as a person counts them. What does
    /// not fit is not put in. Letters that are being composed may be more until
    /// they are finished.
    #[must_use]
    pub fn most(mut self, letters: Option<usize>) -> Self {
        self.most = letters;
        self
    }

    /// How many letters it takes from now on. Those that are there stay.
    pub fn set_most(&mut self, letters: Option<usize>) {
        self.most = letters;
    }

    /// Whether it holds as many lines as are typed. The words of several become
    /// one line where it does not.
    pub fn set_paragraphs(&mut self, fonts: &Fonts, paragraphs: bool) {
        if self.paragraphs == paragraphs {
            return;
        }
        self.paragraphs = paragraphs;
        let (style, words) = (self.style.clone(), self.words.clone());
        self.set_style(fonts, &style);
        self.set_words(fonts, &words);
    }

    /// Whether a word to the right ends at the next word's beginning, as on
    /// Windows, or at this one's end, as elsewhere.
    #[must_use]
    pub fn past_spaces(mut self, past: bool) -> Self {
        self.past_spaces = past;
        self
    }

    /// The words, with any that are being composed.
    #[must_use]
    pub fn words(&self) -> &str {
        &self.words
    }

    /// A number that is another after every change of the words.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The words set in lines, as they are shown.
    #[must_use]
    pub fn block(&self) -> &Block {
        &self.block
    }

    // --- What is shown, and what is meant ---

    fn set(&mut self, fonts: &Fonts) {
        let dots;
        let shown = if self.secret {
            dots = letters(&self.words)
                .iter()
                .skip(1)
                .map(|_| DOT)
                .collect::<String>();
            &dots
        } else {
            &self.words
        };
        self.block = Rc::new(fonts.passing(shown, &self.style, Room::Within(self.width)));
    }

    /// A place in the words, as a place in what is shown.
    fn to_shown(&self, at: usize) -> usize {
        if !self.secret {
            return at;
        }
        letters(&self.words)
            .partition_point(|start| *start < at)
            .saturating_mul(DOT.len_utf8())
    }

    /// A place in what is shown, as a place in the words.
    fn to_words(&self, at: usize) -> usize {
        if !self.secret {
            return at;
        }
        let dots = at.checked_div(DOT.len_utf8()).unwrap_or(0);
        let places = letters(&self.words);
        places.get(dots).copied().unwrap_or(self.words.len())
    }

    fn cursor(&self, at: usize, affinity: Affinity) -> Cursor {
        let at = self.to_shown(whole(&self.words, at));
        Cursor::from_byte_index(self.block.layout(), at, affinity)
    }

    /// Selects from `anchor` to `focus`, which is where the caret is.
    fn put(&mut self, anchor: usize, focus: usize) {
        self.column = None;
        // After a line's end the caret is on the next line, and after any
        // other letter it is beside that letter.
        self.selection = Selection::new(
            self.cursor(anchor, Affinity::Downstream),
            self.cursor(focus, Affinity::Downstream),
        );
    }

    // --- What is selected ---

    /// The end of the selection that stays, and the end that moves, which is
    /// where the caret is.
    #[must_use]
    pub fn ends(&self) -> (usize, usize) {
        (
            self.to_words(self.selection.anchor().index()),
            self.to_words(self.selection.focus().index()),
        )
    }

    /// The stretch of the words that is selected. It is empty where there is
    /// only a caret.
    #[must_use]
    pub fn selected(&self) -> Range<usize> {
        let (anchor, focus) = self.ends();
        anchor.min(focus)..anchor.max(focus)
    }

    /// What copying takes: nothing of a password.
    #[must_use]
    pub fn copied(&self) -> Option<&str> {
        let range = self.selected();
        (!self.secret && !range.is_empty())
            .then(|| self.words.get(range))
            .flatten()
    }

    /// Selects from `anchor` to `focus`.
    pub fn select(&mut self, anchor: usize, focus: usize) {
        self.last = Last::Other;
        self.put(anchor, focus);
    }

    /// Selects everything.
    pub fn select_all(&mut self) {
        self.select(0, self.words.len());
    }

    /// Moves the caret. `extend` keeps what was selected and changes its end.
    ///
    /// Left and right are as the letters are seen. From a line's edge they go
    /// on as the words are read, so that one key goes through all of them.
    pub fn go(&mut self, step: Go, extend: bool) {
        self.last = Last::Other;
        // The ends of the words of a password are nobody's to see.
        let step = match step {
            Go::WordLeft if self.secret => Go::LineStart,
            Go::WordRight if self.secret => Go::LineEnd,
            step => step,
        };
        if let Go::Up | Go::Down = step {
            self.go_line(step == Go::Up, extend);
            return;
        }
        self.column = None;
        let now = self.selection.focus();
        let layout = self.block.layout();
        let at = |index, affinity| Cursor::from_byte_index(layout, index, affinity);
        let shown = self.block.shown();
        let focus = match step {
            Go::Left | Go::Right if !extend && !self.selection.is_collapsed() => {
                // To that edge of what was selected.
                let range = self.selection.text_range();
                if (step == Go::Right) == layout.is_rtl() {
                    at(range.start, Affinity::Downstream)
                } else {
                    at(range.end, Affinity::Upstream)
                }
            }
            Go::Left | Go::Right => self.beside(now, step == Go::Right),
            Go::WordLeft | Go::WordRight => self.word_beside(now, step == Go::WordRight),
            Go::LineStart => {
                let line = layout.get(self.line_of(now));
                let start = line.map_or(0, |l| l.text_range().start);
                at(start, Affinity::Downstream)
            }
            Go::LineEnd => self.line_end(self.line_of(now)),
            Go::ParagraphStart => {
                let before = shown.get(..now.index()).unwrap_or_default();
                let start = before.rfind('\n').map_or(0, |i| i.saturating_add(1));
                at(start, Affinity::Downstream)
            }
            Go::ParagraphEnd => {
                let after = shown.get(now.index()..).unwrap_or_default();
                let end = after.find('\n').unwrap_or(after.len());
                at(now.index().saturating_add(end), Affinity::Downstream)
            }
            Go::Start => at(0, Affinity::Downstream),
            // Up and down went above.
            Go::End | Go::Up | Go::Down => at(shown.len(), Affinity::Upstream),
        };
        self.focus(focus, extend);
    }

    fn focus(&mut self, focus: Cursor, extend: bool) {
        self.selection = if extend {
            self.selection.extend(focus)
        } else {
            focus.into()
        };
    }

    /// The end of a line, before the return where it has one.
    fn line_end(&self, line: usize) -> Cursor {
        let layout = self.block.layout();
        let text = layout.get(line).map_or(0..0, |l| l.text_range());
        let end = text.end;
        // An empty last line has no return: the one before it is the line
        // above's.
        match self
            .block
            .shown()
            .get(text)
            .unwrap_or_default()
            .strip_suffix('\n')
        {
            Some(_) => Cursor::from_byte_index(layout, end.saturating_sub(1), Affinity::Downstream),
            None => Cursor::from_byte_index(layout, end, Affinity::Upstream),
        }
    }

    /// The line a caret is on. Where one line goes on to the next, the two are
    /// one place in the words, and which it is on is the caret's own.
    fn line_of(&self, cursor: Cursor) -> usize {
        let index = cursor.index();
        let shown = self.block.shown();
        let is_after = cursor.affinity() == Affinity::Upstream
            && index > 0
            && !shown.get(..index).is_some_and(|s| s.ends_with('\n'));
        let layout = self.block.layout();
        let past = layout.lines().take_while(|l| {
            let end = l.text_range().end;
            if is_after { end < index } else { end <= index }
        });
        past.count().min(layout.len().saturating_sub(1))
    }

    /// The letters of a line from left to right, without the return.
    fn seen(&self, line: usize) -> Vec<Seen> {
        let Some(line) = self.block.layout().get(line) else {
            return Vec::new();
        };
        let mut x = f64::from(line.metrics().offset);
        let mut all = Vec::new();
        for run in line.runs() {
            for cluster in run.visual_clusters() {
                let left = x;
                x += f64::from(cluster.advance());
                if !cluster.is_hard_line_break() {
                    all.push(Seen {
                        text: cluster.text_range(),
                        left,
                        right: x,
                        from_right: cluster.is_rtl(),
                    });
                }
            }
        }
        all
    }

    /// How many letters of its line a caret has to its left, and how far
    /// across it is. It is beside the letter it belongs to.
    fn between(&self, cursor: Cursor, line: usize, seen: &[Seen]) -> (usize, f64) {
        let index = cursor.index();
        // At the start of the letter that is read next, or the end of the one
        // that was read before.
        let next = seen.iter().enumerate().find(|(_, l)| l.text.start == index);
        let next = next.map(|(at, l)| (at, l, l.from_right));
        let last = seen.iter().enumerate().find(|(_, l)| l.text.end == index);
        let last = last.map(|(at, l)| (at, l, !l.from_right));
        let beside = match cursor.affinity() {
            Affinity::Downstream => next.or(last),
            Affinity::Upstream => last.or(next),
        };
        match beside {
            Some((at, letter, true)) => (at.saturating_add(1), letter.right),
            Some((at, letter, false)) => (at, letter.left),
            // With no letter on it, a line begins where lines begin.
            None => {
                let line = self.block.layout().get(line);
                (0, line.map_or(0.0, |l| f64::from(l.metrics().offset)))
            }
        }
    }

    /// The place one letter to the left or right.
    fn beside(&self, now: Cursor, right: bool) -> Cursor {
        let layout = self.block.layout();
        let line = self.line_of(now);
        let seen = self.seen(line);
        let between = self.between(now, line, &seen).0;
        let passed = if right {
            Some(between)
        } else {
            between.checked_sub(1)
        };
        if let Some(letter) = passed.and_then(|at| seen.get(at)) {
            return self.beside_letter(letter, right);
        }
        // It was at the edge of its line.
        if right == layout.is_rtl() {
            line.checked_sub(1).map_or(now, |line| self.line_end(line))
        } else {
            let line = line.checked_add(1).and_then(|line| layout.get(line));
            line.map_or(now, |line| {
                Cursor::from_byte_index(layout, line.text_range().start, Affinity::Downstream)
            })
        }
    }

    /// The place after the word to the left or right.
    fn word_beside(&self, now: Cursor, right: bool) -> Cursor {
        let shown = self.block.shown();
        let is_edge = |at: usize| {
            at == 0
                || Cluster::from_byte_index(self.block.layout(), at)
                    .is_none_or(|c| c.is_word_boundary())
        };
        let passed = |a: Cursor, b: Cursor| {
            let range = a.index().min(b.index())..a.index().max(b.index());
            shown.get(range).unwrap_or_default().trim()
        };
        let mut at = now;
        loop {
            let next = self.beside(at, right);
            if next == at {
                return at;
            }
            let is_letter = !passed(at, next).is_empty();
            at = next;
            if is_letter && is_edge(at.index()) {
                break;
            }
        }
        loop {
            if !(right && self.past_spaces) {
                break;
            }
            let next = self.beside(at, right);
            if next == at || !passed(at, next).is_empty() {
                break;
            }
            at = next;
        }
        at
    }

    /// Goes a line up or down, to the same column. From the first line it goes
    /// to its start, and from the last to its end.
    fn go_line(&mut self, up: bool, extend: bool) {
        let layout = self.block.layout();
        let caret = self.caret_at(self.selection.focus());
        let column = self.column.unwrap_or(caret.x);
        let from = self.line_of(self.selection.focus());
        let to = if up {
            from.checked_sub(1)
        } else {
            from.checked_add(1)
        };
        let Some(line) = to.and_then(|to| layout.get(to)) else {
            self.go(if up { Go::LineStart } else { Go::LineEnd }, extend);
            return;
        };
        let m = line.metrics();
        let down = f64::from(f32::midpoint(m.block_min_coord, m.block_max_coord));
        let focus = self.nearest((column, down));
        self.focus(focus, extend);
        self.column = Some(column);
    }

    /// The line that is `down` from the top. Above them all it is the first,
    /// and below the last.
    fn line_at(&self, down: f64) -> usize {
        let lines = self.block.layout().lines();
        let above = lines
            .take_while(|l| f64::from(l.metrics().block_max_coord) <= down)
            .count();
        above.min(self.block.layout().len().saturating_sub(1))
    }

    /// The place nearest to a point, on the line that the point is on.
    fn nearest(&self, at: (f64, f64)) -> Cursor {
        let layout = self.block.layout();
        let line = self.line_at(at.1);
        let seen = self.seen(line);
        let Some(letter) = seen.iter().find(|l| at.0 < l.right).or(seen.last()) else {
            let start = layout.get(line).map_or(0, |l| l.text_range().start);
            return Cursor::from_byte_index(layout, start, Affinity::Downstream);
        };
        let right = at.0 >= f64::midpoint(letter.left, letter.right);
        self.beside_letter(letter, right)
    }

    /// The place on one side of a letter. The caret belongs to that letter.
    fn beside_letter(&self, letter: &Seen, right: bool) -> Cursor {
        let layout = self.block.layout();
        if right == letter.from_right {
            Cursor::from_byte_index(layout, letter.text.start, Affinity::Downstream)
        } else {
            Cursor::from_byte_index(layout, letter.text.end, Affinity::Upstream)
        }
    }

    /// Presses at a place. A host finishes what is being composed first
    /// ([`commit`](Self::commit)). The place is in points
    /// from the block's top left. `unit` is how much is selected at once, and [`drag`](Self::drag) goes on by as much.
    pub fn press(&mut self, at: (f64, f64), unit: Unit) {
        self.last = Last::Other;
        self.column = None;
        // All of a password is one word.
        self.unit = match unit {
            Unit::Word if self.secret => Unit::Paragraph,
            unit => unit,
        };
        if self.unit == Unit::Letter {
            self.selection = self.nearest(at).into();
            return;
        }
        self.pressed = self.around(at);
        self.span(self.pressed.start, self.pressed.end);
    }

    /// Selects from `anchor` to `focus` in what is shown.
    fn span(&mut self, anchor: usize, focus: usize) {
        let layout = self.block.layout();
        self.selection = Selection::new(
            Cursor::from_byte_index(layout, anchor, Affinity::Downstream),
            Cursor::from_byte_index(layout, focus, Affinity::Upstream),
        );
    }

    /// The word or paragraph that a point is in, in what is shown.
    fn around(&self, at: (f64, f64)) -> Range<usize> {
        let shown = self.block.shown();
        let line = self.line_at(at.1);
        let seen = self.seen(line);
        let index = seen
            .iter()
            .find(|l| at.0 < l.right)
            .or(seen.last())
            .map(|l| l.text.start)
            // Between two paragraphs there is only the return.
            .or_else(|| Some(self.block.layout().get(line)?.text_range().start))
            .unwrap_or(0);
        if self.unit == Unit::Word {
            return self.word(index);
        }
        let (before, after) = shown.split_at(whole(shown, index));
        let start = before.rfind('\n').map_or(0, |i| i.saturating_add(1));
        let end = after
            .find('\n')
            .map_or(after.len(), |i| i.saturating_add(1));
        start..before.len().saturating_add(end)
    }

    /// Goes on selecting from where [`press`](Self::press) began.
    pub fn drag(&mut self, at: (f64, f64)) {
        self.last = Last::Other;
        self.column = None;
        if self.unit == Unit::Letter {
            self.selection = self.selection.extend(self.nearest(at));
            return;
        }
        // All of what was pressed stays, whichever way it goes.
        let (from, to) = (self.pressed.clone(), self.around(at));
        if to.start < from.start {
            self.span(from.end, to.start);
        } else {
            self.span(from.start, to.end);
        }
    }

    /// Presses with Shift: what was selected now ends here.
    pub fn press_extending(&mut self, at: (f64, f64)) {
        self.unit = Unit::Letter;
        self.drag(at);
    }

    /// The place in the words that is nearest to a point.
    #[must_use]
    pub fn at(&self, point: (f64, f64)) -> usize {
        self.to_words(self.nearest(point).index())
    }

    /// The word that a place is in, or the space between two. A password is
    /// one word.
    #[must_use]
    pub fn word(&self, at: usize) -> Range<usize> {
        if self.secret {
            return 0..self.words.len();
        }
        let layout = self.block.layout();
        let last = self.words.len().saturating_sub(1);
        let Some(here) = Cluster::from_byte_index(layout, whole(&self.words, at.min(last))) else {
            return 0..0;
        };
        let mut from = here;
        while !from.is_word_boundary() {
            let Some(before) = from.previous_logical() else {
                break;
            };
            from = before;
        }
        let to = here
            .next_logical_word()
            .map_or(self.words.len(), |next| next.text_range().start);
        from.text_range().start..to
    }

    // --- Where it is seen ---

    /// Where the caret stands. It has no width: how wide it is and whether it
    /// blinks is the system's. There is none while the keyboard hides it.
    #[must_use]
    pub fn caret(&self) -> Option<Rect> {
        (!self.hides_caret).then(|| self.caret_at(self.selection.focus()))
    }

    /// Beside the letter that the caret belongs to, on that letter's own line.
    fn caret_at(&self, cursor: Cursor) -> Rect {
        let layout = self.block.layout();
        let line = self.line_of(cursor);
        let (_, x) = self.between(cursor, line, &self.seen(line));
        let Some(line) = layout.get(line) else {
            return Rect::default();
        };
        let m = line.metrics();
        Rect {
            // Spaces at a line's end may go past its edge, and a caret not.
            x: if self.paragraphs {
                x.min(self.width).max(0.0)
            } else {
                x
            },
            y: f64::from(m.block_min_coord),
            width: 0.0,
            height: f64::from(m.block_max_coord - m.block_min_coord),
        }
    }

    /// Where the two ends of the selection stand, first the one that is read
    /// first: the places of a phone's handles.
    #[must_use]
    pub fn handles(&self) -> (Rect, Rect) {
        let range = self.selected();
        (
            self.caret_at(self.cursor(range.start, Affinity::Downstream)),
            self.caret_at(self.cursor(range.end, Affinity::Upstream)),
        )
    }

    /// What is drawn behind the letters that are selected.
    #[must_use]
    pub fn highlights(&self) -> Vec<Rect> {
        self.stretch(self.selection.text_range())
    }

    /// Where a stretch of the words stands, a rectangle to each part of a
    /// line. The keyboard asks this to put its suggestions beside them.
    #[must_use]
    pub fn places(&self, range: Range<usize>) -> Vec<Rect> {
        let at = |place: usize| self.cursor(place, Affinity::Downstream).index();
        self.stretch(at(range.start)..at(range.end))
    }

    /// The parts of lines that a stretch of what is shown is on.
    fn stretch(&self, range: Range<usize>) -> Vec<Rect> {
        // A return that is selected shows as a space would, or a line with
        // nothing else on it would not show that it is.
        let space = self.style.size() / 4.0; // lint-tokens: allow(about a space's width, as Parley shows a selected return)
        let mut all: Vec<Rect> = Vec::new();
        for line in self.block.layout().lines() {
            let m = line.metrics();
            let mut part: Option<(f64, f64)> = None;
            let mut done = |part: &mut Option<(f64, f64)>| {
                if let Some((from, to)) = part.take()
                    && to > from
                {
                    all.push(Rect {
                        x: from,
                        y: f64::from(m.block_min_coord),
                        width: to - from,
                        height: f64::from(m.block_max_coord - m.block_min_coord),
                    });
                }
            };
            let mut x = f64::from(m.offset);
            for cluster in line
                .runs()
                .flat_map(|run| run.visual_clusters().collect::<Vec<_>>())
            {
                let wide = f64::from(cluster.advance());
                if range.contains(&cluster.text_range().start) {
                    let is_return = cluster.is_hard_line_break();
                    let (from, to) = match (is_return, cluster.is_rtl()) {
                        (false, _) => (x, x + wide),
                        (true, false) => (x, x + space),
                        (true, true) => (x - space, x),
                    };
                    let had = part.unwrap_or((from, to));
                    part = Some((had.0.min(from), had.1.max(to)));
                } else {
                    done(&mut part);
                }
                x += wide;
            }
            done(&mut part);
        }
        all
    }

    /// Everything that is shown, as assistive technology reads it. Even no words
    /// at all are one stretch, for the caret to be in.
    #[must_use]
    pub fn stretches(&self) -> Vec<Stretch> {
        let mut all = Vec::new();
        let shown = self.block.shown();
        for (at, line) in self.block.layout().lines().enumerate() {
            let m = line.metrics();
            let (top, tall) = (
                f64::from(m.block_min_coord),
                f64::from(m.block_max_coord - m.block_min_coord),
            );
            // In the order they are read, and not in the one they are seen.
            let mut letters = Vec::new();
            let mut x = f64::from(m.offset);
            for run in line.runs() {
                for cluster in run.visual_clusters() {
                    let left = x;
                    x += f64::from(cluster.advance());
                    letters.push((cluster.text_range(), left, x, cluster.is_rtl()));
                }
            }
            letters.sort_by_key(|(range, ..)| range.start);
            let mut part = Vec::new();
            let mut parts = Vec::new();
            for letter in letters {
                let turns = part
                    .last()
                    .is_some_and(|(_, _, _, from_right)| *from_right != letter.3);
                if turns || part.len() >= STRETCH {
                    parts.push(std::mem::take(&mut part));
                }
                part.push(letter);
            }
            if !part.is_empty() || parts.is_empty() {
                parts.push(part);
            }
            for part in parts {
                let start = part.first().map_or(line.text_range().start, |l| l.0.start);
                let end = part.last().map_or(start, |l| l.0.end);
                let left = part.iter().map(|l| l.1).fold(f64::INFINITY, f64::min);
                let right = part.iter().map(|l| l.2).fold(f64::NEG_INFINITY, f64::max);
                let edge = f64::from(m.offset);
                let (left, right) = if left <= right {
                    (left, right)
                } else {
                    (edge, edge)
                };
                let from_right = part.first().map_or(self.block.is_right_to_left(), |l| l.3);
                let mut stretch = Stretch {
                    line: at,
                    start,
                    words: shown.get(start..end).unwrap_or_default().to_owned(),
                    from_right,
                    place: Rect {
                        x: left,
                        y: top,
                        width: right - left,
                        height: tall,
                    },
                    ..Stretch::default()
                };
                self.spell(&mut stretch, &part, (left, right));
                all.push(stretch);
            }
        }
        all
    }

    /// Writes the letters of a stretch, as a person counts them.
    fn spell(
        &self,
        stretch: &mut Stretch,
        part: &[(Range<usize>, f64, f64, bool)],
        (left, right): (f64, f64),
    ) {
        let start = stretch.start;
        // What Parley has as several may be one to a person, and the other way.
        let ends = letters(&stretch.words);
        for (from, to) in ends.iter().zip(ends.iter().skip(1)) {
            let (from, to) = (start.saturating_add(*from), start.saturating_add(*to));
            let of = part.iter().filter(|l| l.0.start < to && l.0.end > from);
            let (mut l, mut r) = (f64::INFINITY, f64::NEG_INFINITY);
            for letter in of {
                l = l.min(letter.1);
                r = r.max(letter.2);
            }
            let (l, r) = if l <= r { (l, r) } else { (left, left) };
            let place = if stretch.from_right {
                right - r
            } else {
                l - left
            };
            let number = u8::try_from(stretch.lengths.len()).unwrap_or(u8::MAX);
            let edge = |at: usize| {
                at == 0
                    || Cluster::from_byte_index(self.block.layout(), at)
                        .is_some_and(|c| c.is_word_boundary())
            };
            let is_space = |at: usize| {
                let mut words = self.block.shown().get(at..).unwrap_or_default().chars();
                words.next().is_some_and(char::is_whitespace)
            };
            // The space after a word is of the word.
            if edge(from) && !is_space(from) {
                stretch.begins.push(number);
            }
            // A letter with so many accents that a byte cannot count it is
            // several, for want of a better answer.
            let mut long = to.saturating_sub(from);
            let whole = u8::MAX.into();
            #[allow(clippy::cast_possible_truncation, reason = "a place on a screen")]
            let (place, wide) = (place as f32, (r - l) as f32);
            while long > whole {
                let cut = whole_before(self.block.shown(), from, to.saturating_sub(long), whole);
                stretch.lengths.push(u8::try_from(cut).unwrap_or(u8::MAX));
                stretch.places.push(place);
                stretch.widths.push(0.0);
                long = long.saturating_sub(cut.max(1));
            }
            stretch.lengths.push(u8::try_from(long).unwrap_or(u8::MAX));
            stretch.places.push(place);
            stretch.widths.push(wide);
        }
    }

    /// The line that the caret is on, from the top, and where it is in what is
    /// shown, in bytes. The other end of what is selected is given the same
    /// way, first.
    #[must_use]
    pub fn ends_shown(&self) -> [(usize, usize); 2] {
        [self.selection.anchor(), self.selection.focus()]
            .map(|end| (self.line_of(end), end.index()))
    }

    /// Selects between two places in what is shown, as [`stretches`] has it.
    ///
    /// [`stretches`]: Self::stretches
    pub fn select_shown(&mut self, anchor: usize, focus: usize) {
        self.select(self.to_words(anchor), self.to_words(focus));
    }

    /// Where the caret would be after going from a place.
    #[must_use]
    pub fn after(&self, at: usize, go: Go) -> usize {
        let mut other = self.clone();
        other.select(at, at);
        other.go(go, false);
        other.ends().1
    }

    /// Where a caret at a place in the words would stand.
    #[must_use]
    pub fn caret_of(&self, at: usize) -> Rect {
        // The one that is there knows which of two lines it is on.
        if at == self.ends().1 {
            return self.caret_at(self.selection.focus());
        }
        self.caret_at(self.cursor(at, Affinity::Downstream))
    }

    // --- Changing it ---

    /// How it is set from now on.
    pub fn set_style(&mut self, fonts: &Fonts, style: &Style) {
        let (anchor, focus) = self.ends();
        self.style = self.style_for(style);
        self.set(fonts);
        self.put(anchor, focus);
    }

    /// A style as a field has it: all of its words, on the lines it has.
    fn style_for(&self, style: &Style) -> Style {
        let mut style = style.clone();
        style.kind.lines = None;
        style.kind.wrap = if self.paragraphs {
            Wrap::Fill
        } else {
            Wrap::Never
        };
        style
    }

    /// Sets it for a style and a width, where either is another than it was.
    pub fn fit(&mut self, fonts: &Fonts, style: &Style, width: f64) {
        #[allow(clippy::float_cmp, reason = "the same room is the same number")]
        if self.width != width || self.style != self.style_for(style) {
            self.width = width;
            self.set_style(fonts, style);
        }
    }

    /// How wide it is, in points.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// How wide it is from now on, in points.
    pub fn set_width(&mut self, fonts: &Fonts, width: f64) {
        #[allow(clippy::float_cmp, reason = "the same room is the same number")]
        if self.width == width {
            return;
        }
        let (anchor, focus) = self.ends();
        self.width = width;
        self.set(fonts);
        self.put(anchor, focus);
    }

    /// Whether it is dots or can be read, for a password a person asks to see.
    /// Nothing from before can be undone.
    pub fn set_secret(&mut self, fonts: &Fonts, secret: bool) {
        let (anchor, focus) = self.ends();
        self.secret = secret;
        self.private |= secret;
        self.forget();
        self.set(fonts);
        self.put(anchor, focus);
    }

    fn forget(&mut self) {
        self.past.clear();
        self.future.clear();
        self.last = Last::Other;
    }

    /// Other words, from the application. The caret stays where it was as far
    /// as it can, and nothing can be undone.
    pub fn set_words(&mut self, fonts: &Fonts, words: &str) {
        let at_end = self.selected() == (self.words.len()..self.words.len());
        let (anchor, focus) = self.ends();
        let words = self.clean(words);
        self.composing = None;
        self.hides_caret = false;
        self.forget();
        if words != self.words {
            self.words = words;
            self.revision = self.revision.wrapping_add(1);
        }
        self.set(fonts);
        if at_end {
            self.put(self.words.len(), self.words.len());
        } else {
            self.put(anchor, focus);
        }
    }

    /// Words as they may be put in: with one kind of line's end, or none
    /// where there is one line, and nothing that is not a letter.
    fn clean(&self, words: &str) -> String {
        let mut out = String::with_capacity(words.len());
        let words = words.replace("\r\n", "\n");
        let words = if self.paragraphs {
            words.as_str()
        } else {
            // Copied from a table or a document, a line often has its end.
            words.trim_end_matches(['\n', '\r', '\u{2028}', '\u{2029}'])
        };
        for c in words.chars() {
            match c {
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                    out.push(if self.paragraphs { '\n' } else { ' ' });
                }
                '\t' => out.push(if self.paragraphs { '\t' } else { ' ' }),
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out
    }

    /// Every change of the words is this one.
    fn splice(&mut self, range: Range<usize>, added: &str) -> String {
        let removed = self.words.get(range.clone()).unwrap_or_default().to_owned();
        self.words.replace_range(range, added);
        if removed != added {
            self.revision = self.revision.wrapping_add(1);
        }
        removed
    }

    fn remember(&mut self, change: Change, last: Last) {
        self.future.clear();
        if self.secret || change.removed == change.added {
            self.last = Last::Other;
            return;
        }
        let joined = self.last == last
            && self.past.last_mut().is_some_and(|before| match last {
                // A word and the space after it are undone together.
                Last::Typed => {
                    let is_next = before.at.saturating_add(before.added.len()) == change.at
                        && change.removed.is_empty();
                    let new_word = before.added.ends_with(char::is_whitespace)
                        && !change.added.starts_with(char::is_whitespace);
                    let goes_on = is_next && !new_word;
                    if goes_on {
                        before.added.push_str(&change.added);
                    }
                    goes_on
                }
                Last::Erased => {
                    let back = change.at.saturating_add(change.removed.len()) == before.at;
                    let on = change.at == before.at;
                    if back {
                        before.at = change.at;
                        before.removed.insert_str(0, &change.removed);
                    } else if on {
                        before.removed.push_str(&change.removed);
                    }
                    before.added.is_empty() && (back || on)
                }
                Last::Other => false,
            });
        if !joined {
            if self.past.len() >= REMEMBERED {
                self.past.remove(0);
            }
            self.past.push(change);
        }
        self.last = last;
    }

    /// Puts `added` in place of `range` and the caret after it.
    fn change(&mut self, fonts: &Fonts, range: Range<usize>, added: &str, last: Last) {
        let before = self.ends();
        let end = range.start.saturating_add(added.len());
        let at = range.start;
        let removed = self.splice(range, added);
        let added = added.to_owned();
        self.set(fonts);
        self.put(end, end);
        self.remember(
            Change {
                at,
                removed,
                added,
                before,
            },
            last,
        );
    }

    /// Puts words in place of what is selected, as typing and pasting do.
    pub fn insert(&mut self, fonts: &Fonts, words: &str) {
        self.commit(fonts);
        let range = self.selected();
        let added = fitting(self.most, &self.words, &range, &self.clean(words));
        if added.is_empty() && !words.is_empty() {
            // There is no room for it, and what was selected stays.
            return;
        }
        let one = letters(&added).len() == 2;
        let last = if one { Last::Typed } else { Last::Other };
        self.change(fonts, range, &added, last);
    }

    /// Puts words in place of a stretch, as a keyboard's correction does. What
    /// was selected elsewhere stays selected, and what is composed elsewhere goes
    /// on being composed.
    pub fn replace(&mut self, fonts: &Fonts, range: Range<usize>, words: &str) {
        let composed = self
            .composing()
            .filter(|c| range.end <= c.start || range.start >= c.end);
        let composed = composed.and_then(|c| Some((self.words.get(c.clone())?.to_owned(), c)));
        let hides_caret = self.hides_caret;
        self.commit(fonts);
        let start = whole(&self.words, range.start);
        let range = start..whole(&self.words, range.end).max(start);
        let added = fitting(self.most, &self.words, &range, &self.clean(words));
        let (anchor, focus) = self.ends();
        let moved = |at: usize| {
            if at >= range.end {
                at.saturating_sub(range.len()).saturating_add(added.len())
            } else {
                at.min(range.start)
            }
        };
        let (anchor, focus) = (moved(anchor), moved(focus));
        // By the end that is the nearer: an empty stretch has only one.
        let still = composed.map(|(words, c)| {
            let start = if range.end <= c.start {
                moved(c.start)
            } else {
                c.start
            };
            (start..start.saturating_add(words.len()), words)
        });
        self.change(fonts, range, &added, Last::Other);
        self.put(anchor, focus);
        // It may have been too long, and be others now that it was finished.
        if let Some((range, removed)) = still.filter(|(r, w)| self.words.get(r.clone()) == Some(w))
        {
            self.composing = Some(Composing {
                range,
                removed,
                before: self.ends(),
            });
            self.hides_caret = hides_caret;
        }
    }

    /// Erases what is selected, or with only a caret what `erase` says.
    pub fn erase(&mut self, fonts: &Fonts, erase: Erase) {
        self.commit(fonts);
        let mut range = self.selected();
        let had_selection = !range.is_empty();
        if !had_selection {
            range = self.reach(range.start, erase);
        }
        if range.is_empty() {
            return;
        }
        let letter = matches!(erase, Erase::Back | Erase::Forward) && !had_selection;
        let last = if letter { Last::Erased } else { Last::Other };
        self.change(fonts, range, "", last);
    }

    /// What `erase` erases with the caret at `at`.
    fn reach(&self, at: usize, erase: Erase) -> Range<usize> {
        let layout = self.block.layout();
        let caret = self.selection.focus();
        let index = |selection: Selection| self.to_words(selection.focus().index());
        let all = |to: usize| at.min(to)..at.max(to);
        match erase {
            Erase::Back => {
                let places = letters(&self.words);
                let count = places.partition_point(|p| *p < at);
                let start = count
                    .checked_sub(1)
                    .and_then(|i| places.get(i).copied())
                    .unwrap_or(0);
                let letter = self.words.get(start..at).unwrap_or_default();
                // An accent goes by itself, so that it can be typed again. A
                // password's dot would hide what is left.
                let last = letter.char_indices().next_back();
                match last {
                    Some((from, _)) if !self.secret && !is_one_thing(letter) => {
                        start.saturating_add(from)..at
                    }
                    _ => start..at,
                }
            }
            Erase::Forward => {
                let places = letters(&self.words);
                all(places.into_iter().find(|p| *p > at).unwrap_or(at))
            }
            Erase::WordBack | Erase::LineBack if self.secret => 0..at,
            Erase::WordForward | Erase::LineForward if self.secret => at..self.words.len(),
            Erase::WordBack => all(self.to_words(caret.previous_logical_word(layout).index())),
            Erase::WordForward => all(self.to_words(caret.next_logical_word(layout).index())),
            Erase::LineBack => all(index(self.selection.line_start(layout, false))),
            Erase::LineForward => {
                let end = index(self.selection.line_end(layout, false));
                // At a line's end there is its end to erase.
                if end == at {
                    self.reach(at, Erase::Forward)
                } else {
                    all(end)
                }
            }
        }
    }

    /// Takes back the last change. Says whether there was one.
    pub fn undo(&mut self, fonts: &Fonts) -> bool {
        self.commit(fonts);
        let Some(change) = self.past.pop() else {
            return false;
        };
        let end = change.at.saturating_add(change.added.len());
        self.splice(change.at..end, &change.removed);
        self.set(fonts);
        self.put(change.before.0, change.before.1);
        self.future.push(change);
        self.last = Last::Other;
        true
    }

    /// Does again what was last undone. Says whether there was something.
    pub fn redo(&mut self, fonts: &Fonts) -> bool {
        self.commit(fonts);
        let Some(change) = self.future.pop() else {
            return false;
        };
        let end = change.at.saturating_add(change.removed.len());
        self.splice(change.at..end, &change.added);
        self.set(fonts);
        let after = change.at.saturating_add(change.added.len());
        self.put(after, after);
        self.past.push(change);
        self.last = Last::Other;
        true
    }

    // --- Composing ---

    /// The stretch that is being composed.
    #[must_use]
    pub fn composing(&self) -> Option<Range<usize>> {
        self.composing.as_ref().map(|c| c.range.clone())
    }

    /// Shows `words` that are not finished, in place of those shown before or
    /// of what was selected. `selected` is what is selected of them, or
    /// nothing where the keyboard hides the caret. No words at all is the end
    /// of it, with nothing put in.
    pub fn compose(&mut self, fonts: &Fonts, words: &str, selected: Option<Range<usize>>) {
        let words = self.clean(words);
        let now = (self.selected(), self.ends());
        let (range, began) = match self.composing.take() {
            Some(c) => (c.range, Some((c.removed, c.before))),
            None => (now.0, None),
        };
        let start = range.start;
        let taken = self.splice(range, &words);
        let (removed, before) = began.unwrap_or((taken, now.1));
        self.composing = Some(Composing {
            range: start..start.saturating_add(words.len()),
            removed,
            before,
        });
        self.hides_caret = selected.is_none();
        self.set(fonts);
        let selected = selected.unwrap_or(words.len()..words.len());
        self.put(
            start.saturating_add(whole(&words, selected.start)),
            start.saturating_add(whole(&words, selected.end)),
        );
        if words.is_empty() {
            self.commit(fonts);
        }
    }

    /// Takes words that are there already as being composed, as a phone's
    /// keyboard does with the word a person goes back to.
    pub fn compose_again(&mut self, fonts: &Fonts, range: Range<usize>) {
        self.commit(fonts);
        let start = whole(&self.words, range.start);
        let range = start..whole(&self.words, range.end).max(start);
        if range.is_empty() {
            return;
        }
        self.composing = Some(Composing {
            removed: self.words.get(range.clone()).unwrap_or_default().to_owned(),
            range,
            before: self.ends(),
        });
    }

    /// The composed words are finished as they are.
    pub fn commit(&mut self, fonts: &Fonts) {
        let Some(composing) = self.composing.take() else {
            return;
        };
        self.hides_caret = false;
        let range = composing.range;
        let words = self.words.get(range.clone()).unwrap_or_default().to_owned();
        let mut without = self.words.clone();
        without.replace_range(range.clone(), "");
        let fits = fitting(self.most, &without, &(range.start..range.start), &words);
        if fits != words {
            self.splice(range.clone(), &fits);
            self.set(fonts);
            let end = range.start.saturating_add(fits.len());
            self.put(end, end);
        }
        self.remember(
            Change {
                at: range.start,
                removed: composing.removed,
                added: fits,
                before: composing.before,
            },
            Last::Other,
        );
    }

    // --- The systems' own counting ---

    /// A place in the words, as the systems count: in UTF-16.
    #[must_use]
    pub fn to_utf16(&self, at: usize) -> usize {
        let before = self.words.get(..whole(&self.words, at)).unwrap_or_default();
        before.encode_utf16().count()
    }

    /// A place that a system gave. One inside a character is taken as before
    /// it, and one past the end as the end.
    #[must_use]
    pub fn from_utf16(&self, at: usize) -> usize {
        let mut units = 0_usize;
        for (start, c) in self.words.char_indices() {
            units = units.saturating_add(c.len_utf16());
            if units > at {
                return start;
            }
        }
        self.words.len()
    }
}
