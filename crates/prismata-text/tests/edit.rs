//! What a person selects and types, over any words.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "a test may fail loudly"
)]

mod common;

use std::fmt::Write as _;

use common::{Dice, fonts, style};
use icu_segmenter::GraphemeClusterSegmenter;
use prismata_text::{Editor, Erase, Fonts, Go, Step, Unit};

fn letters(words: &str) -> Vec<usize> {
    if words.is_empty() {
        return vec![0];
    }
    GraphemeClusterSegmenter::new().segment_str(words).collect()
}

fn field(fonts: &Fonts, words: &str) -> Editor {
    Editor::new(fonts, words, &style(Step::Body), 240.0)
}

fn area(fonts: &Fonts, words: &str) -> Editor {
    field(fonts, "").paragraphs(fonts).with(fonts, words)
}

trait With {
    fn with(self, fonts: &Fonts, words: &str) -> Self;
}

impl With for Editor {
    fn with(mut self, fonts: &Fonts, words: &str) -> Self {
        self.set_words(fonts, words);
        self
    }
}

const GO: [Go; 12] = [
    Go::Left,
    Go::Right,
    Go::WordLeft,
    Go::WordRight,
    Go::Up,
    Go::Down,
    Go::LineStart,
    Go::LineEnd,
    Go::ParagraphStart,
    Go::ParagraphEnd,
    Go::Start,
    Go::End,
];
const ERASE: [Erase; 6] = [
    Erase::Back,
    Erase::Forward,
    Erase::WordBack,
    Erase::WordForward,
    Erase::LineBack,
    Erase::LineForward,
];

/// What is typed, pasted or composed.
const PUT: [&str; 14] = [
    "a",
    "b",
    " ",
    "é",
    "e\u{301}",
    "\u{301}",
    "ل",
    "إ",
    "設",
    "🙂",
    "👩‍👩‍👧",
    "🇫🇷",
    "\n",
    "two words",
];

/// Everything that holds whatever was done.
fn sound(e: &Editor, why: &str) {
    let (anchor, focus) = e.ends();
    let places = letters(e.words());
    assert!(
        places.contains(&anchor) && places.contains(&focus),
        "{why}: {e:?}"
    );
    if let Some(range) = e.composing() {
        assert!(e.words().get(range).is_some(), "{why}: {e:?}");
    }
    if let Some(caret) = e.caret() {
        assert!(caret.y > -1.0, "{why}: {caret:?}");
        assert!(
            caret.y + caret.height <= e.block().height() + 1.0,
            "{why}: {caret:?}"
        );
        assert!(caret.height > 1.0, "{why}: {caret:?}");
    }
    // An accent that is on nothing has no width to draw behind.
    if e.selected().is_empty() {
        assert_eq!(e.highlights(), [], "{why}: {e:?}");
    }
}

