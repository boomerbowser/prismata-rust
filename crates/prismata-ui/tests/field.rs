//! A field a person types in (F-11): by a system's keyboard, by keys, by a
//! pointer and a finger, and by assistive technology. The keyboard here is
//! written out, and asks only what every system's bridge may ask.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::string_slice,
    clippy::ptr_arg,
    reason = "tests fail loudly, and a view is given its state as it is"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use accesskit_consumer::Tree as Heard;
use prismata_a11y::accesskit::{
    Action, ActionData, ActionRequest, NodeId, Role, TextPosition, TextSelection, TreeId,
};
use prismata_a11y::{Is, Reader, Takes};
use prismata_core::preferences::Preferences;
use prismata_text::typing::{Capitals, Content, Keys, Notice, Returns, Watch};
use prismata_text::{Change, Erase, Go, Typing};
use prismata_ui::access::{node_of, says, unheard};
use prismata_ui::act::{on_key, on_press, on_submit};
use prismata_ui::basic::{column, text};
use prismata_ui::field::{Clipboard, Shared, change_of, field};
use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
use prismata_ui::scroll::scroll;
use prismata_ui::{
    AnyView, ElementId, EventOutcome, Feel, Fonts, Guard, InputEvent, Key, KeyEvent, OnPanic, Root,
    Theme, View, Viewport,
};

type Screen<S> = Shared<S, AnyView<S>, fn(&mut S) -> AnyView<S>>;

const NARROW: Viewport = Viewport {
    width: 200.0,
    height: Some(300.0),
};

struct Bench<S: 'static> {
    screen: Screen<S>,
    fonts: Rc<Fonts>,
    now: Duration,
}

impl<S: 'static> Bench<S> {
    fn new(state: S, view: fn(&mut S) -> AnyView<S>) -> Self {
        Self::themed(state, view, Theme::new(Preferences::defaults()))
    }

    fn themed(state: S, view: fn(&mut S) -> AnyView<S>, theme: Theme) -> Self {
        let fonts = Rc::new(Fonts::bundled());
        let mut root = Root::with_theme(state, view, Guard::new(OnPanic::Propagate), theme);
        root.set_fonts(Rc::clone(&fonts));
        root.set_feel(Feel::Desktop);
        let bench = Self {
            screen: Shared::new(root),
            fonts,
            now: Duration::from_secs(1),
        };
        bench.draw();
        bench
    }

    fn draw(&self) {
        let mut root = self.screen.0.borrow_mut();
        for _ in 0..8 {
            root.lay_out(&NARROW, &*self.fonts);
            root.take_changes();
            if !root.needs_frame() {
                return;
            }
        }
        panic!("it never comes to rest");
    }

    fn root<R>(
        &self,
        does: impl FnOnce(&mut Root<S, AnyView<S>, fn(&mut S) -> AnyView<S>>) -> R,
    ) -> R {
        does(&mut self.screen.0.borrow_mut())
    }

    /// The fields there are, from the top.
    fn fields(&self) -> Vec<ElementId> {
        self.root(|root| {
            let mut found = Vec::new();
            let mut waiting: Vec<_> = root.element().into_iter().collect();
            while let Some(id) = waiting.pop() {
                found.extend(root.editor(id).map(|_| id));
                waiting.extend(root.tree().get(id).unwrap().children().iter().rev());
            }
            found
        })
    }

    fn focus(&self, at: usize) -> ElementId {
        let field = self.fields()[at];
        assert!(self.root(|root| root.set_focus(field)));
        field
    }

    fn does(&self, change: Change) -> bool {
        let did = self.screen.change(change);
        self.draw();
        did
    }

    fn types(&self, words: &str) {
        for c in words.chars() {
            self.does(insert(&c.to_string()));
        }
    }

    fn key(&mut self, key: Key, with: Modifiers) -> EventOutcome {
        self.now += Duration::from_secs(1);
        let now = self.now;
        let event = KeyEvent::down(key).with(with);
        let outcome = self.root(|root| {
            let outcome = root.input(&InputEvent::Key(event), now);
            let _ = root.input(&InputEvent::Key(event.up()), now);
            outcome
        });
        self.draw();
        outcome
    }

    fn pointer(&mut self, kind: PointerKind, phase: Phase, (x, y): (f64, f64), with: Modifiers) {
        self.now += Duration::from_millis(20);
        let event = InputEvent::Pointer(PointerEvent {
            id: 1,
            kind,
            phase,
            x,
            y,
            pressure: None,
            with,
        });
        let now = self.now;
        let _ = self.root(|root| root.input(&event, now));
        self.draw();
    }

    fn click(&mut self, at: (f64, f64)) {
        self.pointer(PointerKind::Mouse, DOWN, at, Modifiers::NONE);
        self.pointer(PointerKind::Mouse, UP, at, Modifiers::NONE);
    }

    fn words(&self) -> String {
        self.screen.words(0..usize::MAX)
    }

    fn selected(&self) -> String {
        self.screen
            .words(self.screen.standing().unwrap().selected())
    }

    /// The middle of the letter at a place.
    fn on(&self, at: usize) -> (f64, f64) {
        let place = self.screen.places(at..at + 1)[0];
        (place.x + place.width / 2.0, place.y + place.height / 2.0)
    }

    fn act(&self, node: NodeId, action: Action, data: Option<ActionData>) -> EventOutcome {
        let request = ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: node,
            data,
        };
        let outcome = self.root(|root| root.act(&request));
        self.draw();
        outcome
    }

    fn heard(&self) -> Heard {
        let update = self.root(|root| root.read(&mut Reader::new(), 1.0)).update;
        Heard::new(update.unwrap(), true)
    }
}

const DOWN: Phase = Phase::Down(Button::Primary);
const UP: Phase = Phase::Up(Button::Primary);
const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};
const META: Modifiers = Modifiers {
    meta: true,
    ..Modifiers::NONE
};
const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

fn insert(words: &str) -> Change {
    Change::Insert {
        words: words.to_owned(),
        over: None,
    }
}

fn compose(words: &str, at: usize) -> Change {
    Change::Compose {
        words: words.to_owned(),
        selected: Some(at..at),
        over: None,
    }
}

// ------------------------------------------------------------ whose words

#[derive(Debug, Default)]
struct Form {
    name: String,
    pin: String,
    notes: String,
    secret: String,
    sent: u32,
    asked: u32,
    fixed: bool,
}

