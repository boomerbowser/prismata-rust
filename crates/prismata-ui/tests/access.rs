//! `verify-a11y`: what a person who does not see the screen is told of it, what
//! they can have done, and what is found when a component leaves something out
//! (F-11). The tree is read back as every system's adapter reads it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "tests fail loudly"
)]

use std::time::Instant;

use accesskit_consumer::{Tree as Heard, TreeChangeHandler};
use prismata_a11y::accesskit::{
    Action, ActionData, ActionRequest, Live, Node, NodeId, Role, ScrollUnit, TreeId, TreeUpdate,
};
use prismata_a11y::{Checked, Is, Occasion, Reader, Takes, Told, Value};
use prismata_core::model;
use prismata_core::preferences::Preferences;
use prismata_ui::access::{
    Adjust, Fault, Listened, WINDOW, node_of, on_act, on_adjust, says, unheard, unspoken,
};
use prismata_ui::act::{focusable, on_press};
use prismata_ui::basic::{column, keyed, mark, row, text};
use prismata_ui::gesture::{on_menu, on_pan};
use prismata_ui::layer::{Along, Float, Place, Side, floating};
use prismata_ui::list::list;
use prismata_ui::scroll::{Axis, scroll, scroll_across};
use prismata_ui::theme::themed;
use prismata_ui::{
    AnyView, ElementId, EventOutcome, Guard, Local, Measure, OnPanic, Room, Root, Space, Theme,
    View, Viewport, Words,
};

struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, _: Room, _: &Theme) -> Words {
        Words {
            width: words.chars().count() as f64 * 10.0,
            height: 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

const WINDOW_SIZE: Viewport = Viewport {
    width: 480.0,
    height: Some(640.0),
};

type Screen<S> = Root<S, AnyView<S>, fn(&mut S) -> AnyView<S>>;

fn open<S: 'static>(state: S, view: fn(&mut S) -> AnyView<S>) -> Screen<S> {
    let theme = Theme::new(Preferences::defaults());
    let mut root = Root::with_theme(state, view, Guard::new(OnPanic::Propagate), theme);
    draw(&mut root);
    root
}

fn draw<S: 'static>(root: &mut Screen<S>) {
    for _ in 0..8 {
        root.lay_out(&WINDOW_SIZE, &Type);
        root.take_changes();
        if !root.needs_frame() {
            break;
        }
    }
}

struct Nothing;

impl TreeChangeHandler for Nothing {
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

/// The node called `name`.
fn find<S: 'static>(root: &Screen<S>, name: &str) -> NodeId {
    let screen = root.screen(1.0);
    let called = |n: &Node| n.label() == Some(name) || n.value() == Some(name);
    let mut found = screen.nodes.iter().filter(|(_, n)| called(n));
    let (id, _) = found
        .next()
        .unwrap_or_else(|| panic!("no {name} in\n{screen}"));
    assert!(found.next().is_none(), "two of {name} in\n{screen}");
    *id
}

fn node<S: 'static>(root: &Screen<S>, name: &str) -> Node {
    root.screen(1.0).nodes[&find(root, name)].clone()
}

fn ask(node: NodeId, action: Action, data: Option<ActionData>) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: node,
        data,
    }
}