#[test]
fn any_changes_leave_what_they_should_and_can_all_be_undone() {
    let fonts = fonts();
    let mut dice = Dice(20);
    for round in 0..150 {
        let start = dice.words(5);
        let mut e = area(&fonts, &start);
        let mut model = start.clone();
        let mut did = String::new();
        let mut kept = vec![model.clone()];
        for _ in 0..40 {
            let range = e.selected();
            match dice.roll(10) {
                0..=3 => {
                    let put = dice.of(&PUT);
                    write!(did, "insert {put:?} at {range:?}; ").unwrap();
                    e.insert(&fonts, put);
                    model.replace_range(range, put);
                }
                4 | 5 => {
                    let erase = dice.of(&ERASE);
                    write!(did, "{erase:?} at {range:?}; ").unwrap();
                    let before = model.clone();
                    e.erase(&fonts, erase);
                    if range.is_empty() {
                        // It took something from beside the caret and nothing
                        // else.
                        let less = before.len() - e.words().len();
                        let (back, on) = (range.start.checked_sub(less), range.start);
                        let options = [back, Some(on)].into_iter().flatten().filter_map(|at| {
                            let mut m = before.clone();
                            m.get(at..at + less)?;
                            m.replace_range(at..at + less, "");
                            Some(m)
                        });
                        assert!(options.into_iter().any(|m| m == e.words()), "{did}");
                        e.words().clone_into(&mut model);
                    } else {
                        model.replace_range(range, "");
                    }
                }
                6 => {
                    let go = dice.of(&GO);
                    let extend = dice.roll(2) == 0;
                    write!(did, "{go:?} {extend}; ").unwrap();
                    e.go(go, extend);
                }
                7 => {
                    let at = (dice.roll(260) as f64 - 10.0, dice.roll(120) as f64 - 10.0);
                    write!(did, "press {at:?}; ").unwrap();
                    e.press(at, dice.of(&[Unit::Letter, Unit::Word, Unit::Paragraph]));
                    sound(&e, &did);
                    e.drag((at.0 + dice.roll(80) as f64, at.1 + dice.roll(40) as f64));
                }
                8 => {
                    let places = letters(&model);
                    let (a, b) = (dice.of(&places), dice.of(&places));
                    let put = dice.of(&PUT);
                    write!(did, "replace {a} {b} with {put:?}; ").unwrap();
                    e.replace(&fonts, a.min(b)..a.max(b), put);
                    model.replace_range(a.min(b)..a.max(b), put);
                }
                _ => {
                    write!(did, "compose at {range:?}; ").unwrap();
                    for part in ["に", "にほ", "日本"] {
                        e.compose(&fonts, part, Some(part.len()..part.len()));
                        assert_eq!(e.words().len(), model.len() - range.len() + part.len());
                        assert_eq!(e.composing(), Some(range.start..range.start + part.len()));
                    }
                    let last = dice.of(&["日本", ""]);
                    e.compose(&fonts, last, None);
                    e.commit(&fonts);
                    model.replace_range(range, last);
                }
            }
            assert_eq!(e.words(), model, "{round}: {start:?} {did}");
            sound(&e, &format!("{round}: {start:?} {did}"));
            if kept.last() != Some(&model) {
                kept.push(model.clone());
            }
        }
        // All of it can be taken back, through states that were there.
        let mut undone = Vec::new();
        while e.undo(&fonts) {
            sound(&e, &did);
            assert!(
                kept.iter().any(|k| k == e.words()),
                "{did}: {:?}",
                e.words()
            );
            undone.push(e.words().to_owned());
        }
        assert_eq!(e.words(), start, "{round}: {did}");
        undone.pop();
        while e.redo(&fonts) {
            sound(&e, &did);
            assert_eq!(
                e.words(),
                undone.pop().unwrap_or_else(|| model.clone()),
                "{did}"
            );
        }
        assert_eq!(e.words(), model, "{round}: {did}");
    }
}

#[test]
fn the_caret_goes_as_the_letters_are_seen() {
    let fonts = fonts();
    let mut dice = Dice(21);
    for round in 0..300 {
        let words = dice.words(6).replace('\n', " ");
        let mut e = field(&fonts, &words);
        // From one edge to the other, whatever is read in which direction.
        for (go, sign) in [(Go::Left, -1.0), (Go::Right, 1.0), (Go::Left, -1.0)] {
            let mut at = e.caret().unwrap().x;
            let mut steps = 0;
            loop {
                let before = (e.ends(), at);
                e.go(go, false);
                let now = e.caret().unwrap().x;
                if (e.ends(), now) == before {
                    break;
                }
                assert!(
                    (now - at) * sign > -0.01,
                    "{round}: {words:?} {go:?} {at} {now}"
                );
                at = now;
                steps += 1;
                assert!(steps < 200, "{round}: {words:?} never ends");
            }
        }
        // Then it has seen every letter.
        let edge = e.caret().unwrap().x;
        e.go(Go::LineEnd, false);
        let count = letters(&words).len() - 1;
        let mut seen = 0;
        while seen <= count {
            let before = e.caret().unwrap().x;
            e.go(Go::Left, false);
            if e.caret().unwrap().x == before {
                break;
            }
            seen += 1;
        }
        assert!(
            (e.caret().unwrap().x - edge).abs() < 0.01,
            "{round}: {words:?}"
        );
    }
}

