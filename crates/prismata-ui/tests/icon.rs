//! Icons: where core's drawing of one goes in the scene, and what is done again when it
//! changes.
#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use prismata_core::generated::flat::component::icon::{ACTION, SIZE};
use prismata_core::icons::{GRID, ICONS, Icon, STROKE_WIDTH, icon as named};
use prismata_scene::geometry::Point;
use prismata_scene::node::{Node, Outline, Shape};
use prismata_scene::paint::Paint;
use prismata_scene::surface::LookId;
use prismata_ui::basic::{column, icon, mark, text};
use prismata_ui::theme::themed;
use prismata_ui::{
    AnyView, Canvas, Change, Fonts, Guard, Local, OnPanic, Root, Space, View, Viewport,
};

const WINDOW: Viewport = Viewport {
    width: 200.0,
    height: Some(200.0),
};
const CANVAS: Canvas = Canvas {
    width: 200.0,
    height: 200.0,
    scale: 2.0,
};

fn core(id: &str) -> &'static Icon {
    named(id).expect("core has it")
}

type Screen<S> = Root<S, AnyView<S>, fn(&mut S) -> AnyView<S>>;

fn shown<S: 'static>(state: S, describe: fn(&mut S) -> AnyView<S>) -> Screen<S> {
    let mut root = Root::new(state, describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Fonts::bundled());
    root
}

/// What is drawn above the window's own ground.
fn shapes<S: 'static>(root: &Screen<S>) -> Vec<Shape> {
    let staged = root.stage().write(&Fonts::bundled(), CANVAS);
    let shapes = staged.scene.nodes().iter().filter_map(|node| match node {
        Node::Shape(shape) => Some(shape.clone()),
        _ => None,
    });
    shapes.collect()
}

fn path(data: &str, size: f64, x: f32, y: f32) -> Outline {
    #[allow(clippy::cast_possible_truncation, reason = "a small number")]
    let by = (size / GRID) as f32;
    Outline::read(data, by, Point::new(x, y)).expect("path data")
}

/// Lines keep core's width at every size, and the areas are under them.
#[test]
fn an_icon_is_drawn_in_its_box() {
    let of = ICONS
        .iter()
        .find(|i| !i.stroke.is_empty() && !i.fill.is_empty());
    let of = of.expect("one with both");
    let [usual, large] = [SIZE, ACTION].map(|size| {
        // Told apart by its state, since a description is a plain function.
        let root = shown((of, size), |(of, size)| {
            column((icon(of).sized(*size),))
                .padding(Space::Lg, Space::Sm)
                .any()
        });
        let id = root.tree().get(root.element().expect("a screen"));
        let id = id.expect("it lives").children()[0];
        let at = root.tree().get(id).expect("it lives").frame();
        assert_eq!((at.width, at.height), (size, size));
        assert!(at.x > 0.0 && at.y > 0.0 && at.x != at.y, "{at:?}");
        (shapes(&root), at)
    });
    assert_eq!(icon(of), icon(of).sized(SIZE));
    for ((shapes, at), size) in [(usual, SIZE), (large, ACTION)] {
        let [areas, lines] = shapes.as_slice() else {
            panic!("{shapes:?}");
        };
        #[allow(clippy::cast_possible_truncation, reason = "a place on a screen")]
        let (x, y) = (at.x as f32, at.y as f32);
        assert_eq!(*areas.outline(), path(of.fill, size, x, y));
        assert_eq!(*lines.outline(), path(of.stroke, size, x, y));
        let ink = Paint::Text(LookId(0));
        assert_eq!((areas.fill(), areas.stroke()), (Some(&ink), None));
        let line = lines.stroke().expect("a line");
        assert_eq!((lines.fill(), line.paint()), (None, &ink));
        assert_eq!(f64::from(line.width()), STROKE_WIDTH);
    }
}

/// Core drew some of them again for 16 points and under.
#[test]
fn a_small_icon_has_its_own_drawing() {
    for (size, drawn) in [(12.0, "trash-16"), (16.0, "trash-16"), (16.5, "trash")] {
        let root = shown(size, |size| {
            column((icon(core("trash")).sized(*size),)).any()
        });
        let all = shapes(&root);
        assert_eq!(*all[0].outline(), path(core(drawn).stroke, size, 0.0, 0.0));
    }
    // Most have one drawing for every size.
    let root = shown((), |()| column((icon(core("home")).sized(12.0),)).any());
    assert_eq!(
        *shapes(&root)[0].outline(),
        path(core("home").stroke, 12.0, 0.0, 0.0)
    );
}

/// It has the colour of the text beside it, and an indicator's place has nothing in it.
#[test]
fn an_icon_has_the_colour_of_its_theme() {
    let root = shown((), |()| {
        let dark = Local {
            mode: Some(prismata_core::preferences::Mode::Dark),
            ..Local::default()
        };
        let there = themed(dark, icon(core("check")));
        column((mark(24.0), icon(core("check")), there)).any()
    });
    let inks: Vec<_> = shapes(&root)
        .iter()
        .map(|s| s.stroke().expect("a line").paint().clone())
        .collect();
    assert_eq!(inks, [0, 1].map(|look| Paint::Text(LookId(look))));
}

/// Another icon as large as the last is painted again. Nothing is laid out.
#[test]
fn another_icon_moves_nothing() {
    let mut root = shown((core("check"), 20.0), |(of, size)| {
        column((icon(of).sized(*size), text("Beside it"))).any()
    });
    root.take_changes();
    let changes = |root: &mut Screen<(&'static Icon, f64)>| {
        root.lay_out(&WINDOW, &Fonts::bundled());
        let all = root.take_changes();
        all.into_iter()
            .map(|(_, change)| change)
            .collect::<Vec<_>>()
    };
    root.update(|(of, _)| *of = core("close"));
    assert_eq!(changes(&mut root), [Change::PAINT]);
    let line = path(core("close").stroke, 20.0, 0.0, 0.0);
    assert_eq!(*shapes(&root)[0].outline(), line);
    root.update(|(_, size)| *size = 24.0);
    assert!(changes(&mut root).iter().any(|c| *c != Change::PAINT));
    assert!(!root.needs_frame());
    root.update(|(_, size)| *size = 24.0);
    assert!(!root.needs_frame());
}