fn form(s: &mut Form) -> AnyView<Form> {
    let name = field(&s.name, |s: &mut Form, words| words.clone_into(&mut s.name))
        .content(Content::Name)
        .read_only(s.fixed)
        .asks(s.asked);
    let pin = field(&s.pin, |s: &mut Form, words| {
        s.pin = words.chars().filter(char::is_ascii_digit).collect();
    })
    .content(Content::OneTimeCode)
    .most(4);
    let notes = field(&s.notes, |s: &mut Form, words| {
        words.clone_into(&mut s.notes);
    })
    .takes(Takes::Paragraphs);
    let secret = field(&s.secret, |s: &mut Form, words| {
        words.clone_into(&mut s.secret);
    })
    .takes(Takes::Password);
    let named = (
        says(name, Is::Field(Takes::Words)).named("Name"),
        says(pin, Is::Field(Takes::Number)).named("Code"),
        says(notes, Is::Field(Takes::Paragraphs)).named("Notes"),
        says(secret, Is::Field(Takes::Password)).named("Password"),
    );
    on_submit(scroll(column(named)), |s: &mut Form| s.sent += 1).any()
}

#[test]
fn the_words_are_the_applications() {
    let bench = Bench::new(Form::default(), form);
    assert_eq!(bench.screen.entry(), None);
    assert!(!bench.screen.change(insert("lost")));
    bench.focus(0);
    bench.types("Ann");
    assert_eq!(bench.root(|r| r.state().name.clone()), "Ann");
    // It says something else: the field shows that, and the caret stays.
    bench.does(Change::Go {
        to: Go::Left,
        extend: false,
    });
    bench.root(|r| r.update(|s| s.name = "Anna".into()));
    assert_eq!(bench.words(), "Anna");
    assert_eq!(bench.screen.standing().unwrap().focus, 2);
    // What it does not take is not there.
    bench.focus(1);
    bench.types("1a2b3456");
    assert_eq!(bench.words(), "1234");
    assert_eq!(bench.root(|r| r.state().pin.clone()), "1234");
    // The caret is after what was typed, and not at the start.
    assert_eq!(bench.screen.standing().unwrap().focus, 4);
    // Describing it again takes nothing back.
    bench.does(Change::SelectAll);
    bench.root(prismata_ui::Root::refresh);
    assert_eq!(bench.selected(), "1234");
}

#[test]
fn what_is_composed_is_shown_told_and_finished() {
    let bench = Bench::new(Form::default(), form);
    bench.focus(0);
    bench.types("a");
    for (words, at) in [("に", 1), ("にほん", 3), ("日本", 2)] {
        bench.does(compose(words, at));
        assert_eq!(bench.words(), format!("a{words}"));
        let now = bench.screen.standing().unwrap();
        assert_eq!(now.composing, Some(1..1 + at));
        assert_eq!(bench.root(|r| r.state().name.clone()), format!("a{words}"));
    }
    bench.does(insert("日本"));
    assert_eq!(bench.words(), "a日本");
    assert_eq!(bench.screen.standing().unwrap().composing, None);
    // Broken off, it leaves nothing.
    bench.does(compose("ご", 1));
    bench.does(compose("", 0));
    assert_eq!(bench.words(), "a日本");
    // A held key: the letter is replaced, and not added to (S-01 §4).
    bench.does(insert("e"));
    bench.does(Change::Insert {
        words: "é".into(),
        over: Some(3..4),
    });
    assert_eq!(bench.words(), "a日本é");
    // Words that are there are taken up again.
    bench.does(Change::ComposeAgain(1..3));
    bench.does(compose("にほん", 3));
    assert_eq!(bench.words(), "aにほんé");
    // The focus goes elsewhere, and it is finished as it is.
    bench.focus(2);
    bench.focus(0);
    let now = bench.screen.standing().unwrap();
    assert_eq!((now.composing, bench.words().as_str()), (None, "aにほんé"));
}

/// An application that changes what is typed waits for the keyboard to be done
/// with it: taking a letter away in the middle would break it off.
#[test]
fn an_application_does_not_break_a_composition_off() {
    fn loud(s: &mut String) -> AnyView<String> {
        field(s.as_str(), |s: &mut String, words| {
            *s = words.to_uppercase();
        })
        .any()
    }
    let bench = Bench::new(String::new(), loud);
    bench.focus(0);
    bench.types("a");
    assert_eq!(bench.words(), "A");
    bench.does(compose("e", 1));
    bench.does(compose("ee", 2));
    assert_eq!(bench.words(), "Aee");
    assert_eq!(bench.root(|r| r.state().clone()), "AEE");
    bench.does(Change::Finish);
    assert_eq!(bench.words(), "AEE");
    bench.does(compose("é", 1));
    bench.does(insert("é"));
    assert_eq!(bench.words(), "AEEÉ");
}

/// Things that are easy to leave out, each by itself.
#[test]
fn small_things_about_words() {
    fn view((words, most): &mut (String, usize)) -> AnyView<(String, usize)> {
        field(words.as_str(), |s: &mut (String, usize), w| {
            w.clone_into(&mut s.0);
        })
        .most(*most)
        .any()
    }
    let bench = Bench::new((String::new(), 20), view);
    bench.focus(0);
    bench.types("abc");
    // What the application says instead waits for all of a composition.
    bench.does(compose("de", 2));
    bench.root(|r| r.update(|s| s.0 = "new".into()));
    bench.does(Change::Select {
        anchor: 4,
        focus: 4,
    });
    assert_eq!(bench.words(), "abcde");
    bench.does(Change::Finish);
    assert_eq!(bench.words(), "new");
    // What is cut is gone, and is what comes back.
    bench.does(Change::SelectAll);
    assert!(bench.does(Change::Cut));
    assert_eq!(bench.words(), "");
    bench.does(Change::Paste);
    assert_eq!(bench.words(), "new");
    // What it takes is less now.
    bench.root(|r| r.update(|s| s.1 = 4));
    bench.types("er");
    assert_eq!(bench.words(), "newe");
    bench.root(|r| r.update(|s| s.1 = 20));
    // The keyboard's own Return finishes, too.
    bench.does(compose("st", 2));
    assert!(!bench.does(Change::Return), "nothing here sends");
    let now = bench.screen.standing().unwrap();
    assert_eq!((now.composing, bench.words().as_str()), (None, "newest"));
    // Said to be in place of the very words that are composed, it goes on with
    // them: one change is taken back, and not two.
    bench.does(compose("a", 1));
    bench.does(Change::Compose {
        words: "ab".into(),
        selected: None,
        over: Some(6..7),
    });
    bench.does(Change::Finish);
    assert_eq!(bench.words(), "newestab");
    assert!(bench.does(Change::Undo));
    assert_eq!(bench.words(), "newest");
}