#[test]
fn a_press_is_at_the_nearest_letter() {
    let fonts = fonts();
    let mut dice = Dice(22);
    for round in 0..300 {
        let words = dice.words(8);
        let mut e = area(&fonts, &words);
        let at = (dice.roll(240) as f64, dice.roll(100) as f64);
        e.press(at, Unit::Letter);
        assert_eq!(e.at(at), e.ends().1);
        let caret = e.caret().unwrap();
        let line = |y: f64| {
            let lines = e.block().lines();
            lines.take_while(|l| l.area.y <= y).count()
        };
        // On the line that was pressed, or the last one.
        let last = e.block().lines().count();
        assert_eq!(
            line(caret.y + caret.height / 2.0),
            line(at.1).min(last),
            "{round}: {words:?} {at:?} {caret:?} {:?} {:?}",
            e.ends(),
            e.block()
        );
        // No other place on that line is nearer.
        for place in letters(&words) {
            let mut other = area(&fonts, &words);
            other.select(place, place);
            let c = other.caret().unwrap();
            if (c.y - caret.y).abs() < 0.1 && !words[..place].ends_with('\n') {
                let (near, far) = ((caret.x - at.0).abs(), (c.x - at.0).abs());
                assert!(
                    near < far + 6.0,
                    "{round}: {words:?} {at:?} {caret:?} {c:?}"
                );
            }
        }
    }
}

#[test]
fn up_and_down_keep_to_their_column() {
    let fonts = fonts();
    let mut e = area(&fonts, "a long first line\nin\nand a long third line");
    e.select(12, 12);
    let across = e.caret().unwrap().x;
    e.go(Go::Down, false);
    assert!(
        e.caret().unwrap().x < across - 20.0,
        "the second line is short"
    );
    e.go(Go::Down, false);
    assert!((e.caret().unwrap().x - across).abs() < 8.0);
    e.go(Go::Up, false);
    e.go(Go::Up, false);
    assert_eq!(e.ends(), (12, 12));
    e.go(Go::Up, true);
    assert_eq!(e.selected(), 0..12);
    // Another key gives it another column.
    e.select(12, 12);
    e.go(Go::Down, false);
    e.go(Go::LineStart, false);
    e.go(Go::Down, false);
    assert_eq!(e.ends().1, 21);
}

#[test]
fn a_key_leaves_what_was_selected_by_the_side_it_goes_to() {
    let fonts = fonts();
    for (words, left, right) in [("one two", 1, 5), ("حفظ التغييرات", 9, 2)] {
        let mut e = field(&fonts, words);
        for (go, to) in [(Go::Left, left), (Go::Right, right)] {
            e.select(left, right);
            e.go(go, false);
            assert_eq!(e.ends(), (to, to), "{words} {go:?}");
        }
    }
}

#[test]
fn after_a_return_the_caret_is_on_the_line_it_made() {
    let fonts = fonts();
    let mut e = area(&fonts, "one\n");
    for go in [Go::End, Go::LineEnd, Go::LineStart] {
        e.go(go, false);
        let caret = e.caret().unwrap();
        assert!(caret.x == 0.0 && caret.y > 20.0, "{go:?} {caret:?}");
    }
    e.go(Go::Left, false);
    assert!(e.caret().unwrap().y < 1.0 && e.ends().1 == 3);
}

#[test]
fn a_line_read_from_the_right_keeps_the_caret_it_is_given() {
    let fonts = fonts();
    let mut e = area(&fonts, "نص عربي طويل\nنص\nنص عربي طويل");
    // Beside its left end, which is where it is read to.
    let down = e.block().lines().nth(1).unwrap();
    let middle = down.area.y + down.area.height / 2.0;
    let end = down.text.end - 1;
    e.press((-5.0, middle), Unit::Letter);
    assert_eq!(e.ends(), (end, end));
    e.press((200.0, middle), Unit::Letter);
    assert_eq!(e.ends().1, down.text.start);
    e.drag((-5.0, middle));
    assert_eq!(e.selected(), down.text.start..end);
    // Up from the end of the long line, through the short one, to the first.
    e.go(Go::End, false);
    e.go(Go::Up, false);
    assert_eq!(e.ends(), (end, end));
    e.go(Go::Up, false);
    assert_eq!(e.ends(), (22, 22));
}