fn has(outline: &str, wanted: &str) {
    let plain = |s: &str| {
        let lines = s.lines().filter(|l| !l.trim().is_empty());
        let lines: Vec<_> = lines.map(str::trim_end).collect();
        let least = lines.iter().map(|l| l.len() - l.trim_start().len()).min();
        let cut = |l: &&str| l[least.unwrap_or(0)..].to_owned();
        lines.iter().map(cut).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(plain(outline), plain(wanted), "\n{outline}");
}

// ------------------------------------------------------- the screen of S-01

#[derive(Debug, Default)]
struct Shopping {
    items: Vec<&'static str>,
    chosen: usize,
    asks: bool,
    added: u32,
    wrong: bool,
}

fn asking() -> Float {
    Float {
        place: Place::Center,
        edge: Space::Md,
        modal: true,
        dismissible: true,
    }
}

fn shopping(s: &mut Shopping) -> AnyView<Shopping> {
    let wrong = s.wrong.then_some("Write what to buy");
    let field = says(focusable(mark(48.0)).text(), Is::Field(Takes::Words))
        .named("Item name")
        .required(true)
        .wrong(wrong);
    let add = on_press(text("Add"), |s: &mut Shopping| s.added += 1);
    let items = s.items.iter().enumerate().map(|(at, item)| {
        let choose = on_press(text(*item), move |s: &mut Shopping| s.chosen = at);
        let item = says(choose, Is::Choice).selected(at == s.chosen);
        let item = on_act(item, "Remove", |s: &mut Shopping| s.asks = true);
        (at as u64, item)
    });
    let items = says(keyed(items), Is::Options).named("Items");
    let question = s.asks.then(|| {
        let keep = on_press(text("Keep"), |s: &mut Shopping| s.asks = false).first(true);
        let remove = on_press(text("Remove"), |s: &mut Shopping| s.asks = false);
        says(
            column((
                says(text("Remove this item?"), Is::Heading(2)),
                text("Bread will be taken off the list."),
                row((keep, remove)),
            )),
            Is::Warning,
        )
        .named("Remove this item?")
        .detail(Some("Bread will be taken off the list."))
    });
    let items = floating(items, asking(), question, |s: &mut Shopping, _| {
        s.asks = false;
    });
    let status = says(text(format!("{} items", s.items.len())), Is::Status);
    column((
        says(text("Shopping list"), Is::Heading(1)),
        row((field, add)),
        items,
        status,
    ))
    .any()
}

fn shop() -> Screen<Shopping> {
    let state = Shopping {
        items: vec!["Bread", "نعناع", "お茶"],
        ..Shopping::default()
    };
    open(state, shopping)
}

#[test]
fn the_screen_is_told_as_it_is_seen() {
    let mut root = shop();
    let field = find(&root, "Item name");
    assert_eq!(
        root.act(&ask(field, Action::Focus, None)),
        EventOutcome::Handled
    );
    has(
        &root.screen(1.0).to_string(),
        r#"
        Window
          Heading 1 "Shopping list"
          TextInput "Item name", required, focus
          Button "Add" <press>
          ListBox "Items" [3]
            ListBoxOption "Bread" #1, chosen <press, Remove>
            ListBoxOption "نعناع" #2, not chosen <press, Remove>
            ListBoxOption "お茶" #3, not chosen <press, Remove>
          Status "3 items", read when it changes
        "#,
    );
    root.update(|s| s.wrong = true);
    let field = node(&root, "Item name");
    assert!(field.invalid().is_some());
    assert_eq!(field.description(), Some("Write what to buy"));
}

/// On Windows and Linux what is done by name is a button in the thing, and on
/// Linux what is said aloud is a line. Read back as every adapter reads it.
#[test]
fn a_system_with_fewer_words_has_nodes_in_their_place() {
    use prismata_a11y::{Plain, Source};
    use std::rc::Rc;
    let shared = prismata_ui::Shared::new(shop());
    let plain = Plain::new(Rc::new(Listened::new(&shared))).writing();
    let mut tree = Heard::new(plain.whole().unwrap(), true);
    let called = |tree: &Heard, name: &str| -> Vec<(Role, NodeId, Option<Role>, Live)> {
        let mut found = Vec::new();
        let mut waiting = vec![tree.state().root()];
        while let Some(node) = waiting.pop() {
            waiting.extend(node.filtered_children(&accesskit_consumer::common_filter));
            if node.label().or_else(|| node.value()).as_deref() == Some(name) {
                let parent = node.parent().map(|p| p.role());
                found.push((node.role(), node.locate().0, parent, node.live()));
            }
        }
        found
    };
    // One in each of the three, beside the screen's own.
    let removes = called(&tree, "Remove");
    let inside = |r: &&(Role, NodeId, Option<Role>, Live)| r.2 == Some(Role::ListBoxOption);
    assert_eq!(removes.iter().filter(inside).count(), 3);
    let button = removes.iter().find(inside).unwrap().1;
    plain.act(&ask(button, Action::Click, None));
    let mut change = |tree: &mut Heard| {
        draw(&mut shared.0.borrow_mut());
        let told = plain.changes();
        assert_eq!(told.say, [], "it is said by the reader, or written");
        if let Some(update) = told.update {
            tree.update_and_process_changes(update, &mut Nothing);
        }
    };
    change(&mut tree);
    assert_eq!(called(&tree, "Keep").len(), 1, "the dialog opened");
    assert_eq!(called(&tree, "Bread"), []);
    // The same words twice are said twice.
    let mut lines = Vec::new();
    for _ in 0..2 {
        shared.0.borrow_mut().announce("Saved", false);
        change(&mut tree);
        let said = called(&tree, "Saved");
        assert_eq!(said.len(), 1);
        assert_eq!((said[0].2, said[0].3), (Some(Role::Window), Live::Polite));
        lines.push(said[0].1);
    }
    assert_ne!(lines[0], lines[1]);
}

/// The systems read what says how it is as it comes. Beneath a dialog it is not
/// there, and so it comes again, with nothing new to say.
#[test]
fn what_comes_back_as_it_was_is_not_read_again() {
    let mut root = shop();
    let mut reader = Reader::new();
    root.read(&mut reader, 1.0);
    let status = find(&root, "3 items");
    let live = |reader: &Reader| reader.node(status).map(Node::live);
    assert_eq!(live(&reader), Some(Some(Live::Polite)));
    let mut asks = |root: &mut Screen<Shopping>, asks: bool, items: Option<&'static str>| {
        root.update(|s| {
            s.asks = asks;
            s.items.extend(items);
        });
        draw(root);
        root.read(&mut reader, 1.0);
        live(&reader)
    };
    assert_eq!(asks(&mut root, true, None), None);
    assert_eq!(asks(&mut root, false, None), Some(None), "it is quiet");
    let same = asks(&mut root, false, Some("Rice"));
    assert_eq!(same, Some(Some(Live::Polite)), "it has something to say");
    // What changed while it was out of sight is news.
    assert_eq!(asks(&mut root, true, Some("Salt")), None);
    assert_eq!(asks(&mut root, false, None), Some(Some(Live::Polite)));
}

#[test]
fn a_dialog_is_all_there_is_and_says_its_question_once() {
    let mut root = shop();
    let mut reader = Reader::new();
    let first = root.read(&mut reader, 1.0);
    assert!(first.update.unwrap().tree.is_some());
    assert_eq!(first.say, []);
    let bread = find(&root, "Bread");
    let remove = ask(
        bread,
        Action::CustomAction,
        Some(ActionData::CustomAction(0)),
    );
    assert_eq!(root.act(&remove), EventOutcome::Handled);
    draw(&mut root);
    has(
        &root.screen(1.0).to_string(),
        r#"
        Window
          AlertDialog "Remove this item?" (Bread will be taken off the list.), modal
            Heading 2 "Remove this item?"
            Label = "Bread will be taken off the list."
            Button "Keep", focus <press>
            Button "Remove" <press>
        "#,
    );
    let told = root.read(&mut reader, 1.0);
    assert_eq!(told.say.len(), 1);
    assert_eq!(told.say[0].occasion, Occasion::Opened);
    assert_eq!(
        told.say[0].words,
        "Remove this item? Bread will be taken off the list."
    );
    // What is beneath it does nothing, though something may still know its name.
    assert_eq!(root.act(&remove), EventOutcome::Ignored);
    assert_eq!(
        root.act(&ask(find(&root, "Keep"), Action::Click, None)),
        EventOutcome::Handled
    );
    draw(&mut root);
    let told = root.read(&mut reader, 1.0);
    assert_eq!(told.say, []);
    assert!(
        told.update
            .unwrap()
            .nodes
            .iter()
            .any(|(id, _)| *id == bread)
    );
}

#[test]
fn nothing_is_told_where_nothing_differs() {
    let mut root = shop();
    let mut reader = Reader::new();
    assert!(root.read(&mut reader, 2.0).update.is_some());
    assert_eq!(root.read(&mut reader, 2.0), Told::default());
    root.update(|_| {});
    draw(&mut root);
    assert_eq!(root.read(&mut reader, 2.0), Told::default());
    // What was chosen, and what was before it.
    root.update(|s| s.chosen = 1);
    let update = root.read(&mut reader, 2.0).update.unwrap();
    assert!(update.tree.is_none());
    assert_eq!(update.nodes.len(), 2);
    // All of it again, for a reader that has just come.
    reader.forget();
    let all = root.read(&mut reader, 2.0).update.unwrap();
    assert_eq!(all.nodes.len(), root.screen(2.0).nodes.len());
    assert!(all.tree.is_some());
}