/// Android's contract: what is composed is not erased by it, and goes on.
#[test]
fn what_is_composed_goes_on_when_words_around_it_are_erased() {
    let mut bench = Bench::new(Form::default(), form);
    bench.focus(0);
    bench.types("abcd");
    bench.does(Change::Select {
        anchor: 2,
        focus: 2,
    });
    let compose = |words: &str| Change::Compose {
        words: words.into(),
        selected: Some(1..1),
        over: None,
    };
    bench.does(compose("xy"));
    bench.does(Change::EraseAround {
        before: 1,
        after: 1,
    });
    assert_eq!(bench.words(), "axyd");
    let now = bench.screen.standing().unwrap();
    assert_eq!((now.composing, now.focus), (Some(1..3), 2));
    bench.does(compose(""));
    assert_eq!(bench.words(), "ad");
    bench.does(Change::Undo);
    assert_eq!(bench.words(), "axyd");
}

#[test]
fn a_keyboard_erases_around_and_counts_as_systems_do() {
    let mut bench = Bench::new(Form::default(), form);
    bench.focus(0);
    bench.types("ab🍵cd");
    bench.does(Change::Select {
        anchor: 4,
        focus: 4,
    });
    bench.does(Change::EraseAround {
        before: 2,
        after: 1,
    });
    assert_eq!(bench.words(), "abd");
    assert_eq!(bench.screen.standing().unwrap().focus, 2);
    // A letter that is two for the system is not cut in half.
    bench.does(Change::Compose {
        words: "🍵x".into(),
        selected: Some(2..3),
        over: None,
    });
    let now = bench.screen.standing().unwrap();
    assert_eq!((now.composing.clone(), now.selected()), (Some(2..5), 4..5));
    // A caret that a system puts inside a letter is before it.
    bench.does(Change::Compose {
        words: "🍵x".into(),
        selected: Some(1..1),
        over: None,
    });
    assert_eq!(bench.screen.standing().unwrap().focus, 2);
    // A press elsewhere finishes what is composed, and is not lost.
    let first = bench.on(0);
    bench.click((first.0 - 1.0, first.1));
    let now = bench.screen.standing().unwrap();
    assert_eq!((now.composing, now.focus), (None, 0));
    assert_eq!(bench.root(|r| r.state().name.clone()), "ab🍵xd");
    // Two presses in one place are only a double one when they are close.
    bench.now += Duration::from_secs(5);
    bench.click(first);
    bench.now += Duration::from_secs(5);
    bench.click(first);
    assert_eq!(bench.selected(), "");
    let last = bench.on(5);
    bench.click(last);
    assert_eq!(bench.selected(), "", "it was elsewhere");
}

/// Review focus 1: the graphics device is lost while a field holds composed
/// text. All that is drawn is made anew, and nothing that was typed is.
#[test]
fn composed_text_outlives_everything_that_is_drawn() {
    let mut bench = Bench::new(Form::default(), form);
    bench.focus(2);
    bench.types("Tea and ");
    bench.does(compose("おちゃ", 2));
    let before = bench.screen.standing();
    let field = bench.root(|r| r.focus());
    // Other faces, another window and another theme, as after a loss, a turn
    // and a night.
    bench.fonts = Rc::new(Fonts::new());
    bench.root(|root| {
        root.set_fonts(Rc::clone(&bench.fonts));
        root.set_theme(Theme::new(Preferences::defaults()).right_to_left(true));
        let wide = Viewport {
            width: 900.0,
            height: Some(200.0),
        };
        root.lay_out(&wide, &*bench.fonts);
        root.refresh();
        root.take_changes();
    });
    bench.draw();
    assert_eq!(bench.screen.standing(), before);
    assert_eq!(bench.words(), "Tea and おちゃ");
    assert_eq!(bench.root(|r| r.focus()), field);
    bench.does(insert("お茶"));
    assert_eq!(bench.root(|r| r.state().notes.clone()), "Tea and お茶");
}

#[test]
fn what_can_only_be_read_is_not_changed() {
    let state = Form {
        name: "Ann".into(),
        fixed: true,
        ..Form::default()
    };
    let mut bench = Bench::new(state, form);
    bench.focus(0);
    assert!(bench.screen.entry().unwrap().read_only);
    for change in [
        insert("x"),
        compose("x", 1),
        Change::Erase(Erase::Back),
        Change::Cut,
        Change::Paste,
        Change::Undo,
    ] {
        assert!(!bench.does(change.clone()), "{change:?}");
    }
    let _ = bench.key(Key::Backspace, Modifiers::NONE);
    assert!(bench.does(Change::SelectAll));
    assert!(bench.does(Change::Copy));
    assert_eq!(
        (bench.words().as_str(), bench.selected().as_str()),
        ("Ann", "Ann")
    );
    // It can be written in again, and what was copied is what comes.
    bench.root(|r| r.update(|s| s.fixed = false));
    bench.does(Change::Go {
        to: Go::End,
        extend: false,
    });
    bench.does(Change::Paste);
    assert_eq!(bench.words(), "AnnAnn");
}

#[test]
fn nothing_of_a_password_is_told() {
    let bench = Bench::new(Form::default(), form);
    bench.focus(3);
    let entry = bench.screen.entry().unwrap();
    assert!(entry.secret && !entry.corrects);
    bench.types("h🍵i");
    assert_eq!(bench.root(|r| r.state().secret.clone()), "h🍵i");
    // As long as it is, or the system's counting would be wrong.
    assert_eq!(bench.words(), "••••");
    bench.does(Change::SelectAll);
    assert!(!bench.does(Change::Copy));
    assert!(!bench.does(Change::Cut));
    let screen = bench.root(|r| r.screen(1.0));
    assert!(!format!("{screen:?}").contains('h') || !format!("{screen}").contains("h🍵"));
    let told = format!("{:?}", screen.nodes);
    assert!(!told.contains('🍵') && told.contains("•••"), "{told}");
    assert!(!format!("{:?}", bench.screen).contains('🍵'));
}

