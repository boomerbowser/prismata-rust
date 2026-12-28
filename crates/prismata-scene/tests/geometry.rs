//! Geometry: fenced values, CSS's corner scaling, transforms, overlap.
#![allow(clippy::unwrap_used, missing_docs, reason = "tests fail loudly")]

use prismata_core::icons::ICONS;
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{Outline, PathEl};

#[test]
fn non_finite_values_are_fenced() {
    let r = Rect::new(f32::NAN, f32::INFINITY, -4.0, f32::NEG_INFINITY);
    assert_eq!(r, Rect::new(0.0, 0.0, 0.0, 0.0));
    assert_eq!(Point::new(f32::NAN, 2.0), Point::new(0.0, 2.0));
    let rr = RoundedRect::uniform(Rect::new(0.0, 0.0, 10.0, 10.0), f32::NAN);
    assert_eq!(rr.radii(), [0.0; 4]);
}

#[test]
fn a_huge_radius_becomes_a_pill_as_in_css() {
    let pill = RoundedRect::uniform(Rect::new(0.0, 0.0, 120.0, 48.0), 999.0);
    assert_eq!(pill.radii(), [999.0; 4]);
    assert_eq!(pill.used_radii(), [24.0; 4]);
    // The corners are cut away; the middle of each end is not.
    assert!(!pill.contains(Point::new(0.5, 0.5)));
    assert!(pill.contains(Point::new(0.5, 24.0)));
    assert!(pill.contains(Point::new(60.0, 1.0)));
}

#[test]
fn transforms_compose_and_invert() {
    let t = Affine::translate(10.0, 20.0).then_after(Affine::scale(2.0, 3.0));
    assert_eq!(t.apply(Point::new(1.0, 1.0)), Point::new(12.0, 23.0));
    let back = t.inverse().unwrap().apply(Point::new(12.0, 23.0));
    assert_eq!(back, Point::new(1.0, 1.0));
    assert_eq!(Affine::scale(0.0, 1.0).inverse(), None);
    assert_eq!(
        t.map_rect(Rect::new(0.0, 0.0, 5.0, 5.0)),
        Rect::new(10.0, 20.0, 10.0, 15.0)
    );
}

#[test]
fn rectangles_that_only_touch_do_not_overlap() {
    let a = Rect::new(0.0, 0.0, 10.0, 10.0);
    assert!(!a.overlaps(Rect::new(10.0, 0.0, 10.0, 10.0)));
    assert!(a.overlaps(Rect::new(9.5, 9.5, 10.0, 10.0)));
    assert!(!a.overlaps(Rect::new(2.0, 2.0, 0.0, 5.0)));
}

/// All of core's icons can be read, and nothing that is no path of theirs is taken for one.
#[test]
fn core_s_path_data_is_read() {
    let at = Point::new(10.0, 20.0);
    let read = |data| Outline::read(data, 2.0, at);
    let p = |x, y| Point::new(x, y);
    let all = read("M 1 2 L -3 4.5 C 0 0 1 1 2 2 Z M 0 0").unwrap();
    let expected = vec![
        PathEl::MoveTo(p(12.0, 24.0)),
        PathEl::LineTo(p(4.0, 29.0)),
        PathEl::CubicTo(p(10.0, 20.0), p(12.0, 22.0), p(14.0, 24.0)),
        PathEl::Close,
        PathEl::MoveTo(p(10.0, 20.0)),
    ];
    assert_eq!(all, Outline::Path(expected));
    for icon in ICONS {
        for data in [icon.stroke, icon.fill] {
            assert!(read(data).is_some(), "{}: {data}", icon.id);
        }
    }
    for wrong in [
        "M",
        "M 1",
        "M 1 x",
        "M 1 inf",
        "M 1 NaN",
        "L 1 2",
        "Z",
        "M 1 2 C 1 2 3 4 5",
        "M 1 2 A 1 1",
        "M 1 2 3 4",
        "m 1 2",
        "M1 2",
        "M 1,2",
    ] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
}