#[test]
fn one_key_goes_through_every_line_of_any_words() {
    let fonts = fonts();
    let mut dice = Dice(23);
    for round in 0..200 {
        let words = dice.words(10);
        let mut e = area(&fonts, &words);
        let rtl = e.block().is_right_to_left();
        let (on, back) = if rtl {
            (Go::Left, Go::Right)
        } else {
            (Go::Right, Go::Left)
        };
        let lines: Vec<_> = e.block().lines().map(|l| l.area.y).collect();
        for (first, last, go, order) in [
            (Go::Start, words.len(), on, lines.clone()),
            (Go::End, 0, back, lines.iter().rev().copied().collect()),
        ] {
            e.go(first, false);
            let mut seen = vec![e.caret().unwrap().y];
            for _ in 0..400 {
                let before = (e.ends(), e.caret());
                e.go(go, false);
                let caret = e.caret().unwrap();
                if (e.ends(), Some(caret)) == before {
                    break;
                }
                if *seen.last().unwrap() != caret.y {
                    seen.push(caret.y);
                }
                // Where it is drawn is the line it says it is on.
                let line = e.block().lines().find(|l| l.area.y == caret.y).unwrap();
                let at = e.ends().1;
                assert!(
                    line.text.start <= at && at <= line.text.end,
                    "{round}: {words:?}"
                );
            }
            assert_eq!(seen, order, "{round}: {words:?} {go:?}");
            let _ = last;
        }
        // A word at a time it comes as far.
        let (on, back) = if rtl {
            (Go::WordLeft, Go::WordRight)
        } else {
            (Go::WordRight, Go::WordLeft)
        };
        for (go, y) in [(on, lines[lines.len() - 1]), (back, lines[0])] {
            for _ in 0..100 {
                e.go(go, false);
            }
            assert_eq!(e.caret().unwrap().y, y, "{round}: {words:?} {go:?}");
        }
    }
}

#[test]
fn what_is_selected_is_drawn_behind_as_much() {
    let fonts = fonts();
    let mut dice = Dice(24);
    for round in 0..300 {
        let words = dice.words(8);
        let mut e = area(&fonts, &words);
        e.select_all();
        let lines: Vec<_> = e.block().lines().collect();
        let all = e.highlights();
        assert_eq!(all.len(), lines.len(), "{round}: {words:?}");
        for (h, l) in all.iter().zip(&lines) {
            assert!(
                h.width >= l.area.width - 0.1 && h.y == l.area.y,
                "{round}: {words:?}"
            );
        }
        // Parts that meet are together what the whole is.
        let wide = |rects: &[prismata_text::Rect]| rects.iter().map(|r| r.width).sum::<f64>();
        let place = dice.of(&letters(&words));
        let parts = wide(&e.places(0..place)) + wide(&e.places(place..words.len()));
        assert!(
            (parts - wide(&all)).abs() < 0.1,
            "{round}: {words:?} {place}"
        );
    }
}

#[test]
fn words_begin_and_end_as_the_system_has_it() {
    let fonts = fonts();
    let mut e = field(&fonts, "one two  three").past_spaces(false);
    let stops = |e: &mut Editor, go| {
        let mut all = Vec::new();
        loop {
            let before = e.ends();
            e.go(go, false);
            if e.ends() == before {
                return all;
            }
            all.push(e.ends().1);
        }
    };
    assert_eq!(stops(&mut e, Go::WordLeft), [9, 4, 0]);
    assert_eq!(stops(&mut e, Go::WordRight), [3, 7, 14]);
    let mut e = e.past_spaces(true);
    e.go(Go::Start, false);
    assert_eq!(stops(&mut e, Go::WordRight), [4, 9, 14]);
    assert_eq!(stops(&mut e, Go::WordLeft), [9, 4, 0]);
    e.go(Go::End, false);
    assert_eq!(e.word(5), 4..7);
    assert_eq!(e.word(0), 0..3);
    assert_eq!(e.word(99), 9..14);
    e.press((e.caret().unwrap().x - 2.0, 10.0), Unit::Word);
    assert_eq!(e.copied(), Some("three"));
    e.drag((0.0, 10.0));
    assert_eq!(e.copied(), Some("one two  three"));
}

