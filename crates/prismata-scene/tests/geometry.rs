//! Geometry: fenced values, CSS's corner scaling, transforms, overlap.
#![allow(clippy::unwrap_used, missing_docs, reason = "tests fail loudly")]

use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};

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