// ------------------------------------------------------------ names and words

fn names(_: &mut u32) -> AnyView<u32> {
    let inside = on_press(text("Delete"), |n: &mut u32| *n += 10);
    let card = row((
        column((text("Rye loaf."), text("2 left"), unspoken(text("★")))),
        says(mark(24.0), Is::Image).named("New"),
        inside,
    ));
    let help = says(text("Costs more"), Is::Tooltip);
    let undo = on_press(text("Undo"), |_: &mut u32| {});
    column((
        on_press(card, |n: &mut u32| *n += 1),
        says(on_press(mark(48.0), |_: &mut u32| {}), Is::Button).named("Close"),
        says(row((text("Moved"), undo)), Is::Status),
        says(row((text("Price"), text("4"))), Is::Cell),
        says(row((text("Size"), text("Large"))), Is::Select).named("Size"),
        says(row((text("0"), text("10"))), Is::Slider)
            .named("Loudness")
            .value(Value::Number {
                now: Some(3.0),
                least: 0.0,
                most: 10.0,
                step: Some(1.0),
                words: Some("quiet".into()),
            }),
        says(text("4711"), Is::Field(Takes::Password)).named("Code"),
        help,
        text("  "),
    ))
    .any()
}

#[test]
fn words_are_a_name_once_and_what_can_be_used_is_never_in_another() {
    let mut root = open(0, names);
    has(
        &root.screen(1.0).to_string(),
        r#"
        Window
          Button "Rye loaf. 2 left, New" <press>
          Button "Delete" <press>
          Button "Close" <press>
          Status "Moved", read when it changes
            Label = "Moved"
            Button "Undo" <press>
          Cell "Price, 4"
          ComboBox "Size" = "Size, Large"
          Slider "Loudness" = "quiet" 3 of 10
          PasswordInput "Code"
          Tooltip "Costs more"
        "#,
    );
    // Each is pressed by itself.
    let _ = root.act(&ask(find(&root, "Delete"), Action::Click, None));
    assert_eq!(*root.state(), 10);
    let _ = root.act(&ask(
        find(&root, "Rye loaf. 2 left, New"),
        Action::Click,
        None,
    ));
    assert_eq!(*root.state(), 11);
}

/// Two views around one thing, each of which can change what it says.
fn around((inner, outer): &mut (Option<u32>, Option<u32>)) -> AnyView<(Option<u32>, Option<u32>)> {
    let say = |n: &Option<u32>| n.map(|n| format!("{n}"));
    let mut inside = says(mark(24.0), Is::Image).detail(say(inner));
    if inner.is_none() {
        inside = says(mark(24.0), Is::Chart);
    }
    let inside = on_act(inside, "first", |s: &mut (Option<u32>, Option<u32>)| {
        s.0 = Some(7);
    });
    let outside = says(inside, Is::Meter).detail(say(outer));
    on_act(outside, "second", |s| s.1 = Some(8)).any()
}

/// No system's adapter passes on what is done by name, so a bridge finds the
/// adapter's object by the name that its node has, and gives it that.
#[test]
fn a_bridge_finds_what_is_done_by_name() {
    let mut root = open((None, None), around);
    let mut reader = prismata_a11y::Reader::new();
    assert_eq!(reader.named(), []);
    root.read(&mut reader, 1.0);
    let named = reader.named();
    let [only] = named[..] else {
        panic!("{named:?}");
    };
    let node = reader.node(only).unwrap();
    assert_eq!(node.author_id(), Some(&*only.0.to_string()));
    let acts: Vec<_> = node
        .custom_actions()
        .iter()
        .map(|a| &*a.description)
        .collect();
    assert_eq!(acts, ["first", "second"]);
    // The window has nothing of the kind, and so no name.
    assert_eq!(reader.node(WINDOW).unwrap().author_id(), None);
}

#[test]
fn the_view_around_is_right_and_the_one_inside_is_not_forgotten() {
    let mut root = open((None, None), around);
    let seen = |root: &Screen<(Option<u32>, Option<u32>)>| {
        let screen = root.screen(1.0);
        let only = screen.nodes.iter().find(|(id, _)| **id != WINDOW).unwrap();
        (only.1.role(), only.1.description().map(str::to_owned))
    };
    let values = [None, Some(1), Some(2)];
    for before in 0..9 {
        for after in 0..9 {
            for n in [before, after] {
                let now = (values[n / 3], values[n % 3]);
                root.update(|s| *s = now);
                let wanted = now.1.or(now.0).map(|n| n.to_string());
                assert_eq!(seen(&root), (Role::Meter, wanted), "{before} then {after}");
            }
        }
    }
    let id = root.element().map(node_of).unwrap();
    let act = |n| ask(id, Action::CustomAction, Some(ActionData::CustomAction(n)));
    let _ = root.act(&act(0));
    let _ = root.act(&act(1));
    assert_eq!(*root.state(), (Some(7), Some(8)));
    assert_eq!(root.act(&act(2)), EventOutcome::Ignored);
    assert_eq!(root.act(&act(-1)), EventOutcome::Ignored);
}

/// A picture with every state there is, or none.
fn state(on: &mut bool) -> AnyView<bool> {
    let shown = says(mark(24.0), Is::Select)
        .named("Fruit")
        .example("Pick some")
        .busy(*on)
        .required(*on)
        .read_only(*on)
        .many(*on)
        .depth(2);
    // What is around it says none of that, and does not take it back.
    let shown = says(shown, Is::Select).named("Fruit");
    let heading = says(text("Apples"), Is::Heading(3));
    let steps = says(mark(24.0), Is::Stepper)
        .named("How many")
        .read_only(*on);
    let steps = on_adjust(steps, |_: &mut bool, _| {});
    column((shown, heading, steps)).any()
}