#[test]
fn erasing_takes_what_a_person_sees_as_one() {
    let fonts = fonts();
    let after = |words: &str, erase| {
        let mut e = area(&fonts, words);
        e.erase(&fonts, erase);
        e.words().to_owned()
    };
    // An accent goes by itself, and what cannot be parted goes whole.
    assert_eq!(after("ae\u{301}", Erase::Back), "ae");
    assert_eq!(after("a👩‍👩‍👧", Erase::Back), "a");
    assert_eq!(after("a🇫🇷", Erase::Back), "a");
    assert_eq!(after("a👍🏽", Erase::Back), "a");
    assert_eq!(after("a\n", Erase::Back), "a");
    assert_eq!(after("one two", Erase::WordBack), "one ");
    assert_eq!(after("one\ntwo", Erase::LineBack), "one\n");
    assert_eq!(after("one", Erase::Forward), "one");
    let mut e = area(&fonts, "e\u{301}a\nb");
    e.go(Go::Start, false);
    e.erase(&fonts, Erase::Forward);
    assert_eq!(e.words(), "a\nb");
    e.erase(&fonts, Erase::LineForward);
    assert_eq!(e.words(), "\nb");
    e.erase(&fonts, Erase::LineForward);
    assert_eq!(e.words(), "b");
    e.erase(&fonts, Erase::WordForward);
    assert_eq!(e.words(), "");
}

#[test]
fn a_word_typed_is_undone_at_once() {
    let fonts = fonts();
    let mut e = field(&fonts, "");
    for c in ["o", "n", "e", " ", "t", "w", "o"] {
        e.insert(&fonts, c);
    }
    e.undo(&fonts);
    assert_eq!(e.words(), "one ");
    e.undo(&fonts);
    assert_eq!(e.words(), "");
    assert!(!e.undo(&fonts));
    e.redo(&fonts);
    e.redo(&fonts);
    assert_eq!(e.words(), "one two");
    assert!(!e.redo(&fonts));
    for _ in 0..3 {
        e.erase(&fonts, Erase::Back);
    }
    e.undo(&fonts);
    assert_eq!(e.words(), "one two");
    // Typing after the caret was moved is another change.
    e.insert(&fonts, "x");
    e.go(Go::Left, false);
    e.insert(&fonts, "y");
    e.undo(&fonts);
    assert_eq!(e.words(), "one twox");
    assert!(e.redo(&fonts) && e.undo(&fonts), "and forth and back");
    assert_eq!(e.words(), "one twox");
    assert!(e.redo(&fonts) && e.undo(&fonts) && e.undo(&fonts));
    assert_eq!(e.words(), "one two");
    e.redo(&fonts);
    // Also where it came back to the same place.
    e.insert(&fonts, "z");
    e.go(Go::Left, false);
    e.go(Go::Right, false);
    e.insert(&fonts, "z");
    e.undo(&fonts);
    assert_eq!(e.words(), "one twoxz");
    e.insert(&fonts, "z");
    assert!(
        !e.redo(&fonts),
        "after another change there is nothing to do again"
    );
}

#[test]
fn a_password_shows_and_gives_nothing_away() {
    let fonts = fonts();
    let mut e = field(&fonts, "pass e\u{301}🇫🇷 word").secret(&fonts, true);
    assert_eq!(e.block().shown(), "•".repeat(12));
    assert!(!format!("{e:?}").contains("pass"));
    e.select_all();
    assert_eq!(e.copied(), None);
    e.go(Go::End, false);
    e.go(Go::WordLeft, false);
    assert_eq!(e.ends(), (0, 0), "where its words are is not said");
    assert_eq!(e.word(3), 0..e.words().len());
    e.go(Go::End, false);
    e.erase(&fonts, Erase::Back);
    e.insert(&fonts, "D");
    assert_eq!(e.words(), "pass e\u{301}🇫🇷 worD");
    assert!(!e.undo(&fonts), "nothing of it is remembered");
    // The caret is between dots, and each is a letter.
    for place in letters(e.words()) {
        e.select(place, place);
        assert_eq!(e.ends().1, place);
    }
    e.press((40.0, 10.0), Unit::Word);
    assert_eq!(e.selected(), 0..e.words().len());
    e.select(5, 8);
    e.go(Go::Right, false);
    e.erase(&fonts, Erase::Back);
    assert_eq!(e.words(), "pass 🇫🇷 worD", "a dot goes whole");
    e.set_secret(&fonts, false);
    assert_eq!(e.block().shown(), e.words());
    assert!(!e.undo(&fonts));
    e.insert(&fonts, "x");
    e.set_secret(&fonts, true);
    assert!(!e.undo(&fonts), "what was typed while it could be read");
}

