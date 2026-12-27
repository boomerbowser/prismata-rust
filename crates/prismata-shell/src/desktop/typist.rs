//! An input method, as winit has it: what it is told of a field, and what it does
//! to the words (design 08 §4). It is Linux's; the other systems have bridges of
//! their own. Nothing here asks a system, so it is tried on all of them.

use prismata_text::typing::{Capitals, Content, Keys, Notice, Standing, Watch};
use prismata_text::{Change, Entry, Typing};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::Ime;
use winit::window::{
    ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData,
    ImeSurroundingText,
};

/// What an input method knows of the field that has the focus.
#[derive(Default)]
pub(super) struct Typist {
    watch: Watch,
    /// What it was told last. Telling it the same again brings an answer, and an
    /// answer to that has no end (S-01 §4).
    told: Option<ImeRequestData>,
}

/// How much of the words around the caret an input method is told, on each side,
/// in letters of UTF-16. winit takes less than four thousand bytes, and a letter
/// has three at the most.
const AROUND: usize = 600;

fn hints(entry: Entry) -> (ImeHint, ImePurpose) {
    let purpose = match (entry.keys, entry.content) {
        (Keys::Digits, _) if entry.secret => ImePurpose::Pin,
        _ if entry.secret => ImePurpose::Password,
        (Keys::Digits, _) | (_, Some(Content::OneTimeCode)) => ImePurpose::Pin,
        (Keys::Number, _) => ImePurpose::Number,
        (Keys::Phone, _) => ImePurpose::Phone,
        (Keys::Email, _) => ImePurpose::Email,
        (Keys::Address, _) => ImePurpose::Url,
        _ => ImePurpose::Normal,
    };
    let sensitive = entry.secret || entry.content == Some(Content::OneTimeCode);
    let all = [
        (entry.corrects, ImeHint::COMPLETION | ImeHint::SPELLCHECK),
        (
            entry.capitals == Capitals::Sentences,
            ImeHint::AUTO_CAPITALIZATION,
        ),
        (entry.capitals == Capitals::Words, ImeHint::TITLECASE),
        (entry.capitals == Capitals::All, ImeHint::UPPERCASE),
        (entry.secret, ImeHint::HIDDEN_TEXT),
        (sensitive, ImeHint::SENSITIVE_DATA),
        (entry.paragraphs, ImeHint::MULTILINE),
    ];
    let hint = all.into_iter().filter(|(yes, _)| *yes);
    let hint = hint.fold(ImeHint::NONE, |all, (_, one)| all | one);
    (hint, purpose)
}

/// The words around the caret, without what is composed: the input method has
/// that already.
fn around(typing: &dyn Typing, now: &Standing) -> Option<ImeSurroundingText> {
    let selected = now.selected();
    let hole = now
        .composing
        .clone()
        .unwrap_or(selected.start..selected.start);
    let from = hole.start.saturating_sub(AROUND);
    let to = hole.end.saturating_add(AROUND).min(now.length);
    let before = typing.words(from..hole.start);
    let after = typing.words(hole.end..to);
    let caret = before.len();
    let mut anchor = caret;
    if now.composing.is_none() && !selected.is_empty() {
        // Only as much of what is selected as is told.
        let long = typing.words(selected.start..selected.end.min(to)).len();
        anchor = caret
            .saturating_add(long)
            .min(caret.saturating_add(after.len()));
    }
    let (caret, anchor) = if now.focus > now.anchor {
        (anchor, caret)
    } else {
        (caret, anchor)
    };
    ImeSurroundingText::new(before + &after, caret, anchor).ok()
}

fn data(typing: &dyn Typing, entry: Entry, now: &Standing) -> ImeRequestData {
    // Its window stands beside the start of what is composed, which stays.
    let at = now.composing.as_ref().map_or(now.focus, |c| c.start);
    let caret = typing.caret(at).unwrap_or_default();
    let (hint, purpose) = hints(entry);
    let data = ImeRequestData::default()
        .with_hint_and_purpose(hint, purpose)
        .with_cursor_area(
            LogicalPosition::new(caret.x, caret.y).into(),
            LogicalSize::new(caret.width.max(1.0), caret.height).into(),
        );
    // Of a password it is told nothing at all.
    match around(typing, now).filter(|_| !entry.secret) {
        Some(words) => data.with_surrounding_text(words),
        None => data,
    }
}

