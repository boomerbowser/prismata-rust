//! The test screen the testkit's own tests drive: a counter card with one
//! button, made of the library's own views.

#![allow(dead_code, reason = "each test file uses some of it")]
#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use prismata_testkit::{Host, Setup};
use prismata_ui::act::on_press;
use prismata_ui::basic::{Group, column, row, text};
use prismata_ui::layout::{Justify, Surface};
use prismata_ui::tree::Kind;
use prismata_ui::{AnyView, ElementId, Material, Space, Step, View, Viewport};

/// The window the test screen is laid out in.
pub(crate) const WINDOW: Viewport = Viewport {
    width: 320.0,
    height: Some(200.0),
};

/// What the test screen shows: a count of presses.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Counter {
    /// How many times the button was pressed.
    pub(crate) count: u32,
}

/// The test screen's host.
pub(crate) type Screen = Host<Counter, AnyView<Counter>, fn(&mut Counter) -> AnyView<Counter>>;

fn made<V>(of: Group<V>, material: Material, corner: f64) -> Group<V> {
    of.surface(Surface {
        corner,
        material: Some(material),
        ..Surface::default()
    })
}

/// A button whose label is `words`, and which counts the press.
pub(crate) fn button(words: String) -> impl View<Counter> + use<> {
    let label = row((text(words).step(Step::Label),)).justify(Justify::Center);
    let pad = made(label, Material::Resin, 22.0)
        .height(44.0)
        .padding(Space::Lg, Space::Sm);
    on_press(pad, |s: &mut Counter| s.count += 1)
}

/// The test screen.
pub(crate) fn counter(s: &mut Counter) -> AnyView<Counter> {
    let card = made(
        column((
            text("Counter").step(Step::Heading),
            button(format!("Count: {}", s.count)),
        ))
        .gap(Space::Md),
        Material::Frost,
        24.0,
    )
    .padding(Space::Lg, Space::Lg);
    card.any()
}

/// Opens the test screen with `setup`'s theme, guard and scale, in [`WINDOW`].
pub(crate) fn open(setup: Setup) -> Screen {
    let describe: fn(&mut Counter) -> AnyView<Counter> = counter;
    Host::new(Counter::default(), describe, setup.viewport(WINDOW))
}

/// The middle of the first text that contains `words`, in window points.
pub(crate) fn centre_of<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    host: &Host<S, V, F>,
    words: &str,
) -> (f64, f64) {
    let tree = host.root().tree();
    let mut waiting: Vec<ElementId> = host.root().element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let element = tree.get(id).expect("it lives");
        if let Kind::Text(text, _) = element.kind()
            && text.contains(words)
        {
            let frame = tree.in_window(id);
            return (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
        }
        waiting.extend(element.children().iter().rev());
    }
    panic!("no text containing {words:?} on the screen");
}