#[test]
fn a_field_takes_as_many_letters_as_it_may() {
    let fonts = fonts();
    let mut e = field(&fonts, "").most(Some(4));
    e.insert(&fonts, "ab🇫🇷cdef");
    assert_eq!(e.words(), "ab🇫🇷c");
    e.insert(&fonts, "x");
    assert_eq!(e.words(), "ab🇫🇷c");
    // An accent is no letter more.
    e.insert(&fonts, "\u{327}");
    assert_eq!(e.words(), "ab🇫🇷c\u{327}");
    e.select(0, 2);
    e.insert(&fonts, "xyz");
    assert_eq!(e.words(), "xy🇫🇷c\u{327}");
    // What is composed may be more until it is finished.
    e.select(0, 1);
    e.compose(&fonts, "にほんご", Some(12..12));
    assert_eq!(letters(e.words()).len() - 1, 7);
    e.commit(&fonts);
    assert_eq!(e.words(), "にy🇫🇷c\u{327}");
    assert_eq!(e.selected(), 3..3);
}

#[test]
fn a_field_that_has_too_many_letters_already_can_still_be_changed() {
    let fonts = fonts();
    let mut e = field(&fonts, "abcd").most(Some(2));
    e.insert(&fonts, "\u{327}");
    assert_eq!(e.words(), "abcd\u{327}");
    e.select(0, 1);
    e.insert(&fonts, "x");
    assert_eq!((e.words(), e.selected()), ("abcd\u{327}", 0..1));
    e.erase(&fonts, Erase::Back);
    assert_eq!(e.words(), "bcd\u{327}");
}

#[test]
fn a_correction_leaves_the_caret_where_it_was_in_the_words() {
    let fonts = fonts();
    for (caret, after) in [(3, 3), (7, 8), (11, 12)] {
        let mut e = field(&fonts, "the teh end");
        e.select(caret, caret);
        e.replace(&fonts, 4..7, "then");
        assert_eq!((e.words(), e.ends()), ("the then end", (after, after)));
    }
}

#[test]
fn an_area_goes_on_to_the_next_line_and_a_field_does_not() {
    let fonts = fonts();
    let long = "More words than there is room for on one line of it";
    assert_eq!(field(&fonts, long).block().lines().count(), 1);
    let mut e = area(&fonts, long);
    assert!(e.block().lines().count() > 1);
    // Spaces go past the edge, and the caret stays.
    e.set_words(&fonts, &" ".repeat(200));
    e.go(Go::End, false);
    assert_eq!(e.caret().unwrap().x, 240.0);
    // A line with nothing on it shows that it is selected.
    e.set_words(&fonts, "a\n\nb");
    e.select_all();
    let parts = e.highlights();
    assert_eq!(parts.len(), 3);
    assert!(parts[1].width > 2.0, "{parts:?}");
}

#[test]
fn what_is_pasted_is_made_fit_to_the_field() {
    let fonts = fonts();
    let mut one = field(&fonts, "");
    one.insert(&fonts, "1 Main St\r\nLeeds\tUK\u{7}\r\n");
    assert_eq!(one.words(), "1 Main St Leeds UK");
    let mut many = area(&fonts, "");
    many.insert(&fonts, "1 Main St\r\nLeeds\rUK\n");
    assert_eq!(many.words(), "1 Main St\nLeeds\nUK\n");
}