#[test]
fn each_state_is_told_and_only_while_it_is_so() {
    for on in [true, false] {
        let root = open(on, state);
        let node = |name| node(&root, name);
        let fruit = node("Fruit");
        assert_eq!(fruit.is_busy(), on);
        assert_eq!(fruit.is_required(), on);
        assert_eq!(fruit.is_read_only(), on);
        assert_eq!(fruit.is_multiselectable(), on);
        assert_eq!(fruit.placeholder(), Some("Pick some"));
        assert_eq!(fruit.level(), Some(2));
        // The systems count from nought, and people from one.
        assert_eq!(node("Apples").level(), Some(2));
        let steps = node("How many");
        assert_eq!(steps.supports_action(Action::Increment), !on);
    }
}

/// One dialog over another, and a menu in the upper.
fn stacked(open: &mut u32) -> AnyView<u32> {
    let menu = Float {
        modal: false,
        ..asking()
    };
    let tip = (*open > 2).then(|| says(text("In the menu"), Is::Popover));
    let two = (*open > 1).then(|| {
        let inside = floating(text("two"), menu, tip, |_: &mut u32, _| {});
        says(column((inside,)), Is::Dialog).named("Second")
    });
    let one = (*open > 0).then(|| {
        let inside = floating(text("one"), asking(), two, |n: &mut u32, _| *n = 1);
        says(column((inside,)), Is::Dialog).named("First")
    });
    floating(text("none"), asking(), one, |n: &mut u32, _| *n = 0).any()
}