fn enable(data: ImeRequestData) -> Option<ImeRequest> {
    let mut can = ImeCapabilities::new()
        .with_hint_and_purpose()
        .with_cursor_area();
    if data.surrounding_text.is_some() {
        can = can.with_surrounding_text();
    }
    ImeEnableRequest::new(can, data).map(ImeRequest::Enable)
}

impl Typist {
    /// What the input method has to be told after a frame, the first first.
    pub(super) fn frame(&mut self, typing: &dyn Typing) -> Vec<ImeRequest> {
        let mut requests = Vec::new();
        let notices = self.watch.look(typing);
        let began = notices.iter().any(|n| matches!(n, Notice::Began(_)));
        if began || notices.contains(&Notice::Ended) {
            // It ends what it had, and a field that comes after another begins
            // anew.
            if self.told.take().is_some() {
                requests.push(ImeRequest::Disable);
            }
        }
        let entry = typing.entry().filter(|e| !e.read_only);
        let (Some(entry), Some(now)) = (entry, typing.standing()) else {
            return requests;
        };
        let data = data(typing, entry, &now);
        if self.told.as_ref() == Some(&data) {
            return requests;
        }
        let request = if self.told.is_some() {
            Some(ImeRequest::Update(data.clone()))
        } else {
            enable(data.clone())
        };
        if let Some(request) = request {
            requests.push(request);
            self.told = Some(data);
        }
        requests
    }

    /// What the input method does.
    pub(super) fn hears(event: &Ime, typing: &dyn Typing) {
        let composes = typing.standing().is_some_and(|s| s.composing.is_some());
        let change = match event {
            // The end of a composition is told so, and so is every letter that
            // has none.
            Ime::Preedit(words, _) if words.is_empty() && !composes => return,
            Ime::Preedit(words, selected) => {
                let units = |byte: usize| {
                    let before = words.get(..byte).unwrap_or(words);
                    before.encode_utf16().count()
                };
                Change::Compose {
                    selected: selected.map(|(from, to)| units(from)..units(to)),
                    words: words.clone(),
                    over: None,
                }
            }
            Ime::Commit(words) => Change::Insert {
                words: words.clone(),
                over: None,
            },
            Ime::DeleteSurrounding {
                before_bytes,
                after_bytes,
            } => {
                let Some((before, after)) = erased(typing, *before_bytes, *after_bytes) else {
                    return;
                };
                Change::EraseAround { before, after }
            }
            Ime::Disabled if composes => Change::Finish,
            Ime::Enabled | Ime::Disabled => return,
        };
        typing.change(change);
    }
}