#[test]
fn composing_is_one_change_and_shows_where_it_is() {
    let fonts = fonts();
    let mut e = field(&fonts, "I like tea");
    e.select(7, 10);
    let revision = e.revision();
    e.compose(&fonts, "お", Some(3..3));
    e.compose(&fonts, "おちゃ", None);
    assert_ne!(e.revision(), revision);
    assert_eq!(e.words(), "I like おちゃ");
    assert_eq!(e.composing(), Some(7..16));
    assert_eq!(e.caret(), None, "the keyboard hides it");
    let marked = e.places(e.composing().unwrap());
    assert_eq!(marked.len(), 1);
    assert!(marked[0].x > 30.0 && marked[0].width > 30.0, "{marked:?}");
    e.compose(&fonts, "お茶", Some(6..6));
    e.commit(&fonts);
    assert!(e.caret().is_some() && e.composing().is_none());
    assert_eq!(e.words(), "I like お茶");
    e.undo(&fonts);
    assert_eq!((e.words(), e.selected()), ("I like tea", 7..10));
    e.redo(&fonts);
    assert_eq!(e.words(), "I like お茶");
    // Given up, it leaves nothing of itself.
    e.compose(&fonts, "x", Some(1..1));
    e.compose(&fonts, "", None);
    assert_eq!((e.words(), e.composing()), ("I like お茶", None));
    assert!(e.caret().is_some());
    // A word that was there is taken up again.
    e.compose_again(&fonts, 2..6);
    e.compose(&fonts, "love", Some(4..4));
    e.commit(&fonts);
    assert_eq!(e.words(), "I love お茶");
    e.undo(&fonts);
    assert_eq!(e.words(), "I like お茶");
}

#[test]
fn places_are_counted_as_the_systems_do() {
    let fonts = fonts();
    let e = field(&fonts, "a🙂é設");
    let pairs = [(0, 0), (1, 1), (5, 3), (7, 4), (10, 5)];
    for (bytes, units) in pairs {
        assert_eq!(e.to_utf16(bytes), units);
        assert_eq!(e.from_utf16(units), bytes);
    }
    assert_eq!(e.from_utf16(2), 1, "inside the emoji is before it");
    assert_eq!(e.from_utf16(99), 10);
    assert_eq!(e.to_utf16(3), 1);
    assert_eq!(e.to_utf16(99), 5);
}

#[test]
fn a_selection_in_two_directions_is_drawn_where_it_is() {
    let fonts = fonts();
    let mut e = field(&fonts, "Name: حفظ now");
    // "me: ح", half of it read from the left and one letter from the right.
    e.select(2, 8);
    let parts = e.highlights();
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert!(parts[0].x + parts[0].width < parts[1].x, "{parts:?}");
    let (first, last) = e.handles();
    assert!(first.x < last.x);
    e.set_width(&fonts, 30.0);
    assert_eq!(e.selected(), 2..8);
}

/// Parley's own caret in two lines read from the right: at the start of the
/// first it stands on the second, and a point past the end of the first is the
/// start of the second. When this fails Parley has mended it, and what
/// `Editor` does in its place can be looked at again.
#[test]
fn parleys_caret_loses_a_line_read_from_the_right() {
    use parley::editing::Cursor;
    use parley::layout::Affinity;
    let mut fonts = parley::FontContext::new();
    let mut layouts = parley::LayoutContext::<()>::new();
    let words = "حفظ\nحفظ";
    let mut layout = layouts
        .ranged_builder(&mut fonts, words, 1.0, false)
        .build(words);
    layout.break_all_lines(None);
    let second = f64::from(layout.get(1).unwrap().metrics().block_min_coord);
    let start = Cursor::from_byte_index(&layout, 0, Affinity::Downstream);
    assert!(start.geometry(&layout, 0.0).y0 >= second);
    let past = Cursor::from_point(&layout, -5.0, 1.0);
    assert_eq!(past.index(), 7);
}

#[test]
fn a_text_of_a_book_is_typed_in_without_waiting() {
    let fonts = fonts();
    let mut e = area(
        &fonts,
        &"A line of a long text, as long as they are. ".repeat(450),
    );
    let start = std::time::Instant::now();
    for _ in 0..10 {
        e.insert(&fonts, "x");
        e.go(Go::Left, false);
    }
    let each = start.elapsed() / 20;
    println!("{} bytes: {each:?} a key", e.words().len());
    // Unoptimised, and so far from what it is.
    assert!(each.as_millis() < 500, "{each:?}");
}