#[test]
fn only_the_topmost_dialog_is_there_and_what_it_opened() {
    let mut root = open(0, stacked);
    let mut reader = Reader::new();
    root.read(&mut reader, 1.0);
    let mut seen = |root: &mut Screen<u32>, n| {
        root.update(|open| *open = n);
        draw(root);
        let said = root.read(&mut reader, 1.0).say;
        let said: Vec<_> = said.into_iter().map(|a| a.words).collect();
        let screen = root.screen(1.0);
        let words = screen.nodes.values().filter_map(Node::value);
        let mut words: Vec<_> = words.map(str::to_owned).collect();
        words.sort_unstable();
        (words.join(" "), said.join(" "))
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(seen(&mut root, 1), pair("one", "First"));
    assert_eq!(seen(&mut root, 2), pair("two", "Second"));
    assert_eq!(seen(&mut root, 3), pair("two", ""));
    // What the upper one opened is there, and is called what it says.
    assert_eq!(node(&root, "In the menu").role(), Role::Group);
    assert_eq!(seen(&mut root, 0), pair("none", ""));
}

// ----------------------------------------------------------------- what is done

#[derive(Debug, Default)]
struct Done {
    log: Vec<String>,
    open: bool,
    level: f64,
}

fn doing(s: &mut Done) -> AnyView<Done> {
    let log = |s: &mut Done, what: &str| s.log.push(what.to_owned());
    let more = on_press(text("More"), move |s: &mut Done| {
        s.open = !s.open;
        log(s, "more");
    });
    let menu = Float {
        place: Place::Beside {
            side: Side::Below,
            along: Along::Start,
            as_wide: false,
        },
        edge: Space::Xs,
        modal: false,
        dismissible: true,
    };
    let items = s.open.then(|| {
        let copy = says(on_press(text("Copy"), |_: &mut Done| {}), Is::MenuItem);
        says(column((copy,)), Is::Menu)
    });
    let more = says(more, Is::Button).expanded(s.open);
    let more = floating(more, menu, items, |s: &mut Done, _| s.open = false);
    let track = on_pan(focusable(mark(48.0)), Axis::Across, |_: &mut Done, _| {});
    let track = says(track, Is::Slider).named("Level").value(Value::Number {
        now: Some(s.level),
        least: 0.0,
        most: 4.0,
        step: Some(1.0),
        words: None,
    });
    let track = on_adjust(track, |s: &mut Done, how| match how {
        Adjust::More => s.level += 1.0,
        Adjust::Less => s.level -= 1.0,
        Adjust::To(to) => s.level = to,
    });
    let off = on_press(text("Off"), move |s: &mut Done| log(s, "off")).disabled(true);
    let held = on_menu(text("Held"), move |s: &mut Done, _| log(s, "menu"));
    let check = on_press(text("Agree"), move |s: &mut Done| log(s, "agree"));
    let check = says(check, Is::Checkbox).checked(Checked::Some);
    column((more, track, off, on_press(held, |_| {}), check)).any()
}

#[test]
fn what_is_asked_for_is_done_as_by_hand() {
    let mut root = open(Done::default(), doing);
    has(
        &root.screen(1.0).to_string(),
        r#"
        Window
          Button "More", closed <press>
          Slider "Level" 0 of 4 <more and less>
          Button "Off", disabled
          Button "Held" <press, menu>
          CheckBox "Agree", partly on <press>
        "#,
    );
    let more = find(&root, "More");
    // Closing what is closed does nothing, and is no failure.
    let _ = root.act(&ask(more, Action::Collapse, None));
    assert_eq!(root.state().log, [""; 0]);
    let _ = root.act(&ask(more, Action::Expand, None));
    draw(&mut root);
    let _ = root.act(&ask(more, Action::Expand, None));
    assert_eq!(root.state().log, ["more"]);
    // What opened comes after what it was opened from, and is known to it.
    let menu = root.tree().layers()[0].element().map(node_of).unwrap();
    assert_eq!(node(&root, "More").controls(), [menu]);
    assert_eq!(root.screen(1.0).nodes[&menu].role(), Role::Menu);

    let level = find(&root, "Level");
    let _ = root.act(&ask(level, Action::Increment, None));
    let _ = root.act(&ask(level, Action::Increment, None));
    let _ = root.act(&ask(level, Action::Decrement, None));
    assert!((root.state().level - 1.0).abs() < 1e-9);
    let to = |n| Some(ActionData::NumericValue(n));
    let _ = root.act(&ask(level, Action::SetValue, to(3.0)));
    assert_eq!(
        root.act(&ask(level, Action::SetValue, to(f64::NAN))),
        EventOutcome::Ignored
    );
    assert_eq!(node(&root, "Level").numeric_value(), Some(3.0));

    let _ = root.act(&ask(find(&root, "Off"), Action::Click, None));
    let _ = root.act(&ask(find(&root, "Held"), Action::ShowContextMenu, None));
    let _ = root.act(&ask(find(&root, "Agree"), Action::Click, None));
    assert_eq!(root.state().log, ["more", "menu", "agree"]);
    // A name that nothing has any more.
    let gone = ask(NodeId(u64::MAX - 7), Action::Click, None);
    assert_eq!(root.act(&gone), EventOutcome::Ignored);
    assert_eq!(
        root.act(&ask(WINDOW, Action::Click, None)),
        EventOutcome::Ignored
    );
}

#[test]
fn announcements_wait_and_are_not_kept_for_ever() {
    let mut root = shop();
    for n in 0..20 {
        root.announce(format!("{n}"), n == 19);
    }
    let say = root.read(&mut Reader::new(), 1.0).say;
    let words: Vec<_> = say.iter().map(|a| a.words.as_str()).collect();
    assert_eq!(words, ["12", "13", "14", "15", "16", "17", "18", "19"]);
    assert_eq!(say[7].occasion, Occasion::Urgent);
    assert_eq!(say[0].occasion, Occasion::Asked);
}

// --------------------------------------------------------- lists and scrolling

fn rows(_: &mut usize) -> AnyView<usize> {
    let all = list(1000, 48.0, |_: &usize, at| {
        if at % 2 == 0 {
            text(format!("Row {at}")).any()
        } else {
            on_press(text(format!("Row {at}")), move |s: &mut usize| *s = at).any()
        }
    });
    all.any()
}

#[test]
fn a_long_list_says_how_long_it_is_and_goes_on() {
    let mut root = open(0, rows);
    let all = root.element().map(node_of).unwrap();
    let of = |root: &Screen<usize>, name: &str| {
        let n = node(root, name);
        (n.role(), n.position_in_set())
    };
    assert_eq!(root.screen(1.0).nodes[&all].size_of_set(), Some(1000));
    assert_eq!(of(&root, "Row 2"), (Role::ListItem, Some(2)));
    assert_eq!(of(&root, "Row 3"), (Role::Button, Some(3)));
    let top = &root.screen(1.0).nodes[&all].clone();
    assert!(top.supports_action(Action::ScrollDown) && !top.supports_action(Action::ScrollUp));
    let mut reader = Reader::new();
    root.read(&mut reader, 1.0);
    let row = find(&root, "Row 6");
    for _ in 0..3 {
        assert_eq!(
            root.act(&ask(all, Action::ScrollDown, None)),
            EventOutcome::Handled
        );
        draw(&mut root);
    }
    let down = root.screen(1.0).nodes[&all].scroll_y().unwrap();
    assert!(down > 1200.0, "{down}");
    assert_eq!(of(&root, "Row 80"), (Role::ListItem, Some(80)));
    assert_eq!(
        root.act(&ask(row, Action::Click, None)),
        EventOutcome::Ignored
    );
    assert_eq!(
        root.act(&ask(all, Action::ScrollLeft, None)),
        EventOutcome::Ignored
    );
}

fn shelf(_: &mut ()) -> AnyView<()> {
    let cards = (0..12).map(|n| {
        let words = (0..3).map(|w| text(format!("{n}-{w}"))).collect::<Vec<_>>();
        says(column(words), Is::Group)
    });
    let shelf = scroll_across(row(cards.collect::<Vec<_>>()));
    let page = scroll(column((shelf, column(vec![mark(48.0); 40]))));
    themed(
        Local {
            language: Some("ar".into()),
            ..Local::default()
        },
        page,
    )
    .any()
}

#[test]
fn what_scrolls_is_told_by_itself() {
    let mut root = open((), shelf);
    let mut reader = Reader::new();
    root.read(&mut reader, 1.0);
    let page = root.element().map(node_of).unwrap();
    let screen = root.screen(1.0);
    assert_eq!(screen.nodes[&page].language(), Some("ar"));
    // What it holds is in the same, and that goes without saying.
    let said = screen.nodes.values().filter(|n| n.language().is_some());
    assert_eq!(said.count(), 1);
    let shelf = screen.nodes[&page].children()[0];
    let _ = root.act(&ask(shelf, Action::ScrollRight, None));
    draw(&mut root);
    let page_on = root.screen(1.0).nodes[&shelf].scroll_x().unwrap();
    let item = Some(ActionData::ScrollUnit(ScrollUnit::Item));
    let _ = root.act(&ask(shelf, Action::ScrollLeft, None));
    let _ = root.act(&ask(shelf, Action::ScrollRight, item));
    draw(&mut root);
    let line_on = root.screen(1.0).nodes[&shelf].scroll_x().unwrap();
    assert!(0.0 < line_on && line_on < page_on, "{line_on} {page_on}");
    let update = root.read(&mut reader, 1.0).update.unwrap();
    // The shelf and its twelve cards, and none of the words on them.
    assert_eq!(update.nodes.len(), 13);
    let _ = root.act(&ask(page, Action::ScrollDown, None));
    draw(&mut root);
    // The page, and what stands in it.
    let update = root.read(&mut reader, 1.0).update.unwrap();
    assert_eq!(update.nodes.len(), 2);
}

/// Things that are easy to leave out, each by itself.
#[derive(Debug, Default)]
struct Odd {
    open: bool,
    asks: bool,
    done: u32,
}

fn odd(s: &mut Odd) -> AnyView<Odd> {
    let go = on_press(text("Go"), |s: &mut Odd| s.done += 1);
    let inner = says(row((text("Loaf"), go)), Is::Row);
    let more = on_press(text("More"), |s: &mut Odd| s.open = !s.open);
    let more = says(more, Is::Button).expanded(s.open);
    let off = on_menu(focusable(mark(48.0)).disabled(true), |s: &mut Odd, _| {
        s.done += 100;
    });
    let off = on_adjust(off, |s: &mut Odd, _| s.done += 100);
    let off = on_act(off, "Bake", |s: &mut Odd| s.done += 100);
    let off = says(off, Is::Slider).named("Heat");
    // The focus can be somewhere that nobody is told of.
    let secret = unspoken(focusable(mark(48.0)).named(7));
    let around = says(column((secret, text("Kitchen"))), Is::Group).named("Room");
    let long = scroll(column(vec![mark(48.0); 30]));
    let long = says(long, Is::Group).named("Long");
    let sure = s
        .asks
        .then(|| says(column((text("Sure?"),)), Is::Dialog).named("Sure?"));
    let long = floating(long, asking(), sure, |s: &mut Odd, _| s.asks = false);
    column((inner, more, off, around, long)).any()
}

#[test]
fn small_things_are_told_too() {
    let mut root = open(Odd::default(), odd);
    let of = |root: &Screen<Odd>, name| node(root, name);
    // A row that holds a button is not read as one, and so is called nothing.
    let screen = root.screen(1.0);
    let row = screen
        .nodes
        .values()
        .find(|n| n.role() == Role::ListItem)
        .unwrap();
    assert_eq!((row.label(), row.children().len()), (None, 2));

    let more = find(&root, "More");
    assert!(of(&root, "More").supports_action(Action::Expand));
    let _ = root.act(&ask(more, Action::Expand, None));
    assert!(of(&root, "More").supports_action(Action::Collapse));
    let _ = root.act(&ask(more, Action::Collapse, None));
    assert!(!root.state().open);

    let heat = find(&root, "Heat");
    for (action, data) in [
        (Action::Increment, None),
        (Action::SetValue, Some(ActionData::NumericValue(1.0))),
        (Action::ShowContextMenu, None),
        (Action::CustomAction, Some(ActionData::CustomAction(0))),
    ] {
        assert_eq!(root.act(&ask(heat, action, data)), EventOutcome::Handled);
    }
    assert_eq!(root.state().done, 0);

    // The focus alone is news.
    let mut reader = Reader::new();
    root.read(&mut reader, 1.0);
    let _ = root.act(&ask(find(&root, "Go"), Action::Focus, None));
    let update = root.read(&mut reader, 1.0).update.unwrap();
    assert_eq!((update.nodes.len(), update.focus), (0, find(&root, "Go")));
    let kitchen = find(&root, "Room");
    let holder = root.tree().get(id_of(&root, kitchen)).unwrap().children()[0];
    assert!(root.set_focus(holder));
    assert_eq!(root.screen(1.0).focus, kitchen);

    let long = find(&root, "Long");
    assert!(of(&root, "Long").clips_children());
    let down = ask(long, Action::ScrollDown, None);
    root.update(|s| s.asks = true);
    draw(&mut root);
    assert_eq!(root.act(&down), EventOutcome::Ignored);
    assert_eq!(
        root.act(&ask(long, Action::Blur, None)),
        EventOutcome::Ignored
    );
    root.update(|s| s.asks = false);
    draw(&mut root);
    assert_eq!(root.act(&down), EventOutcome::Handled);
}

fn id_of<S: 'static>(root: &Screen<S>, node: NodeId) -> ElementId {
    let tree = root.tree();
    let mut waiting: Vec<_> = root.element().into_iter().collect();
    waiting.extend(
        tree.layers()
            .iter()
            .filter_map(prismata_ui::layer::Layer::element),
    );
    while let Some(at) = waiting.pop() {
        if node_of(at) == node {
            return at;
        }
        waiting.extend(tree.get(at).unwrap().children());
    }
    panic!("no element for {node:?}")
}

