//! The screen of S-01, made with the library: a heading, fields, a list, two
//! buttons, a status and a dialog. Every system's probe shows this one, so that
//! what one system says of it can be laid beside what another does.
#![allow(
    dead_code,
    clippy::arithmetic_side_effects,
    reason = "each probe uses a part, and counts"
)]

use std::rc::Rc;
use std::time::{Duration, Instant};

use prismata_text::typing::Content;
use prismata_ui::access::{on_act, says};
use prismata_ui::act::{on_key, on_press};
use prismata_ui::basic::{column, keyed, row, text};
use prismata_ui::field::{Clipboard, field};
use prismata_ui::layer::{Float, Place, floating};
use prismata_ui::scroll::scroll;
use prismata_ui::{
    AnyView, DeviceClass, EventOutcome, Feel, Fonts, Guard, InputEvent, Is, Key, KeyEvent, OnPanic,
    Root, Shared, Space, Takes, View, Viewport,
};

#[derive(Debug, Default)]
pub(crate) struct State {
    pub(crate) name: String,
    pub(crate) secret: String,
    pub(crate) notes: String,
    pub(crate) items: Vec<String>,
    pub(crate) chosen: usize,
    pub(crate) asks: bool,
    pub(crate) downs: u32,
    pub(crate) sent: u32,
}

pub(crate) type Describe = fn(&mut State) -> AnyView<State>;
pub(crate) type Screen = Shared<State, AnyView<State>, Describe>;

fn shopping(s: &mut State) -> AnyView<State> {
    let name = field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name));
    let name = on_key(name, |s: &mut State, key: KeyEvent| {
        if key.key == Key::Down {
            s.downs += 1;
            return EventOutcome::Handled;
        }
        EventOutcome::Ignored
    });
    let secret = field(&s.secret, |s: &mut State, w| w.clone_into(&mut s.secret))
        .takes(Takes::Password)
        .content(Content::Password);
    let notes =
        field(&s.notes, |s: &mut State, w| w.clone_into(&mut s.notes)).takes(Takes::Paragraphs);
    let add = on_press(text("Add"), |s: &mut State| {
        if !s.name.is_empty() {
            s.items.push(std::mem::take(&mut s.name));
        }
    });
    let items = s.items.iter().enumerate().map(|(at, item)| {
        let choose = on_press(text(item), move |s: &mut State| s.chosen = at);
        let item = says(choose, Is::Choice).selected(at == s.chosen);
        (
            at as u64,
            on_act(item, "Remove", |s: &mut State| s.asks = true),
        )
    });
    let items = says(keyed(items), Is::Options).named("Items");
    let float = Float {
        place: Place::Center,
        edge: Space::Md,
        modal: true,
        dismissible: true,
    };
    let question = s.asks.then(|| {
        let keep = on_press(text("Keep"), |s: &mut State| s.asks = false).first(true);
        let remove = on_press(text("Take off"), |s: &mut State| {
            if s.chosen < s.items.len() {
                s.items.remove(s.chosen);
            }
            s.asks = false;
        });
        let words = text("It will be taken off the list.");
        let dialog = column((text("Remove this item?"), words, row((keep, remove))));
        says(dialog, Is::Warning)
            .named("Remove this item?")
            .detail(Some("It will be taken off the list."))
    });
    let remove = on_press(text("Remove"), |s: &mut State| s.asks = true);
    let remove = floating(remove, float, question, |s: &mut State, _| s.asks = false);
    let status = says(text(format!("{} items", s.items.len())), Is::Status);
    let page = column((
        says(text("Shopping list"), Is::Heading(1)),
        says(name, Is::Field(Takes::Words)).named("Item name"),
        row((add, remove)),
        items,
        status,
        says(secret, Is::Field(Takes::Password)).named("Password"),
        says(notes, Is::Field(Takes::Paragraphs)).named("Notes"),
    ));
    scroll(page).any()
}

/// The screen, and what a host does for it.
pub(crate) struct Shown {
    pub(crate) screen: Screen,
    pub(crate) fonts: Rc<Fonts>,
    start: Instant,
}

impl Shown {
    pub(crate) fn new(
        feel: Feel,
        device: DeviceClass,
        clipboard: Option<Rc<dyn Clipboard>>,
    ) -> Self {
        let fonts = Rc::new(Fonts::new());
        let state = State {
            items: ["Bread", "نعناع", "お茶"].map(String::from).to_vec(),
            ..State::default()
        };
        let mut root = Root::new(state, shopping as Describe, Guard::new(OnPanic::Propagate));
        root.set_fonts(Rc::clone(&fonts));
        root.set_feel(feel);
        root.set_device(device);
        if let Some(clipboard) = clipboard {
            root.set_clipboard(clipboard);
        }
        Self {
            screen: Shared::new(root),
            fonts,
            start: Instant::now(),
        }
    }

    pub(crate) fn now(&self) -> Duration {
        self.start.elapsed()
    }

    pub(crate) fn input(&self, event: &InputEvent) -> EventOutcome {
        let now = self.now();
        self.screen.0.borrow_mut().input(event, now)
    }

    /// Lays out what changed. A host draws after this, and then tells the
    /// bridges.
    pub(crate) fn lay_out(&self, width: f64, height: f64) {
        let mut root = self.screen.0.borrow_mut();
        root.advance(self.now());
        let size = Viewport {
            width,
            height: Some(height),
        };
        root.lay_out(&size, &*self.fonts);
        root.take_changes();
    }

    /// One line that says how everything is.
    pub(crate) fn line(&self) -> String {
        let root = self.screen.0.borrow();
        let s = root.state();
        let secret = "*".repeat(s.secret.chars().count());
        format!(
            "name={:?} notes={:?} secret={secret:?} items={:?} chosen={} asks={} downs={}",
            s.name, s.notes, s.items, s.chosen, s.asks, s.downs
        )
    }

    /// Gives the focus to a field, from the top.
    pub(crate) fn focus(&self, at: usize) -> bool {
        let mut root = self.screen.0.borrow_mut();
        let mut fields = Vec::new();
        let mut waiting: Vec<_> = root.element().into_iter().collect();
        while let Some(id) = waiting.pop() {
            fields.extend(root.editor(id).map(|_| id));
            if let Some(element) = root.tree().get(id) {
                waiting.extend(element.children().iter().rev());
            }
        }
        fields.get(at).is_some_and(|field| root.set_focus(*field))
    }
}
