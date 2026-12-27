//! What a system's keyboard asks of a text, and does to it (design 08 §4).
//!
//! Every system has a protocol of its own for this, and all of them ask the
//! same things: what the words are, what is selected, what is being composed,
//! and where a letter stands. [`Typing`] is those, once. A bridge to a system
//! knows it and nothing else of the library.
//!
//! Places in the words are counted in UTF-16 here, because every system does.
//! Places on the screen are in points, from the window's top left.

use std::cell::RefCell;
use std::ops::Range;

use crate::block::Rect;
use crate::edit::{Erase, Go};

/// Which keys a phone's keyboard shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Keys {
    /// Letters.
    #[default]
    Words,
    /// Digits, a sign and a point.
    Number,
    /// Digits alone, as in a code.
    Digits,
    /// Letters with an at sign.
    Email,
    /// Those of a telephone.
    Phone,
    /// Letters with a slash and a point.
    Address,
    /// Letters, for something to look for.
    Search,
}

/// What a field is for, so that the system can offer what it has kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Content {
    /// A person's whole name.
    Name,
    /// What they are called.
    GivenName,
    /// Their family's name.
    FamilyName,
    /// Where they work.
    Organisation,
    /// An e-mail address.
    Email,
    /// A telephone number.
    Phone,
    /// A street, with the number.
    Street,
    /// A town.
    City,
    /// A state or a county.
    Region,
    /// A postal code.
    PostalCode,
    /// A country.
    Country,
    /// The name of an account.
    Username,
    /// The password of an account that there is.
    Password,
    /// A password that is made up now. The system may offer one.
    NewPassword,
    /// A code that was sent to them.
    OneTimeCode,
}

/// What the return key says it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Returns {
    /// It ends the line, or does what the system has it do.
    #[default]
    Plain,
    /// It is finished.
    Done,
    /// It goes to what was typed.
    Go,
    /// It goes to the next field.
    Next,
    /// It looks for it.
    Search,
    /// It sends it.
    Send,
}

/// Which letters are capitals without being asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Capitals {
    /// None.
    None,
    /// The first of each word.
    Words,
    /// The first of each sentence.
    #[default]
    Sentences,
    /// All.
    All,
}

/// What a field asks of a keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that a field is or is not"
)]
pub struct Entry {
    /// Which keys.
    pub keys: Keys,
    /// What it is for.
    pub content: Option<Content>,
    /// What the return key does.
    pub returns: Returns,
    /// Which letters are capitals.
    pub capitals: Capitals,
    /// Words may be corrected and suggested. Not a name, a code or a password.
    pub corrects: bool,
    /// It has as many lines as are typed.
    pub paragraphs: bool,
    /// It is a password: nothing of it is kept, learnt from or shown.
    pub secret: bool,
    /// It can be read and selected, and not changed.
    pub read_only: bool,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            keys: Keys::Words,
            content: None,
            returns: Returns::Plain,
            capitals: Capitals::Sentences,
            corrects: true,
            paragraphs: false,
            secret: false,
            read_only: false,
        }
    }
}

/// How the words are now.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Standing {
    /// Which field it is. Another field has another number.
    pub field: u64,
    /// Another number after every change of the words.
    pub revision: u64,
    /// How long they are.
    pub length: usize,
    /// The end of the selection that stays.
    pub anchor: usize,
    /// The end that moves, which is where the caret is.
    pub focus: usize,
    /// What is being composed.
    pub composing: Option<Range<usize>>,
}

impl Standing {
    /// What is selected.
    #[must_use]
    pub fn selected(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}

/// Something done to the words. A place that is past the end is the end, and
/// one inside a letter is before it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Change {
    /// These words come in place of `over`, or of what is being composed, or
    /// else of what is selected.
    Insert {
        /// The words.
        words: String,
        /// What they are put in place of.
        over: Option<Range<usize>>,
    },
    /// These words are not finished. They are shown where they will be, in place
    /// of those before, or of `over`.
    Compose {
        /// The words. None at all is the end of it, with nothing put in.
        words: String,
        /// What is selected in them, counted from their start. Nothing where
        /// the caret is not to be seen.
        selected: Option<Range<usize>>,
        /// What they are put in place of.
        over: Option<Range<usize>>,
    },
    /// Words that are there are being composed again.
    ComposeAgain(Range<usize>),
    /// What was composed is finished as it is.
    Finish,
    /// This is selected.
    Select {
        /// The end that stays.
        anchor: usize,
        /// The end that moves.
        focus: usize,
    },
    /// All of it is selected.
    SelectAll,
    /// The caret goes there.
    Go {
        /// Where.
        to: Go,
        /// What was selected stays so, and ends there.
        extend: bool,
    },
    /// This is erased, or what is selected.
    Erase(Erase),
    /// So many letters before the caret and after it are erased, and what is
    /// selected or composed is not.
    EraseAround {
        /// How many before.
        before: usize,
        /// How many after.
        after: usize,
    },
    /// The last change is taken back.
    Undo,
    /// What was taken back is done again.
    Redo,
    /// What is selected goes to the clipboard.
    Copy,
    /// The same, and it is erased.
    Cut,
    /// What is on the clipboard comes in.
    Paste,
    /// The return key: the line ends, or what was typed is sent.
    Return,
}