#[test]
fn saying_the_same_again_is_no_change_and_saying_more_is() {
    let mut root = shop();
    root.take_changes();
    let before = root.tree().writes();
    root.update(|_| {});
    assert_eq!(root.tree().writes(), before);
    assert_eq!(root.take_changes(), []);
    root.update(|s| s.wrong = true);
    assert!(root.tree().writes() > before);
    let changes = root.take_changes();
    assert_eq!(changes.len(), 1);
    assert!(changes[0].1.has(prismata_ui::Change::ACCESS));
    assert!(root.element().is_some());
}

/// For who reads from the right, a list from side to side begins there.
#[test]
fn a_shelf_read_from_the_right_goes_on_to_the_left() {
    fn view(_: &mut ()) -> AnyView<()> {
        let cards = (0..12).map(|n| text(format!("card {n}")));
        scroll_across(row(cards.collect::<Vec<_>>())).any()
    }
    let theme = Theme::new(Preferences::defaults()).right_to_left(true);
    let guard = Guard::new(OnPanic::Propagate);
    let mut root: Screen<()> = Root::with_theme((), view, guard, theme);
    draw(&mut root);
    let shelf = root.element().map(node_of).unwrap();
    let can = |root: &Screen<()>, action| root.screen(1.0).nodes[&shelf].supports_action(action);
    assert!(can(&root, Action::ScrollLeft) && !can(&root, Action::ScrollRight));
    assert_eq!(
        root.act(&ask(shelf, Action::ScrollLeft, None)),
        EventOutcome::Handled
    );
    draw(&mut root);
    assert!(can(&root, Action::ScrollRight));
    let _ = root.act(&ask(shelf, Action::ScrollRight, None));
    draw(&mut root);
    assert!(!can(&root, Action::ScrollRight));
}

// --------------------------------------------------------------- the roles

#[test]
fn every_role_of_the_model_is_told_as_something() {
    for role in model::Role::ALL {
        assert!(Is::ALL.iter().any(|is| is.model() == role), "{role:?}");
    }
    for (at, is) in Is::ALL.iter().enumerate() {
        assert!(!Is::ALL[..at].contains(is), "{is:?} is there twice");
        for around in is.is_one_of().unwrap_or_default() {
            assert!(Is::ALL.contains(around));
        }
    }
    // What S-01 and S-02 heard on each system.
    let heard = [
        (Is::Button, Role::Button),
        (Is::Field(Takes::Words), Role::TextInput),
        (Is::Dialog, Role::Dialog),
        (Is::Status, Role::Status),
        (Is::Options, Role::ListBox),
        (Is::Choice, Role::ListBoxOption),
        (Is::Heading(1), Role::Heading),
    ];
    for (is, node) in heard {
        assert_eq!(is.node(), node);
    }
}

// ------------------------------------------------------------ any screen at all

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % sides
    }
}

#[derive(Debug, Clone)]
enum Plan {
    Words(u64),
    Press(Box<Plan>),
    Says(usize, bool, Box<Plan>),
    Hidden(Box<Plan>),
    Group(bool, Vec<(u64, Plan)>),
    Scroll(Box<Plan>),
    Rows(usize),
    Float(bool, bool, Box<Plan>, Box<Plan>),
}