/// Someone asked to see it. They can, and nobody else learns of it.
#[test]
fn a_password_that_is_shown_is_theirs_alone() {
    fn view((words, shown): &mut (String, bool)) -> AnyView<(String, bool)> {
        field(words.as_str(), |s: &mut (String, bool), w| {
            w.clone_into(&mut s.0);
        })
        .takes(Takes::Password)
        .shown(*shown)
        .any()
    }
    let bench = Bench::new((String::new(), false), view);
    let id = bench.focus(0);
    bench.types("h🍵i");
    let aloud = |bench: &Bench<(String, bool)>| {
        let heard = bench.heard();
        let state = heard.state();
        let node = state.node_by_tree_local_id(node_of(id), TreeId::ROOT);
        node.unwrap().value().unwrap()
    };
    let hidden = |text: String| !text.contains('🍵');
    for shown in [false, true, false] {
        bench.root(|r| r.update(|s| s.1 = shown));
        bench.draw();
        bench.does(Change::SelectAll);
        assert_eq!(bench.does(Change::Copy), shown);
        assert_eq!(hidden(aloud(&bench)), !shown);
        // The keyboard is told of a password, and of dots.
        assert!(bench.screen.entry().unwrap().secret);
        assert_eq!(bench.words(), "••••");
        assert!(hidden(bench.root(|r| format!("{:?}", r.tree()))));
        assert!(hidden(bench.root(|r| format!("{:?}", r.editor(id)))));
        assert!(hidden(format!("{:?}", bench.screen)));
    }
}

// ------------------------------------------------------------------- keys

#[test]
fn each_system_has_its_own_keys() {
    use Go::{
        End, Left, LineEnd, LineStart, ParagraphStart, Right, Start, Up, WordLeft, WordRight,
    };
    let go = |to| Some(Change::Go { to, extend: false });
    let on = |to| Some(Change::Go { to, extend: true });
    let erase = |e| Some(Change::Erase(e));
    let none = Modifiers::NONE;
    let shifted = |with: Modifiers| Modifiers {
        shift: true,
        ..with
    };
    let c = Key::Char;
    let mac = [
        (Key::Left, none, go(Left)),
        (Key::Right, shifted(none), on(Right)),
        (Key::Left, ALT, go(WordLeft)),
        (Key::Left, META, go(LineStart)),
        (Key::Right, shifted(META), on(LineEnd)),
        (Key::Up, META, go(Start)),
        (Key::Up, ALT, go(ParagraphStart)),
        (Key::Up, none, go(Up)),
        (Key::Left, CONTROL, None),
        (Key::Home, none, None),
        (Key::Backspace, ALT, erase(Erase::WordBack)),
        (Key::Backspace, META, erase(Erase::LineBack)),
        (Key::Delete, none, erase(Erase::Forward)),
        (c('a'), META, Some(Change::SelectAll)),
        (c('a'), CONTROL, None),
        (c('z'), shifted(META), Some(Change::Redo)),
        (c('y'), META, None),
        (c('v'), META, Some(Change::Paste)),
        (c('a'), none, None),
    ];
    let other = [
        (Key::Left, none, go(Left)),
        (Key::Right, CONTROL, go(WordRight)),
        (Key::Right, shifted(CONTROL), on(WordRight)),
        (Key::Home, none, go(LineStart)),
        (Key::End, CONTROL, go(End)),
        (Key::Up, none, None),
        (Key::Left, ALT, None),
        (Key::Left, META, None),
        (Key::Backspace, CONTROL, erase(Erase::WordBack)),
        (Key::Delete, shifted(none), Some(Change::Cut)),
        (c('X'), CONTROL, Some(Change::Cut)),
        (c('y'), CONTROL, Some(Change::Redo)),
        (c('c'), META, None),
        (Key::Tab, none, None),
        (Key::Enter, none, None),
    ];
    for (feel, keys) in [(Feel::Mac, &mac[..]), (Feel::Desktop, &other[..])] {
        for (key, with, wanted) in keys {
            let event = KeyEvent::down(*key).with(*with);
            assert_eq!(
                change_of(&event, feel, false),
                *wanted,
                "{key:?} {with:?} {feel:?}"
            );
        }
    }
    let enter = KeyEvent::down(Key::Enter);
    assert_eq!(change_of(&enter, Feel::Desktop, true), Some(Change::Return));
    let up = KeyEvent::down(Key::Up);
    assert_eq!(change_of(&up, Feel::Desktop, true), go(Up));
}

#[test]
fn keys_edit_send_and_go_on() {
    let mut bench = Bench::new(Form::default(), form);
    let none = Modifiers::NONE;
    let _ = bench.key(Key::Tab, none);
    bench.types("one two");
    assert_eq!(bench.key(Key::Left, none), EventOutcome::Handled);
    let _ = bench.key(Key::Backspace, CONTROL);
    assert_eq!(bench.words(), "one o");
    // A letter is the system's to say, and does nothing here by itself.
    assert_eq!(bench.key(Key::Char('q'), none), EventOutcome::Ignored);
    // An arrow that has nowhere to go is the field's all the same.
    let _ = bench.key(Key::Home, none);
    assert_eq!(bench.key(Key::Left, none), EventOutcome::Handled);
    // Return sends what is composed with it, once.
    let _ = bench.key(Key::End, none);
    bench.does(compose("ka", 2));
    let _ = bench.key(Key::Enter, none);
    assert_eq!(
        bench.root(|r| (r.state().sent, r.state().name.clone())),
        (1, "one oka".into())
    );
    assert_eq!(bench.screen.standing().unwrap().composing, None);
    // So does the keyboard's own.
    assert!(bench.does(Change::Return));
    assert_eq!(bench.root(|r| r.state().sent), 2);
    // Tab comes back to all of it, and what is typed takes its place.
    let _ = bench.key(Key::Tab, none);
    let _ = bench.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(bench.selected(), "one oka");
    // In a field of many lines both begin a line, and nothing is selected.
    bench.focus(2);
    bench.types("a");
    let _ = bench.key(Key::Enter, none);
    bench.does(Change::Return);
    bench.types("b");
    assert_eq!(
        bench.root(|r| (r.state().notes.clone(), r.state().sent)),
        ("a\n\nb".into(), 2)
    );
    let _ = bench.key(Key::Tab, none);
    let _ = bench.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(bench.selected(), "");
}

