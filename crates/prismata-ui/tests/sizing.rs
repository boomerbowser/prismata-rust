//! Core's sizing contract in layout (CONTRACT §10): how each component takes
//! width, and what it does with less than its minimum.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    reason = "tests fail loudly, on exact values"
)]

use prismata_core::model::{Below, Sizing, SizingKind, component, components};
use prismata_core::preferences::{Density, Preferences};
use prismata_ui::basic::{column, mark, row, text};
use prismata_ui::fit::by_room;
use prismata_ui::layer::{Float, Place, floating};
use prismata_ui::layout::{Align, Frame, Surface};
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, ElementId, Guard, Measure, OnPanic, Room, Root, Space, Theme, View, Viewport, Words,
};

/// Every letter is 10 wide, every line 20 tall, and lines break at spaces.
struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, room: Room, _: &Theme) -> Words {
        let wide = |w: &str| w.chars().count() as f64 * 10.0;
        let limit = match room {
            Room::Widest => f64::INFINITY,
            Room::Narrowest => 0.0,
            Room::Within(w) => w,
        };
        let (mut lines, mut now, mut widest) = (1.0, 0.0, 0.0_f64);
        for word in words.split(' ') {
            let space = if now > 0.0 { 10.0 } else { 0.0 };
            if now > 0.0 && now + space + wide(word) > limit {
                lines += 1.0;
                now = wide(word);
            } else {
                now += space + wide(word);
            }
            widest = widest.max(now);
        }
        Words {
            width: widest,
            height: lines * 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

fn of(id: &str) -> Option<Sizing> {
    let sizing = component(id).expect("core has it").sizing();
    assert!(sizing.is_some(), "{id}");
    sizing
}

type Describe = Box<dyn FnMut(&mut ()) -> AnyView<()>>;
type Still = Root<(), AnyView<()>, Describe>;

fn still(make: impl Fn() -> AnyView<()> + 'static) -> Still {
    let describe: Describe = Box::new(move |()| make());
    Root::new((), describe, Guard::new(OnPanic::Propagate))
}

fn at(root: &mut Still, width: f64) -> Vec<Frame> {
    at_with(root, width, &Type)
}

fn at_with(root: &mut Still, width: f64, measure: &dyn Measure) -> Vec<Frame> {
    let window = Viewport {
        width,
        height: None,
    };
    root.lay_out(&window, measure);
    let mut out = Vec::new();
    let mut waiting: Vec<_> = root.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        out.push(root.tree().in_window(id));
        let e = root.tree().get(id).expect("it lives");
        waiting.extend(e.children().iter().rev());
    }
    out
}

/// Core's own example: a label, a track and its reading share a line while the
/// track keeps its minimum, and stack below that.
#[test]
fn a_slider_keeps_its_line_only_while_its_track_keeps_its_minimum() {
    let track = of("slider").and_then(|s| s.min()).expect("a minimum");
    assert_eq!((track.comfortable, track.compact), (130.0, 130.0));
    let mut root = still(|| {
        let track = column((mark(18.0),)).sizing(of("slider"));
        let line = row((text("Volume"), track, text("80"))).gap(Space::Md);
        column((line.sizing(of("transfer")),)).any()
    });
    let stacks = of("transfer").and_then(|s| s.below());
    assert!(
        matches!(stacks, Some(Below::Stack | Below::Reflow)),
        "{stacks:?}"
    );
    let needs = 60.0 + 16.0 + 130.0 + 16.0 + 20.0;
    for width in [1000.0, 400.0, needs] {
        let all = at(&mut root, width);
        let [_, _, label, track, _, reading] = all.as_slice() else {
            panic!("{all:?}");
        };
        // The words have what they need, and the track has the rest.
        assert_eq!((label.width, reading.width), (60.0, 20.0), "{width}");
        assert_eq!(track.width, width - 112.0);
        assert!(track.x == 76.0 && reading.x == width - 20.0);
    }
    for width in [needs - 1.0, 180.0, 60.0] {
        let all = at(&mut root, width);
        let [_, whole, label, track, _, reading] = all.as_slice() else {
            panic!("{all:?}");
        };
        assert_eq!((label.y, track.y, reading.y), (0.0, 36.0, 70.0), "{width}");
        assert_eq!((label.x, track.x, reading.x), (0.0, 0.0, 0.0));
        // The track fills the line it has now, and nothing leaves the place.
        assert_eq!((whole.width, track.width), (width, width));
    }
    // With the room back, so is the line.
    assert_eq!(at(&mut root, 400.0)[3].width, 288.0);
}

#[test]
fn a_component_that_hugs_is_as_wide_as_its_content() {
    let mut root = still(|| {
        let button = column((text("Save the document"),)).sizing(of("button"));
        column((button,)).align(Align::Stretch).any()
    });
    assert_eq!(at(&mut root, 1000.0)[1].width, 170.0);
    // Its label wraps, and is never cut.
    let narrow = at(&mut root, 100.0);
    assert_eq!((narrow[1].width, narrow[2].height), (100.0, 40.0));
}

#[test]
fn a_component_that_fills_stops_at_its_maximum() {
    let mut root = still(|| column((column((text("a"),)).sizing(of("text")),)).any());
    assert_eq!(at(&mut root, 1000.0)[1].width, 680.0);
    assert_eq!(at(&mut root, 500.0)[1].width, 500.0);
    // A bubble has a part of its thread, whatever that is.
    let mut root = still(|| {
        let long = "word ".repeat(200);
        column((column((text(long),)).sizing(of("authored-bubble")),)).any()
    });
    for width in [1000.0, 400.0] {
        assert!((at(&mut root, width)[1].width - width * 0.8).abs() < 0.01);
    }
}

#[test]
fn a_minimum_is_the_densitys_and_gives_way_to_a_narrower_place() {
    let make = || {
        let field = column((text("a"),)).sizing(of("text-input"));
        row((field, mark(24.0))).any()
    };
    for (density, least) in [(Density::Comfortable, 200.0), (Density::Compact, 152.0)] {
        let mut root = still(make);
        root.set_theme(Theme::new(Preferences {
            density,
            ..Preferences::defaults()
        }));
        assert_eq!(at(&mut root, 500.0)[1].width, 500.0 - 24.0 - gap(density));
        // At its minimum it does not give way to its neighbour.
        assert_eq!(at(&mut root, least + 10.0)[1].width, least);
        // It does to the place itself: nothing is wider than what holds it.
        assert_eq!(at(&mut root, 100.0)[1].width, 100.0);
        assert_eq!(at(&mut root, 500.0)[1].width, 500.0 - 24.0 - gap(density));
    }
}

fn gap(density: Density) -> f64 {
    prismata_ui::Floors::of(density, false).gap
}

/// Nothing is clipped: a maximum gives way to what has to fit in it, also to
/// what is deeper inside, and nothing gets room at its sides for being too wide.
#[test]
fn a_maximum_gives_way_to_what_it_holds() {
    let mut root = still(|| {
        let wide = row((mark(500.0), mark(300.0))).sizing(of("burger"));
        let text = row((wide,)).surface(Surface {
            corner: 40.0,
            small: false,
            ..Surface::default()
        });
        column((text.sizing(of("text")),))
            .align(Align::Center)
            .any()
    });
    let all = at(&mut root, 2000.0);
    let needs = 500.0 + 16.0 + 300.0 + 2.0 * 16.0;
    let start = all[2].x - all[1].x;
    assert!(
        (all[1].width - needs - 2.0 * (start - 16.0)).abs() < 0.01,
        "{all:?}"
    );
    // Core's floor at a corner this round (S-4), and no more.
    assert!(start > 16.0 && start < 20.0, "{start}");
    // Where the place itself is too narrow, what it holds starts as it did.
    let all = at(&mut root, 400.0);
    assert!((all[2].x - all[1].x - start).abs() < 0.01, "{all:?}");
}

/// What a component holds is asked for its width, also by whoever first wanted
/// only its height.
#[test]
fn a_maximum_gives_way_to_words_that_are_kept_on_one_line() {
    let mut root = still(|| {
        let line = row((text(["word"; 15].join(" ")),)).padding(Space::Sm, Space::None);
        let fixed = column((line,))
            .padding(Space::None, Space::Lg)
            .sizing(of("burger"));
        let text = row((fixed,))
            .padding(Space::Lg, Space::Md)
            .sizing(of("text"));
        column((text,)).align(Align::Center).any()
    });
    let all = at(&mut root, 4000.0);
    assert_eq!(
        (all[2].width, all[1].width),
        (740.0 + 24.0, 740.0 + 24.0 + 48.0)
    );
}

#[test]
fn a_ratio_is_kept_at_every_width() {
    let mut root = still(|| {
        let picture = column(()).sizing(of("aspect-ratio")).ratio(16.0 / 9.0);
        column((picture,)).any()
    });
    for width in [1600.0, 800.0, 320.0] {
        let all = at(&mut root, width);
        assert_eq!(all[1].width, width);
        assert!((all[1].height - width * 9.0 / 16.0).abs() < 0.01, "{all:?}");
    }
}

#[test]
fn a_dialog_has_cores_width_in_a_window_and_fits_a_phone() {
    let describe = |(): &mut ()| {
        let float = Float {
            place: Place::Center,
            modal: true,
            dismissible: true,
        };
        let dialog = column((text("Delete it?"),)).sizing(of("dialog"));
        floating(text("a"), float, Some(dialog), |(): &mut (), _| {})
    };
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    for (width, has) in [(1000.0, 480.0), (320.0, 288.0), (200.0, 168.0)] {
        let window = Viewport {
            width,
            height: Some(600.0),
        };
        root.lay_out(&window, &Type);
        let dialog = root.tree().layers()[0].element().expect("it is there");
        let dialog = root.tree().in_window(dialog);
        assert_eq!((dialog.width, dialog.x), (has, (width - has) / 2.0));
    }
}

/// No component of core's leaves the smallest screen sideways, at either
/// density, with parts that need as much as core's words allow.
#[test]
fn no_component_leaves_the_smallest_screen() {
    fits_the_smallest_screen(&Type);
}

#[test]
fn no_component_leaves_the_smallest_screen_with_real_letters() {
    fits_the_smallest_screen(&prismata_ui::Fonts::bundled());
}

fn fits_the_smallest_screen(measure: &dyn Measure) {
    let (mut seen, mut stacked) = (0, 0);
    for c in components() {
        let sizing = c.sizing();
        let kind = sizing.and_then(|s| s.kind()).expect("each has one");
        for density in [Density::Comfortable, Density::Compact] {
            let across = c.direction() == Some("row");
            let field = move || column((text("a"),)).sizing(of("text-input"));
            let make = move || {
                let parts = (text("Some words"), field(), field());
                let it = if across { row(parts) } else { column(parts) };
                let it = it.gap(Space::Md).sizing(sizing);
                column((it,)).padding(Space::Lg, Space::Md).any()
            };
            let mut root = still(make);
            root.set_theme(Theme::new(Preferences {
                density,
                ..Preferences::defaults()
            }));
            let wide = at_with(&mut root, 1000.0, measure);
            let small = at_with(&mut root, 320.0, measure);
            let below = sizing.and_then(|s| s.below());
            let moves = matches!(below, Some(Below::Stack | Below::Reflow | Below::Wrap));
            if !across || moves {
                for f in &small {
                    assert!(
                        f.x >= 0.0 && f.x + f.width <= 320.0,
                        "{}: {small:?}",
                        c.id()
                    );
                }
                seen += 1;
            }
            if across && moves && kind != SizingKind::None {
                assert!(
                    wide[3].y < wide[2].y + wide[2].height,
                    "{}: {wide:?}",
                    c.id()
                );
                assert!(small[5].y > small[3].y, "{}: {small:?}", c.id());
                stacked += 1;
            }
        }
    }
    assert!(seen > 400 && stacked > 40, "{seen} {stacked}");
}

// ------------------------------------------------------------- by its room

/// A segmented control becomes a select where its segments have no room
/// (core's `select` rule).
#[test]
fn a_view_is_described_for_the_room_it_has() {
    let least = of("segmented-control")
        .and_then(|s| s.min())
        .expect("a minimum");
    let describe = move |side: &mut f64| {
        let choice = by_room(move |_: &f64, width: f64| {
            if width >= 3.0 * least.comfortable {
                row((text("Day"), text("Week"), text("Month"))).any()
            } else {
                text("Week").any()
            }
        });
        let bar = column(()).width(Some(*side), Some(*side));
        row((bar, choice)).gap(Space::None)
    };
    let mut root = Root::new(100.0, describe, Guard::new(OnPanic::Propagate));
    let said = |root: &Root<f64, _, _>| {
        let tree = root.tree();
        let mut out = Vec::new();
        let mut waiting: Vec<ElementId> = root.element().into_iter().collect();
        while let Some(id) = waiting.pop() {
            let e = tree.get(id).expect("it lives");
            if let Kind::Text(w, _) = e.kind() {
                out.push(w.clone());
            }
            waiting.extend(e.children().iter().rev());
        }
        out
    };
    let wide = ["Day", "Week", "Month"];
    for (window, side, says) in [
        (400.0, 100.0, &wide[..]),
        (300.0, 100.0, &["Week"]),
        (320.0, 100.0, &wide),
        (319.0, 100.0, &["Week"]),
        // Three segments of 68, a side of 100 and the floor between them.
        // Its neighbour takes the room, and not the window.
        (600.0, 500.0, &["Week"]),
        (600.0, 100.0, &wide),
    ] {
        root.update(|s| *s = side);
        let window = Viewport {
            width: window,
            height: None,
        };
        root.lay_out(&window, &Type);
        assert_eq!(said(&root), says, "{window:?} beside {side}");
        // It is settled: laying out again changes nothing.
        root.take_changes();
        root.lay_out(&window, &Type);
        assert_eq!(root.take_changes(), []);
    }
}

#[test]
fn a_view_described_for_its_room_can_hold_another() {
    let mut root = still(|| {
        by_room(|(): &(), outer: f64| {
            let inner = by_room(move |(): &(), inner: f64| text(format!("{outer} {inner}")));
            column((inner,)).padding(Space::Md, Space::None)
        })
        .any()
    });
    for width in [900.0, 320.0, 500.0] {
        at(&mut root, width);
        let tree = root.tree();
        let mut id = root.element().expect("a screen");
        while let Some(child) = tree.get(id).expect("it lives").children().first() {
            id = *child;
        }
        let expected = Kind::Text(
            format!("{width} {}", width - 32.0),
            prismata_ui::Type::default(),
        );
        assert_eq!(tree.get(id).expect("it lives").kind(), &expected);
    }
}

/// RS-1: once a rule has moved the parts of a component, what is between them is
/// the step that core names, and not what was between them side by side.
#[test]
fn parts_that_have_moved_are_a_step_apart() {
    use prismata_core::model::Between;
    use prismata_ui::Apart;
    let mut named = 0;
    let mut left_open = 0;
    for entry in prismata_core::model::components() {
        let Some(sizing) = entry.sizing() else {
            continue;
        };
        if !matches!(sizing.below(), Some(Below::Stack | Below::Reflow)) {
            continue;
        }
        let between = sizing.between().expect("core names one, or leaves it open");
        let step = Apart::named(between).unwrap_or(Apart::Group);
        if between == Between::Relationship {
            left_open += 1;
        } else {
            named += 1;
        }
        // Too wide together for the place, whichever component it is.
        let mut root = still(move || {
            let parts = row((text("Volume"), text("Volume"))).gap(Space::Xs);
            column((parts.sizing(Some(sizing)).apart(Apart::Group),)).any()
        });
        let all = at(&mut root, 100.0);
        let [.., first, second] = all.as_slice() else {
            panic!("{all:?}");
        };
        let apart = second.y - first.y - first.height;
        assert_eq!(apart, step.points(Density::Comfortable), "{}", entry.id());
    }
    assert!(named > 0 && left_open > 0, "{named} {left_open}");
}

#[test]
fn room_is_counted_on_the_container() {
    use prismata_ui::Columns;
    let within = [320.0, 623.0, 624.0, 975.0, 976.0].map(Columns::within);
    let (one, two, three) = (Columns::One, Columns::Two, Columns::Three);
    assert_eq!(within, [one, one, two, two, three]);
    // Less than the smallest screen is still one, and so is no number.
    assert_eq!([0.0, f64::NAN].map(Columns::within), [one, one]);
}