fn plan(dice: &mut Dice, deep: u32) -> Plan {
    if deep == 0 {
        return Plan::Words(dice.roll(50));
    }
    let more = |dice: &mut Dice| Box::new(plan(dice, deep - 1));
    match dice.roll(12) {
        0 | 1 => Plan::Words(dice.roll(50)),
        2 | 3 => Plan::Press(more(dice)),
        4 | 5 => {
            let is = usize::try_from(dice.roll(Is::ALL.len() as u64)).unwrap();
            Plan::Says(is, dice.roll(2) == 0, more(dice))
        }
        6 => Plan::Hidden(more(dice)),
        7 => Plan::Scroll(more(dice)),
        8 => Plan::Rows(usize::try_from(dice.roll(90)).unwrap()),
        9 => Plan::Float(dice.roll(2) == 0, dice.roll(3) == 0, more(dice), more(dice)),
        _ => {
            let count = dice.roll(5);
            let some = (0..count).map(|_| (dice.roll(8), plan(dice, deep - 1)));
            let some = some.collect();
            Plan::Group(dice.roll(2) == 0, some)
        }
    }
}

fn planned(plan: &Plan) -> AnyView<Plan> {
    match plan {
        Plan::Words(n) => text(format!("word {n}")).any(),
        Plan::Press(inner) => on_press(planned(inner), |_: &mut Plan| {}).any(),
        Plan::Says(is, named, inner) => {
            let said = says(planned(inner), Is::ALL[*is]);
            if *named {
                said.named("a name").any()
            } else {
                said.any()
            }
        }
        Plan::Hidden(inner) => unspoken(planned(inner)).any(),
        Plan::Group(across, all) => {
            let all = keyed(all.iter().map(|(key, p)| (*key, planned(p))));
            if *across {
                row((all, mark(20.0))).any()
            } else {
                all.any()
            }
        }
        Plan::Scroll(inner) => scroll(planned(inner)).any(),
        Plan::Rows(n) => list(*n, 30.0, |_: &Plan, at| text(format!("row {at}"))).any(),
        Plan::Float(open, modal, trigger, inner) => {
            let float = Float {
                modal: *modal,
                ..asking()
            };
            let inside = open.then(|| planned(inner));
            floating(planned(trigger), float, inside, |_: &mut Plan, _| {}).any()
        }
    }
}

/// What every tree has to be, whatever is on the screen.
fn holds_together(root: &Screen<Plan>, scale: f64) {
    let screen = root.screen(scale);
    let mut held: Vec<NodeId> = screen
        .nodes
        .values()
        .flat_map(|n| n.children().to_vec())
        .collect();
    held.sort_unstable();
    let count = held.len();
    held.dedup();
    assert_eq!(held.len(), count, "one is held twice in\n{screen}");
    assert_eq!(
        count + 1,
        screen.nodes.len(),
        "one is held by none in\n{screen}"
    );
    assert!(screen.nodes.contains_key(&screen.focus));
    // Everything that can be used is told, once, and nothing in something that
    // is pressed can be.
    let pressed = |n: &&Node| n.supports_action(Action::Click);
    for node in screen.nodes.values().filter(pressed) {
        let inside = node.children().iter().map(|c| &screen.nodes[c]);
        let is_menu = node.role().eq(&Role::Menu) || !node.children().is_empty();
        assert!(is_menu || inside.count() == 0);
    }
    let tree = root.tree();
    let mut waiting: Vec<(ElementId, bool)> = Vec::new();
    waiting.extend(root.element().map(|e| (e, false)));
    waiting.extend(
        tree.layers()
            .iter()
            .filter_map(|l| Some((l.element()?, false))),
    );
    while let Some((id, hidden)) = waiting.pop() {
        let element = tree.get(id).unwrap();
        let hidden = hidden || element.says().is_some_and(|s| s.hidden) || !tree.reachable(id);
        let told = screen.nodes.contains_key(&node_of(id));
        if element.stop().is_some() {
            assert_eq!(told, !hidden, "{id:?} in\n{screen}");
        }
        assert!(!(hidden && told), "{id:?} is hidden in\n{screen}");
        waiting.extend(element.children().iter().map(|c| (*c, hidden)));
    }
}

type Line = (NodeId, Option<[i64; 4]>, Role, Option<String>, Vec<NodeId>);

fn whole(heard: &Heard) -> Vec<Line> {
    let state = heard.state();
    let mut waiting = vec![state.root()];
    let mut all = Vec::new();
    while let Some(node) = waiting.pop() {
        let round = |n: f64| {
            #[allow(clippy::cast_possible_truncation, reason = "a place in a window")]
            let n = (n * 1000.0).round() as i64;
            n
        };
        let b = node.bounding_box();
        let b = b.map(|b| [round(b.x0), round(b.y0), round(b.x1), round(b.y1)]);
        let children: Vec<_> = node.children().map(|c| c.locate().0).collect();
        all.push((node.locate().0, b, node.role(), node.label(), children));
        waiting.extend(node.children());
    }
    all.sort_by_key(|(id, ..)| *id);
    all
}

fn random_screens(seed: u64, screens: u32) {
    let mut dice = Dice(seed);
    for _ in 0..screens {
        let mut root = open(plan(&mut dice, 4), |p: &mut Plan| planned(p));
        let mut reader = Reader::new();
        let first: TreeUpdate = root.read(&mut reader, 1.5).update.unwrap();
        let mut heard = Heard::new(first, true);
        for _ in 0..12 {
            let next = plan(&mut dice, 4);
            match dice.roll(4) {
                0 => {
                    let nodes: Vec<_> = root.screen(1.5).nodes.keys().copied().collect();
                    let at = usize::try_from(dice.roll(nodes.len() as u64)).unwrap();
                    let actions = [Action::Focus, Action::ScrollDown, Action::ScrollIntoView];
                    let which = usize::try_from(dice.roll(3)).unwrap();
                    let _ = root.act(&ask(nodes[at], actions[which], None));
                }
                1 => root.update(|p| {
                    if let Plan::Group(_, all) = p {
                        all.push((dice.roll(8), next));
                        all.rotate_left(1);
                    }
                }),
                _ => root.update(|p| *p = next),
            }
            draw(&mut root);
            holds_together(&root, 1.5);
            if let Some(update) = root.read(&mut reader, 1.5).update {
                heard.update_and_process_changes(update, &mut Nothing);
            }
            // As if all of it had been told anew.
            let all = root.read(&mut Reader::new(), 1.5).update.unwrap();
            let anew = Heard::new(all, true);
            assert_eq!(whole(&heard), whole(&anew));
            // Everything stands where it is seen.
            for node in heard.state().root().children() {
                let mut waiting = vec![node];
                while let Some(node) = waiting.pop() {
                    let id = node.locate().0;
                    let tree = root.tree();
                    let b = node.bounding_box().unwrap();
                    let element = id_of(&root, id);
                    let f = tree.in_window(element);
                    let near = |a: f64, b: f64| (a - b * 1.5).abs() < 1e-6;
                    assert!(near(b.x0, f.x) && near(b.y0, f.y), "{b:?} {f:?}");
                    assert!(near(b.x1, f.x + f.width) && near(b.y1, f.y + f.height));
                    waiting.extend(node.children());
                }
            }
        }
    }
}