#[test]
fn what_is_around_a_field_hears_its_keys_first() {
    fn view(s: &mut Form) -> AnyView<Form> {
        let name = field(&s.name, |s: &mut Form, words| words.clone_into(&mut s.name));
        on_key(name, |s: &mut Form, key: KeyEvent| {
            if key.key == Key::Down {
                s.sent += 1;
                return EventOutcome::Handled;
            }
            EventOutcome::Ignored
        })
        .any()
    }
    let mut bench = Bench::new(Form::default(), view);
    bench.focus(0);
    bench.types("ab");
    let _ = bench.key(Key::Down, Modifiers::NONE);
    assert_eq!(bench.root(|r| r.state().sent), 1);
    let _ = bench.key(Key::Left, Modifiers::NONE);
    assert_eq!(bench.screen.standing().unwrap().focus, 1);
}

// ----------------------------------------------------- pointers and fingers

#[test]
fn a_mouse_points_drags_and_goes_by_words() {
    let state = Form {
        notes: "One two three.\nFour five".into(),
        ..Form::default()
    };
    let mut bench = Bench::new(state, form);
    bench.focus(2);
    let (one, two, five) = (bench.on(1), bench.on(5), bench.on(21));
    bench.root(prismata_ui::Root::blur);
    bench.click(two);
    assert_eq!(bench.root(|r| r.focus()), Some(bench.fields()[2]));
    assert!((4..=6).contains(&bench.screen.standing().unwrap().focus));
    bench.click(two);
    assert_eq!(bench.selected(), "two");
    bench.click(two);
    assert_eq!(bench.selected().trim_end(), "One two three.");
    // After a while the first is the first again.
    bench.now += Duration::from_secs(2);
    bench.click(one);
    assert_eq!(bench.selected(), "");
    // With Shift it goes on from there.
    bench.pointer(PointerKind::Mouse, DOWN, five, Modifiers::SHIFT);
    bench.pointer(PointerKind::Mouse, UP, five, Modifiers::SHIFT);
    assert!(
        bench.selected().contains("two three.\nFour"),
        "{:?}",
        bench.selected()
    );
    // A drag from the middle of a word.
    bench.now += Duration::from_secs(2);
    bench.pointer(PointerKind::Mouse, DOWN, one, Modifiers::NONE);
    bench.pointer(PointerKind::Mouse, Phase::Move, two, Modifiers::NONE);
    let part = bench.selected();
    assert!(part.starts_with(['n', 'e']) && part.len() < 6, "{part:?}");
    bench.pointer(PointerKind::Mouse, UP, two, Modifiers::NONE);
    bench.pointer(PointerKind::Mouse, Phase::Move, five, Modifiers::NONE);
    assert_eq!(bench.selected(), part, "it is up, and drags nothing");
    // A menu is about what is selected, or about the word it is asked for on.
    let menu = Phase::Down(Button::Secondary);
    bench.now += Duration::from_secs(2);
    bench.pointer(PointerKind::Mouse, menu, five, Modifiers::NONE);
    assert_eq!(bench.selected(), "five");
    bench.pointer(PointerKind::Mouse, menu, five, Modifiers::NONE);
    assert_eq!(bench.selected(), "five");
}

#[test]
fn a_finger_taps_rests_and_scrolls() {
    let state = Form {
        name: "One two three".into(),
        ..Form::default()
    };
    let mut bench = Bench::new(state, form);
    bench.focus(0);
    let (one, two, three) = (bench.on(1), bench.on(5), bench.on(10));
    bench.root(prismata_ui::Root::blur);
    let finger = PointerKind::Touch;
    let none = Modifiers::NONE;
    bench.pointer(finger, DOWN, two, none);
    assert_eq!(bench.root(|r| r.focus()), None, "it may be going to scroll");
    bench.pointer(finger, UP, two, none);
    assert!((4..=6).contains(&bench.screen.standing().unwrap().focus));
    bench.pointer(finger, DOWN, two, none);
    bench.pointer(finger, UP, two, none);
    assert_eq!(bench.selected(), "two");
    // One that rests has the word, and more of them as it goes on.
    bench.now += Duration::from_secs(2);
    bench.pointer(finger, DOWN, one, none);
    let wakes = bench.root(|r| r.wakes()).unwrap();
    bench.now = wakes;
    bench.root(|r| r.advance(wakes));
    assert_eq!(bench.selected(), "One");
    bench.pointer(finger, Phase::Move, three, none);
    assert_eq!(bench.selected(), "One two three");
    bench.pointer(finger, UP, three, none);
    assert_eq!(bench.selected(), "One two three");
    assert_eq!(bench.root(|r| r.wakes()), None);
}

/// An iPhone selects by itself in the field that has the focus, with its own
/// handles and menu. The first tap is still the library's: it gives the focus.
#[test]
fn an_iphone_selects_by_itself() {
    let state = Form {
        name: "One two three".into(),
        ..Form::default()
    };
    let mut bench = Bench::new(state, form);
    bench.root(|r| r.set_feel(Feel::Ios));
    bench.focus(0);
    let (two, three) = (bench.on(5), bench.on(10));
    bench.root(prismata_ui::Root::blur);
    let (finger, none) = (PointerKind::Touch, Modifiers::NONE);
    bench.pointer(finger, DOWN, two, none);
    bench.pointer(finger, UP, two, none);
    let at = bench.screen.standing().unwrap().focus;
    assert!((4..=6).contains(&at));
    // From here on every tap and every hold is the system's.
    bench.pointer(finger, DOWN, two, none);
    bench.pointer(finger, UP, two, none);
    assert_eq!(bench.selected(), "");
    bench.now += Duration::from_secs(2);
    bench.pointer(finger, DOWN, three, none);
    bench.now += Duration::from_secs(2);
    let now = bench.now;
    bench.root(|r| r.advance(now));
    bench.pointer(finger, UP, three, none);
    assert_eq!(
        (
            bench.selected().as_str(),
            bench.screen.standing().unwrap().focus
        ),
        ("", at)
    );
}

// --------------------------------------------------------------- where it is