/// How much an input method has erased, in the library's letters. It counts bytes.
fn erased(typing: &dyn Typing, before: usize, after: usize) -> Option<(usize, usize)> {
    let now = typing.standing()?;
    let hole = now.composing.clone().unwrap_or_else(|| now.selected());
    let left = typing.words(hole.start.saturating_sub(before)..hole.start);
    let right = typing.words(hole.end..hole.end.saturating_add(after));
    let mut from = left.len().saturating_sub(before);
    while !left.is_char_boundary(from) {
        from = from.saturating_add(1);
    }
    let mut to = right.len().min(after);
    while !right.is_char_boundary(to) {
        to = to.saturating_sub(1);
    }
    let count = |words: Option<&str>| words.map_or(0, |w| w.encode_utf16().count());
    Some((count(left.get(from..)), count(right.get(..to))))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "a test: it may panic"
)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use prismata_core::preferences::Preferences;
    use prismata_ui::basic::column;
    use prismata_ui::field::field;
    use prismata_ui::{AnyView, Fonts, Guard, InputEvent, Key, KeyEvent, OnPanic, Takes, View};

    use super::*;
    use crate::pane::{Extent, Pane};
    use crate::task::Proxy;

    #[derive(Default)]
    struct State {
        name: String,
        secret: String,
        gone: bool,
    }

    struct Bench {
        proxy: Proxy<State>,
        pane: Pane,
        typing: Rc<dyn Typing>,
        typist: Typist,
        at: u64,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let describe = |s: &mut State| -> AnyView<State> {
                if s.gone {
                    return prismata_ui::basic::text("gone").any();
                }
                let name = field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name));
                let secret = field(&s.secret, |s: &mut State, w| w.clone_into(&mut s.secret));
                column((name, secret.takes(Takes::Password))).any()
            };
            let state = State {
                name: name.to_owned(),
                ..State::default()
            };
            let proxy = Proxy::new(Arc::new(|| {}));
            let mut pane = Pane::new(
                state,
                describe,
                Preferences::defaults(),
                super::super::KIND,
                Rc::new(Fonts::bundled()),
                proxy.clone(),
                Guard::new(OnPanic::Propagate),
            );
            pane.resize(Extent {
                width: 300.0,  // lint-tokens: allow(a test's own number)
                height: 200.0, // lint-tokens: allow(a test's own number)
                scale: 1.0,
            });
            Self {
                proxy,
                typing: pane.typing(),
                pane,
                typist: Typist::default(),
                at: 0,
            }
        }

        fn frame(&mut self) -> Vec<ImeRequest> {
            self.at += 1;
            let now = Duration::from_millis(self.at);
            self.pane.frame(now, &mut |_: &crate::Picture<'_>| {});
            self.typist.frame(&*self.typing)
        }

        fn tab(&mut self) -> Vec<ImeRequest> {
            let now = Duration::from_millis(self.at);
            let tab = InputEvent::Key(KeyEvent::down(Key::Tab));
            let _ = self.pane.input(&tab, now);
            self.frame()
        }

        fn hears(&mut self, event: &Ime) -> Vec<ImeRequest> {
            Typist::hears(event, &*self.typing);
            self.frame()
        }

        fn select(&mut self, anchor: usize, focus: usize) -> Vec<ImeRequest> {
            self.typing.change(Change::Select { anchor, focus });
            self.frame()
        }

        fn words(&self) -> String {
            self.typing.words(0..usize::MAX)
        }
    }

    fn told(requests: &[ImeRequest]) -> (String, usize, usize) {
        let data = match requests {
            [ImeRequest::Enable(e)] | [ImeRequest::Disable, ImeRequest::Enable(e)] => {
                e.request_data()
            }
            [ImeRequest::Update(data)] => data,
            other => panic!("{other:?}"),
        };
        let words = data.surrounding_text.clone().unwrap();
        (words.text().to_owned(), words.cursor(), words.anchor())
    }

    #[test]
    fn it_is_told_of_the_field_once_and_not_again() {
        let mut bench = Bench::new("né 🍵");
        assert_eq!(bench.frame(), []);
        let began = bench.tab();
        let [ImeRequest::Enable(enable)] = began.as_slice() else {
            panic!("{began:?}");
        };
        let (hint, purpose) = enable.request_data().hint_and_purpose.unwrap();
        assert_eq!(purpose, ImePurpose::Normal);
        assert!(hint.contains(ImeHint::SPELLCHECK | ImeHint::AUTO_CAPITALIZATION));
        assert!(!hint.contains(ImeHint::SENSITIVE_DATA));
        // Told the same twice it answers twice, and that has no end.
        assert_eq!(bench.frame(), []);
        // It counts in bytes, and the caret is the end that moves.
        assert_eq!(told(&bench.select(0, 2)), ("né 🍵".into(), 3, 0));
        assert_eq!(told(&bench.select(2, 0)), ("né 🍵".into(), 0, 3));
        assert_eq!(bench.select(2, 0), []);
        // The next field begins anew, and of a password nothing is told.
        let next = bench.tab();
        let [ImeRequest::Disable, ImeRequest::Enable(enable)] = next.as_slice() else {
            panic!("{next:?}");
        };
        assert_eq!(enable.request_data().surrounding_text, None);
        assert!(!enable.capabilities().surrounding_text());
        let (hint, purpose) = enable.request_data().hint_and_purpose.unwrap();
        assert_eq!(purpose, ImePurpose::Password);
        assert!(hint.contains(ImeHint::SENSITIVE_DATA | ImeHint::HIDDEN_TEXT));
        assert!(!hint.contains(ImeHint::COMPLETION));
        // The fields are taken away, and so is the input method.
        bench.proxy.update(|s| s.gone = true);
        bench.pane.bring();
        assert_eq!(bench.frame(), [ImeRequest::Disable]);
    }

    #[test]
    fn words_are_composed_in_place_and_finished() {
        let mut bench = Bench::new("ab");
        bench.tab();
        bench.select(1, 1);
        let shown = bench.hears(&Ime::Preedit("にほ".into(), Some((3, 6))));
        assert_eq!(bench.words(), "aにほb");
        let now = bench.typing.standing().unwrap();
        assert_eq!((now.composing.clone(), now.selected()), (Some(1..3), 2..3));
        // It is not told what it composes itself.
        assert_eq!(shown, []);
        // winit ends the one composed before it finishes the words.
        bench.hears(&Ime::Preedit(String::new(), None));
        assert_eq!(bench.words(), "ab");
        let done = bench.hears(&Ime::Commit("日本".into()));
        assert_eq!(bench.words(), "a日本b");
        assert_eq!(told(&done), ("a日本b".into(), 7, 7));
        assert_eq!(bench.hears(&Ime::Preedit(String::new(), None)), []);
        // An empty one where nothing is composed takes nothing that is selected.
        bench.select(1, 3);
        bench.hears(&Ime::Preedit(String::new(), None));
        assert_eq!(bench.words(), "a日本b");
        bench.select(3, 3);
        // One that goes away leaves what it has composed.
        bench.hears(&Ime::Preedit("x".into(), None));
        bench.hears(&Ime::Disabled);
        assert_eq!(bench.words(), "a日本xb");
        assert_eq!(bench.typing.standing().unwrap().composing, None);
    }

    /// What S-01 found lost: an input method that corrects a word already typed.
    #[test]
    fn a_word_that_is_there_is_corrected() {
        let mut bench = Bench::new("né teh 🍵");
        bench.tab();
        bench.select(6, 6);
        bench.hears(&Ime::DeleteSurrounding {
            before_bytes: 3,
            after_bytes: 0,
        });
        bench.hears(&Ime::Commit("the".into()));
        assert_eq!(bench.words(), "né the 🍵");
        // It counts in bytes, and the library does not.
        bench.select(9, 9);
        bench.hears(&Ime::DeleteSurrounding {
            before_bytes: 4,
            after_bytes: 0,
        });
        assert_eq!(bench.words(), "né the ");
        bench.hears(&Ime::Commit("🍵".into()));
        // Bytes that end inside a letter take none of it.
        bench.select(2, 2);
        bench.hears(&Ime::DeleteSurrounding {
            before_bytes: 1,
            after_bytes: 1,
        });
        assert_eq!(bench.words(), "néthe 🍵");
        bench.hears(&Ime::DeleteSurrounding {
            before_bytes: 99,
            after_bytes: 99,
        });
        assert_eq!(bench.words(), "");
    }

    /// winit takes less than four thousand bytes, and gives nothing for more.
    #[test]
    fn of_a_long_text_it_is_told_what_is_near() {
        let long = "日".repeat(5000);
        let mut bench = Bench::new(&long);
        bench.tab();
        let (words, caret, anchor) = told(&bench.select(2500, 2500));
        assert_eq!((words.chars().count(), caret, anchor), (1200, 1800, 1800));
        let (words, caret, anchor) = told(&bench.select(0, 5000));
        assert!(words.len() < 4000 && anchor == 0 && caret == words.len());
    }
}