#[test]
fn any_screen_is_told_whole_a() {
    random_screens(1, 150);
}

#[test]
fn any_screen_is_told_whole_b() {
    random_screens(2, 150);
}

#[test]
fn any_screen_is_told_whole_c() {
    random_screens(3, 150);
}

// --------------------------------------------------------------- the gate

/// A component with everything right.
fn good(_: &mut ()) -> AnyView<()> {
    let close = says(on_press(mark(48.0), |(): &mut ()| {}), Is::Button).named("Close");
    // Voice control hears "Send", and finds it in the name.
    let send = says(on_press(text("Send"), |(): &mut ()| {}), Is::Button).named("Send the order");
    let card = on_pan(text("A card"), Axis::Across, |(): &mut (), _| {});
    let card = on_act(card, "Archive", |(): &mut ()| {});
    let field = says(focusable(mark(48.0)).text(), Is::Field(Takes::Email))
        .named("E-mail")
        .wrong(Some("That is not an address"));
    // What floats is dragged away, and Back does the same.
    let float = Float {
        modal: false,
        ..asking()
    };
    let sheet = on_pan(column((text("A sheet"),)), Axis::Down, |(): &mut (), _| {});
    let sheet = says(sheet, Is::Popover);
    let card = floating(card, float, Some(sheet), |(): &mut (), _| {});
    column((close, send, card, field, unspoken(mark(20.0)))).any()
}

type Planted = (&'static str, fn(&mut ()) -> AnyView<()>, Fault);

fn planted() -> Vec<Planted> {
    fn no_name(_: &mut ()) -> AnyView<()> {
        on_press(mark(48.0), |(): &mut ()| {}).any()
    }
    fn unnamed_field(_: &mut ()) -> AnyView<()> {
        focusable(mark(48.0)).text().any()
    }
    fn unnamed_dialog(_: &mut ()) -> AnyView<()> {
        let inside = Some(column((text("Sure?"),)));
        floating(mark(20.0), asking(), inside, |(): &mut (), _| {}).any()
    }
    fn unnamed_picture(_: &mut ()) -> AnyView<()> {
        says(mark(48.0), Is::Image).any()
    }
    fn other_words(_: &mut ()) -> AnyView<()> {
        let send = on_press(text("Send"), |(): &mut ()| {});
        says(send, Is::Button).named("Sender").any()
    }
    fn other_order(_: &mut ()) -> AnyView<()> {
        let two = row((text("One"), text("Two")));
        let two = on_press(two, |(): &mut ()| {});
        says(two, Is::Button).named("Two, one").any()
    }
    fn only_dragged(_: &mut ()) -> AnyView<()> {
        on_pan(text("A card"), Axis::Across, |(): &mut (), _| {}).any()
    }
    fn wrong(_: &mut ()) -> AnyView<()> {
        let field = says(mark(48.0), Is::Field(Takes::Words)).named("Name");
        field.wrong(Some("no")).detail(None::<String>).any()
    }
    fn too_much(_: &mut ()) -> AnyView<()> {
        let value = Value::Number {
            now: Some(11.0),
            least: 0.0,
            most: 10.0,
            step: None,
            words: None,
        };
        says(mark(48.0), Is::Meter).named("Full").value(value).any()
    }
    fn hidden(_: &mut ()) -> AnyView<()> {
        unspoken(row((on_press(text("Go"), |(): &mut ()| {}),))).any()
    }
    vec![
        ("a button without a name", no_name, Fault::NoName),
        ("a field without a name", unnamed_field, Fault::NoName),
        ("a dialog without a name", unnamed_dialog, Fault::NoName),
        ("a picture without a name", unnamed_picture, Fault::NoName),
        ("a name of other words", other_words, Fault::NotAsShown),
        ("a name in another order", other_order, Fault::NotAsShown),
        ("a drag and no action", only_dragged, Fault::GestureOnly),
        ("an error that is not said", wrong, Fault::WrongUnsaid),
        ("a number out of its range", too_much, Fault::OutOfRange),
        ("a hidden button", hidden, Fault::Hidden),
    ]
}

#[test]
fn verify_a11y() {
    let root = open((), good);
    assert_eq!(unheard(root.tree(), root.element().unwrap()), []);
    for (what, view, fault) in planted() {
        let root = open((), view);
        let found = unheard(root.tree(), root.element().unwrap());
        let faults: Vec<_> = found.iter().map(|u| u.fault).collect();
        assert_eq!(faults, [fault], "{what}");
    }
    let mut root = shop();
    assert_eq!(unheard(root.tree(), root.element().unwrap()), []);
    root.update(|s| s.asks = true);
    draw(&mut root);
    assert_eq!(unheard(root.tree(), root.element().unwrap()), []);
}

/// How long it takes to tell of a screen of two thousand things, for a person to
/// read with `--nocapture`.
#[test]
fn how_long_it_takes() {
    fn many(_: &mut u32) -> AnyView<u32> {
        let rows = (0..500).map(|n| {
            let words = column((text(format!("Name {n}")), text("More about it")));
            let press = on_press(words, |_: &mut u32| {});
            says(press, Is::Row)
        });
        says(column(rows.collect::<Vec<_>>()), Is::List).any()
    }
    let mut root = open(0, many);
    let mut reader = Reader::new();
    root.read(&mut reader, 2.0);
    let start = Instant::now();
    for _ in 0..50 {
        assert!(root.read(&mut reader, 2.0).update.is_none());
    }
    let each = start.elapsed() / 50;
    println!("{} elements: {each:?}", root.tree().len());
    let start = Instant::now();
    let kept: Vec<_> = (0..50).map(|_| root.screen(2.0)).collect();
    println!("of that going through it: {:?}", start.elapsed() / 50);
    drop(kept);
}