/// A line that is longer than its room goes along with the caret, whichever way
/// it is read, and the caret is always in it.
#[test]
fn a_long_line_follows_its_caret() {
    fn one(s: &mut String) -> AnyView<String> {
        field(s.as_str(), |s: &mut String, words| words.clone_into(s)).any()
    }
    for (words, turned) in [
        ("The quick brown fox jumps over the lazy dog", false),
        ("نص طويل جدا لا يتسع له هذا الحقل الضيق على الشاشة", true),
        ("The quick brown fox jumps over the lazy dog", true),
    ] {
        let theme = Theme::new(Preferences::defaults()).right_to_left(turned);
        let bench = Bench::themed(String::new(), one, theme);
        let field = bench.focus(0);
        let seen = |bench: &Bench<String>| {
            let at = bench.screen.standing().unwrap().focus;
            let caret = bench.screen.caret(at).unwrap();
            assert!((-0.01..=198.01).contains(&caret.x), "{caret:?} in {words}");
            bench.root(|r| r.editor(field).unwrap().1)
        };
        for word in words.split_inclusive(' ') {
            bench.does(insert(word));
            seen(&bench);
        }
        let end = seen(&bench);
        // Before the next frame, too: the system asks at once.
        let now = bench.screen.standing().unwrap().focus;
        bench.screen.change(insert(" and on and on"));
        let caret = bench.screen.caret(now + 14).unwrap();
        assert!((-0.01..=198.01).contains(&caret.x), "{caret:?}");
        bench.screen.change(Change::Erase(Erase::Back));
        // What is seen at a place is what a press there comes to.
        let on = bench.on(now + 12);
        assert!((0.0..=200.0).contains(&on.0), "{on:?}");
        let near = bench.screen.nearest(on).unwrap();
        assert!((now + 12..=now + 13).contains(&near), "{near} {now}");
        bench.does(Change::Go {
            to: Go::Start,
            extend: false,
        });
        let start = seen(&bench);
        assert!((end - start).abs() > 50.0, "{start} {end}");
        for _ in 0..words.chars().count() {
            let to = if turned { Go::Left } else { Go::Right };
            bench.does(Change::Go { to, extend: false });
            seen(&bench);
        }
        // What is left when most of it is gone fills the room again.
        bench.does(Change::SelectAll);
        bench.does(insert("ab"));
        assert!(seen(&bench).abs() < 0.01);
        // A press on what is seen is a press on it.
        let place = bench.screen.places(1..2)[0];
        let middle = (place.x + place.width / 2.0 - 1.0, place.y + 5.0);
        assert!((1..=2).contains(&bench.screen.nearest(middle).unwrap()));
    }
}

#[test]
fn a_field_grows_with_its_words_and_the_caret_stays_in_view() {
    let bench = Bench::new(Form::default(), form);
    let id = bench.focus(2);
    let tall = |bench: &Bench<Form>| bench.root(|r| r.tree().in_window(id).height);
    let one = tall(&bench);
    for n in 0..30 {
        bench.types("word ");
        bench.does(Change::Return);
        let at = bench.screen.standing().unwrap().focus;
        let caret = bench.screen.caret(at).unwrap();
        assert!(
            caret.y > -0.01 && caret.y + caret.height < 300.01,
            "{n} {caret:?}"
        );
    }
    assert!(
        (tall(&bench) - one * 31.0).abs() < 1.0,
        "{} {one}",
        tall(&bench)
    );
    bench.does(Change::SelectAll);
    bench.does(Change::Erase(Erase::Back));
    assert!((tall(&bench) - one).abs() < 0.01);
}

// ------------------------------------------------------ what a system is told

#[test]
fn a_system_is_told_what_it_did_not_do_itself() {
    let bench = Bench::new(Form::default(), form);
    let mut watch = Watch::new();
    assert_eq!(watch.look(&bench.screen), []);
    bench.focus(0);
    let told = watch.look(&bench.screen);
    let [Notice::Began(entry), Notice::Moved(_)] = told[..] else {
        panic!("{told:?}")
    };
    assert_eq!(entry.content, Some(Content::Name));
    assert_eq!(entry.capitals, Capitals::Words);
    // It types: the caret moves, and that is all that is news.
    bench.does(insert("a"));
    watch.knows(&bench.screen);
    let told = watch.look(&bench.screen);
    assert!(matches!(told[..], [Notice::Moved(_)]), "{told:?}");
    assert_eq!(watch.look(&bench.screen), []);
    // While it composes, its window stays where it began.
    bench.does(compose("に", 1));
    watch.knows(&bench.screen);
    watch.look(&bench.screen);
    bench.does(compose("にほん", 3));
    watch.knows(&bench.screen);
    assert_eq!(watch.look(&bench.screen), []);
    bench.does(insert("日本"));
    watch.knows(&bench.screen);
    watch.look(&bench.screen);
    // The person moves the caret with a key, and the application writes.
    bench.does(Change::Go {
        to: Go::Left,
        extend: false,
    });
    let told = watch.look(&bench.screen);
    assert!(
        matches!(told[..], [Notice::Selected(_), Notice::Moved(_)]),
        "{told:?}"
    );
    bench.root(|r| r.update(|s| s.name = "Bo".into()));
    bench.draw();
    let told = watch.look(&bench.screen);
    assert!(matches!(told[0], Notice::Words(_)), "{told:?}");
    // Another field asks for another keyboard, and none for none.
    bench.focus(1);
    watch.knows(&bench.screen);
    let told = watch.look(&bench.screen);
    let Notice::Began(entry) = &told[0] else {
        panic!("{told:?}")
    };
    assert_eq!(entry.keys, Keys::Digits);
    bench.root(prismata_ui::Root::blur);
    assert_eq!(watch.look(&bench.screen), [Notice::Ended]);
    assert_eq!(watch.look(&bench.screen), []);
}

/// Two fields that ask for the same are two, and one that asks for something
/// else is another for the system.
#[test]
fn a_system_is_told_of_every_field() {
    fn two(s: &mut (String, String, bool)) -> AnyView<(String, String, bool)> {
        let one = field(s.0.as_str(), |s: &mut (String, String, bool), w| {
            w.clone_into(&mut s.0);
        });
        let other = field(s.1.as_str(), |s: &mut (String, String, bool), w| {
            w.clone_into(&mut s.1);
        });
        column((one.read_only(s.2), other)).any()
    }
    let bench = Bench::new((String::new(), String::new(), false), two);
    let mut watch = Watch::new();
    let began = |watch: &mut Watch| {
        let told = watch.look(&bench.screen);
        matches!(told.first(), Some(Notice::Began(_)))
    };
    bench.focus(0);
    assert!(began(&mut watch));
    bench.focus(1);
    // As when it typed into the first, and the second took the focus from that.
    watch.knows(&bench.screen);
    assert!(began(&mut watch));
    bench.focus(0);
    assert!(began(&mut watch) && !began(&mut watch));
    bench.root(|r| r.update(|s| s.2 = true));
    assert!(began(&mut watch) && !began(&mut watch));
}