/// The field that has the focus, as a system's keyboard sees it.
///
/// A system asks whenever it likes, and may ask while the library is busy with
/// something else. The answer is then that there is nothing, and it asks again.
pub trait Typing {
    /// What the field asks of a keyboard. Nothing where no field has the focus.
    fn entry(&self) -> Option<Entry>;

    /// How its words are.
    fn standing(&self) -> Option<Standing>;

    /// Some of its words. Of a password there are only dots.
    fn words(&self, range: Range<usize>) -> String;

    /// Does something to them. Returns whether anything came of it.
    fn change(&self, change: Change) -> bool;

    /// Where some of its words stand, a rectangle to each part of a line.
    fn places(&self, range: Range<usize>) -> Vec<Rect>;

    /// Where a caret at a place would stand. It has no width.
    fn caret(&self, at: usize) -> Option<Rect>;

    /// The place nearest to a point.
    fn nearest(&self, point: (f64, f64)) -> Option<usize>;

    /// The word that a place is in, or the space between two.
    fn word(&self, at: usize) -> Range<usize>;

    /// Where the caret would be after going from a place.
    fn after(&self, at: usize, go: Go) -> usize;

    /// The whole field.
    fn field(&self) -> Option<Rect>;
}

/// What a clipboard is to a field.
pub trait Clipboard {
    /// The words on it, where there are some.
    fn words(&self) -> Option<String>;

    /// Puts words on it.
    fn put(&self, words: &str);
}

/// A clipboard of the application's own, until a host gives it the system's.
#[derive(Debug, Default)]
pub struct OwnClipboard(RefCell<Option<String>>);

impl Clipboard for OwnClipboard {
    fn words(&self) -> Option<String> {
        self.0.borrow().clone()
    }

    fn put(&self, words: &str) {
        *self.0.borrow_mut() = Some(words.to_owned());
    }
}

/// What a system has to be told, because it did not do it itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// A field has the focus, or another one, or it asks for other keys.
    Began(Entry),
    /// No field has it.
    Ended,
    /// The words are others.
    Words(Standing),
    /// Something else is selected.
    Selected(Standing),
    /// The caret stands elsewhere on the screen.
    Moved(Rect),
}

/// What a system knows of the field, and so what it has to be told.
///
/// A bridge [`look`](Self::look)s after every frame, and calls
/// [`knows`](Self::knows) after each change that the system itself asked for: a
/// keyboard that is told of its own typing begins again (S-01 §4 counted 12,465
/// times in one run).
#[derive(Debug, Default)]
pub struct Watch {
    entry: Option<Entry>,
    standing: Option<Standing>,
    caret: Option<Rect>,
}

impl Watch {
    /// The system knows nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The system knows how the words are now. Where the caret stands is still
    /// to be told: only the library knows that.
    pub fn knows(&mut self, typing: &dyn Typing) {
        if self.entry.is_some() && self.entry == typing.entry() {
            let now = typing.standing();
            let same = |s: &Standing| self.standing.as_ref().is_some_and(|b| b.field == s.field);
            if now.as_ref().is_some_and(same) {
                self.standing = now;
            }
        }
    }

    /// What the system has to be told now, in the order it has to hear it.
    pub fn look(&mut self, typing: &dyn Typing) -> Vec<Notice> {
        let mut notices = Vec::new();
        let (entry, now) = (typing.entry(), typing.standing());
        let (Some(entry), Some(now)) = (entry, now) else {
            if self.entry.is_some() {
                *self = Self::default();
                notices.push(Notice::Ended);
            }
            return notices;
        };
        let before = self.standing.replace(now.clone());
        let other = before.as_ref().is_none_or(|b| b.field != now.field);
        if other || self.entry != Some(entry) {
            self.entry = Some(entry);
            self.caret = None;
            notices.push(Notice::Began(entry));
        } else if let Some(before) = before {
            if before.revision != now.revision {
                notices.push(Notice::Words(now.clone()));
            } else if before != now {
                notices.push(Notice::Selected(now.clone()));
            }
        }
        // The one the system puts its window beside is the start of what is
        // composed, which stays as more is typed.
        let at = now.composing.as_ref().map_or(now.focus, |c| c.start);
        let caret = typing.caret(at);
        if caret != self.caret {
            self.caret = caret;
            notices.extend(caret.map(Notice::Moved));
        }
        notices
    }
}