#[test]
fn a_field_says_what_keyboard_it_wants() {
    let of = |takes| field("", |(): &mut (), _| {}).takes(takes);
    assert_eq!(of(Takes::Search).entry().returns, Returns::Search);
    let email = of(Takes::Email).entry();
    assert_eq!(
        (email.keys, email.capitals, email.corrects),
        (Keys::Email, Capitals::None, false)
    );
    assert!(of(Takes::Words).entry().corrects);
    let password = of(Takes::Password);
    assert!(password.entry().secret && !password.entry().corrects);
    assert!(
        password.shown(true).entry().secret,
        "it is still a password"
    );
    let next = of(Takes::Words).returns(Returns::Next).entry();
    assert_eq!(next.returns, Returns::Next);
    let secret = field("h🍵", |(): &mut (), _| {}).takes(Takes::Password);
    assert!(!format!("{secret:?}").contains('🍵'));
}

/// The system may ask while the library is at work.
#[test]
fn a_question_at_the_wrong_moment_has_no_answer_and_does_no_harm() {
    struct Curious(RefCell<Option<Screen<Form>>>, RefCell<Vec<bool>>);
    impl Clipboard for Curious {
        fn words(&self) -> Option<String> {
            let screen = self.0.borrow();
            let screen = screen.as_ref()?;
            let quiet = screen.entry().is_none()
                && screen.standing().is_none()
                && !screen.change(insert("x"))
                && screen.words(0..9).is_empty()
                && screen.caret(0).is_none();
            self.1.borrow_mut().push(quiet);
            Some("pasted".into())
        }
        fn put(&self, _: &str) {}
    }
    let bench = Bench::new(Form::default(), form);
    let board = Rc::new(Curious(
        RefCell::new(Some(bench.screen.clone())),
        RefCell::default(),
    ));
    bench.root(|r| r.set_clipboard(Rc::clone(&board) as Rc<dyn Clipboard>));
    bench.focus(0);
    bench.does(Change::Paste);
    assert_eq!(*board.1.borrow(), [true]);
    assert_eq!(bench.words(), "pasted");
    board.0.borrow_mut().take();
}

// -------------------------------------------------------------- read aloud

#[test]
fn a_screen_reader_reads_and_edits_letter_by_letter() {
    let bench = Bench::new(Form::default(), form);
    let field = bench.focus(2);
    let words = "Tea نعناع 日本 👩‍👩‍👧 é\nTwo lines that go on for long";
    bench.does(insert(words));
    assert_eq!(bench.root(|r| unheard(r.tree(), r.element().unwrap())), []);
    let id = node_of(field);
    let heard = bench.heard();
    let state = heard.state();
    let node = state.node_by_tree_local_id(id, TreeId::ROOT).unwrap();
    assert_eq!(node.role(), Role::MultilineTextInput);
    assert_eq!(node.label().as_deref(), Some("Notes"));
    assert!(node.supports_text_ranges());
    assert_eq!(node.document_range().text(), words);
    // Every letter by itself, as a person counts them, and where it stands.
    let mut at = node.document_range().start();
    let mut letters = Vec::new();
    while !at.is_document_end() {
        let mut range = at.to_degenerate_range();
        range.set_end(at.forward_to_character_end());
        letters.push(range.text());
        let boxes = range.bounding_boxes();
        assert!(!boxes.is_empty(), "{:?}", range.text());
        at = at.forward_to_character_end();
    }
    assert_eq!(letters.concat(), words);
    assert!(letters.contains(&"👩‍👩‍👧".to_owned()) && letters.contains(&"é".to_owned()));
    // Letters that are read from the right stand from right to left.
    let place = |at: usize| {
        let start = node.text_position_from_global_utf16_index(at).unwrap();
        let mut range = start.to_degenerate_range();
        range.set_end(start.forward_to_character_end());
        (range.text(), range.bounding_boxes()[0].x0)
    };
    let (first, last) = (place(4), place(8));
    assert_eq!((first.0.as_str(), last.0.as_str()), ("ن", "ع"));
    assert!(first.1 > last.1, "{first:?} {last:?}");
    // By words.
    let start = node.document_range().start();
    let mut word = start.to_degenerate_range();
    word.set_end(start.forward_to_word_end());
    assert_eq!(word.text().trim(), "Tea");

    // By the lines that are seen, of which one ends without a return.
    let mut lines = Vec::new();
    let mut at = node.document_range().start();
    for _ in 0..3 {
        let mut line = at.to_degenerate_range();
        line.set_end(at.forward_to_line_end());
        lines.push(line.text());
        at = at.forward_to_line_start();
    }
    assert_eq!(lines[0].trim_end(), words.lines().next().unwrap());
    assert!(
        lines[1].starts_with("Two") && lines[1].len() < 29,
        "{lines:?}"
    );
    assert!(lines[2].ends_with("long"), "{lines:?}");

    // It selects what it was told of.
    let screen = bench.root(|r| r.screen(1.0));
    let first = screen.nodes[&id].children()[0];
    let place = |character_index| TextPosition {
        node: first,
        character_index,
    };
    let to = |a, b| {
        Some(ActionData::SetTextSelection(TextSelection {
            anchor: place(a),
            focus: place(b),
        }))
    };
    assert_eq!(
        bench.act(id, Action::SetTextSelection, to(0, 3)),
        EventOutcome::Handled
    );
    assert_eq!(bench.selected(), "Tea");
    let told = bench.root(|r| r.screen(1.0)).nodes[&id]
        .text_selection()
        .copied();
    assert_eq!(
        told,
        Some(TextSelection {
            anchor: place(0),
            focus: place(3)
        })
    );
    let value = |w: &str| Some(ActionData::Value(w.into()));
    let _ = bench.act(id, Action::ReplaceSelectedText, value("Hot"));
    assert!(bench.words().starts_with("Hot نعناع"));
    let _ = bench.act(id, Action::SetValue, value("All new"));
    assert_eq!(bench.root(|r| r.state().notes.clone()), "All new");
    // A place in another field is none in this.
    let other = bench.root(|r| r.screen(1.0)).nodes[&node_of(bench.fields()[0])].children()[0];
    let wrong = TextPosition {
        node: other,
        character_index: 0,
    };
    let data = ActionData::SetTextSelection(TextSelection {
        anchor: wrong,
        focus: wrong,
    });
    assert_eq!(
        bench.act(id, Action::SetTextSelection, Some(data)),
        EventOutcome::Ignored
    );
}

// ------------------------------------------------------------- any typing

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides as u64).unwrap()
    }
}

const PIECES: [&str; 12] = [
    "a",
    "b ",
    "نع",
    "日本",
    "👩‍👩‍👧",
    "é",
    "\n",
    " ",
    "word",
    "\u{301}",
    "🇯🇵",
    "",
];

fn some(dice: &mut Dice) -> Change {
    let words = |dice: &mut Dice| {
        let count = dice.roll(4);
        (0..count)
            .map(|_| PIECES[dice.roll(12)])
            .collect::<String>()
    };
    let place = |dice: &mut Dice| dice.roll(40);
    let range = |dice: &mut Dice| {
        let (a, b) = (place(dice), place(dice));
        a.min(b)..a.max(b)
    };
    match dice.roll(16) {
        0..=3 => Change::Insert {
            words: words(dice),
            over: (dice.roll(3) == 0).then(|| range(dice)),
        },
        4..=6 => Change::Compose {
            words: words(dice),
            selected: (dice.roll(4) != 0).then(|| range(dice)),
            over: (dice.roll(4) == 0).then(|| range(dice)),
        },
        7 => Change::ComposeAgain(range(dice)),
        8 => Change::Finish,
        9 => Change::Select {
            anchor: place(dice),
            focus: place(dice),
        },
        10 => Change::Erase([Erase::Back, Erase::Forward, Erase::WordBack][dice.roll(3)]),
        11 => Change::EraseAround {
            before: dice.roll(5),
            after: dice.roll(5),
        },
        12 => Change::Go {
            to: [
                Go::Left,
                Go::Right,
                Go::Up,
                Go::Down,
                Go::LineEnd,
                Go::WordLeft,
            ][dice.roll(6)],
            extend: dice.roll(2) == 0,
        },
        13 => [Change::Undo, Change::Redo][dice.roll(2)].clone(),
        14 => [Change::Copy, Change::Cut, Change::Paste][dice.roll(3)].clone(),
        _ => Change::Return,
    }
}

/// Whatever a keyboard does, what is shown, what the application has, what the
/// system is told and what is read aloud are one and the same.
fn random_typing(seed: u64) {
    let mut dice = Dice(seed);
    for round in 0..12 {
        let bench = Bench::new(Form::default(), form);
        let which = [0, 2, 2, 3][dice.roll(4)];
        let field = bench.focus(which);
        let mut reader = Reader::new();
        let first = bench.root(|r| r.read(&mut reader, 1.0)).update.unwrap();
        let mut heard = Heard::new(first, true);
        for step in 0..60 {
            let change = some(&mut dice);
            bench.does(change.clone());
            let what = format!("round {round}, step {step}: {change:?}");
            let now = bench.screen.standing().unwrap();
            let real = bench.root(|r| match which {
                0 => r.state().name.clone(),
                2 => r.state().notes.clone(),
                _ => r.state().secret.clone(),
            });
            let shown = bench.root(|r| r.editor(field).unwrap().0.words().to_owned());
            assert_eq!(shown, real, "{what}");
            assert_eq!(now.length, real.encode_utf16().count(), "{what}");
            assert!(now.anchor.max(now.focus) <= now.length, "{what}");
            if let Some(composing) = &now.composing {
                assert!(
                    composing.start < composing.end && composing.end <= now.length,
                    "{what}"
                );
            }
            // In two halves it is what it is whole.
            let middle = dice.roll(now.length + 1);
            let halves = bench.screen.words(0..middle) + &bench.screen.words(middle..now.length);
            assert_eq!(halves.encode_utf16().count(), now.length, "{what}");
            if which != 3 {
                assert_eq!(halves, real, "{what}");
            }
            let caret = bench.screen.caret(now.focus).unwrap();
            assert!((-0.01..=200.01).contains(&caret.x), "{what} {caret:?}");
            for place in bench.screen.places(0..now.length) {
                assert!(place.width >= 0.0 && place.height > 0.0, "{what}");
            }
            if let Some(update) = bench.root(|r| r.read(&mut reader, 1.0)).update {
                struct Nothing;
                impl accesskit_consumer::TreeChangeHandler for Nothing {
                    fn node_added(&mut self, _: &accesskit_consumer::NodeRef<'_>) {}
                    fn node_updated(
                        &mut self,
                        _: &accesskit_consumer::NodeRef<'_>,
                        _: &accesskit_consumer::NodeRef<'_>,
                    ) {
                    }
                    fn focus_moved(
                        &mut self,
                        _: Option<&accesskit_consumer::NodeRef<'_>>,
                        _: Option<&accesskit_consumer::NodeRef<'_>>,
                    ) {
                    }
                    fn node_removed(&mut self, _: &accesskit_consumer::NodeRef<'_>) {}
                }
                heard.update_and_process_changes(update, &mut Nothing);
            }
            let state = heard.state();
            let node = state
                .node_by_tree_local_id(node_of(field), TreeId::ROOT)
                .unwrap();
            let aloud = node.document_range().text();
            if which == 3 {
                assert!(
                    aloud.chars().all(|c| c == '•' || c == '*'),
                    "{what} {aloud}"
                );
            } else {
                assert_eq!(aloud, real, "{what}");
                let selected = node.text_selection().unwrap();
                assert_eq!(selected.text(), bench.selected(), "{what}");
                let focus = node.text_selection_focus().unwrap();
                assert_eq!(focus.to_global_utf16_index(), now.focus, "{what}");
            }
        }
    }
}

#[test]
fn any_typing_a() {
    random_typing(11);
}

#[test]
fn any_typing_b() {
    random_typing(12);
}

#[test]
fn any_typing_c() {
    random_typing(13);
}

/// A field in a form that something is wrong with takes the focus, and a press
/// on a button beside it takes it away.
#[test]
fn a_form_asks_for_its_field() {
    fn view(s: &mut Form) -> AnyView<Form> {
        let send = on_press(text("Send"), |s: &mut Form| s.asked += 1);
        column((form(s), send)).any()
    }
    let bench = Bench::new(Form::default(), view);
    bench.root(|r| r.update(|s| s.asked += 1));
    bench.draw();
    assert_eq!(bench.root(|r| r.focus()), Some(bench.fields()[0]));
}
