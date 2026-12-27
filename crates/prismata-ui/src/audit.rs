//! Measures the floors on a layout that is done (core's rule S-13), as the
//! baseline's own audit does: from where things stand, and never from the room
//! that was asked for.

use crate::layout::{Frame, HAIR, Surface, floors_of, round};
use crate::space::Floors;
use crate::tree::{ElementId, Kind, Tree};

/// A distance under a floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    /// Core's rule.
    pub rule: &'static str,
    /// What stands too near.
    pub element: ElementId,
    /// To what: the surface it is on, or its neighbour.
    pub to: ElementId,
    /// How far it is, in points. Less than nothing is over the edge.
    pub measured: f64,
    /// How far it has to be.
    pub floor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum What {
    Text,
    Mark,
    Surface,
}

/// Something on a surface, and where, from the surface's own corner.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Thing {
    pub(crate) id: ElementId,
    what: What,
    pub(crate) at: Frame,
    /// Above and below its letters, if it is text.
    letters: (f64, f64),
}

/// Every distance under a floor, on every surface at and under `root`.
#[must_use]
pub fn audit(tree: &Tree, root: ElementId) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut waiting = vec![root];
    while let Some(id) = waiting.pop() {
        let Some(element) = tree.get(id) else {
            continue;
        };
        waiting.extend(element.children());
        if let Kind::Group(arrange) = element.kind()
            && let Some(surface) = arrange.surface
        {
            on_surface(tree, id, surface, &mut findings);
        }
    }
    findings
}

/// What stands on a surface, through every group that has no edge of its own.
pub(crate) fn things(tree: &Tree, surface: ElementId) -> Vec<Thing> {
    let mut all = Vec::new();
    collect(tree, surface, 0.0, 0.0, &mut all);
    all
}

fn collect(tree: &Tree, id: ElementId, x: f64, y: f64, out: &mut Vec<Thing>) {
    for child in tree.get(id).map_or(&[][..], |e| e.children()) {
        let Some(element) = tree.get(*child) else {
            continue;
        };
        let frame = element.frame();
        let at = Frame {
            x: x + frame.x,
            y: y + frame.y,
            ..frame
        };
        let what = match element.kind() {
            Kind::Text(..) | Kind::Field(..) => What::Text,
            Kind::Mark(_) => What::Mark,
            Kind::Group(a) if a.surface.is_some() => What::Surface,
            Kind::Group(_) => {
                collect(tree, *child, at.x, at.y, out);
                continue;
            }
            // Its rows pass under its edges, so it is measured itself, for
            // each thing they hold.
            Kind::Rows(_) | Kind::Scroll(_) => {
                let (text, mark, surface) = element.laid().holds();
                let letters = text.unwrap_or_default();
                let held = [
                    (text.is_some(), What::Text),
                    (mark, What::Mark),
                    (surface, What::Surface),
                ];
                let held = held.into_iter().filter(|(holds, _)| *holds);
                out.extend(held.map(|(_, what)| Thing {
                    id: *child,
                    what,
                    at,
                    letters: (letters, letters),
                }));
                continue;
            }
        };
        // Words that are not there take no room and are not seen.
        if at.width > 0.0 && at.height > 0.0 {
            out.push(Thing {
                id: *child,
                what,
                at,
                letters: element.laid().letters,
            });
        }
    }
}

fn on_surface(tree: &Tree, id: ElementId, surface: Surface, findings: &mut Vec<Finding>) {
    let Some(whole) = tree.get(id).map(crate::tree::Element::frame) else {
        return;
    };
    let theme = tree.theme(id);
    let small = Floors::small(whole.width, whole.height, theme.text_scale());
    let floors = floors_of(theme, small);
    let mut found = |rule, element, to, measured: f64, floor: f64| {
        if measured < floor - HAIR {
            findings.push(Finding {
                rule,
                element,
                to,
                measured,
                floor,
            });
        }
    };
    let all = things(tree, id);
    let radius = round(surface.corner, whole);
    for thing in &all {
        let right = whole.width - thing.at.x - thing.at.width;
        let below = whole.height - thing.at.y - thing.at.height;
        let across = thing.at.x.min(right);
        let down = thing.at.y.min(below);
        match thing.what {
            What::Text => {
                found("S-1", thing.id, id, across, floors.text_edge);
                let (above, under) = thing.letters;
                let letters = (thing.at.y + above).min(below + under);
                found("S-2", thing.id, id, letters, floors.text_line);
            }
            What::Mark => found("S-3", thing.id, id, across.min(down), floors.edge),
            What::Surface => found("S-6", thing.id, id, across.min(down), floors.nest),
        }
        for x in [thing.at.x, right] {
            for y in [thing.at.y, below] {
                // Beside a straight edge the curve is not the nearest thing.
                if x < radius - HAIR && y < radius - HAIR {
                    let near = radius - (radius - x).hypot(radius - y);
                    found("S-4", thing.id, id, near, floors.corner);
                }
            }
        }
    }
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i.saturating_add(1)) {
            if a.id == b.id {
                continue;
            }
            let across = apart(a.at.x, a.at.width, b.at.x, b.at.width);
            let down = apart(a.at.y, a.at.height, b.at.y, b.at.height);
            match (a.what, b.what) {
                (What::Surface, What::Surface) => {
                    // Side by side or one above the other. Two that only meet
                    // corner to corner are measured across the corner.
                    let near = if across > 0.0 && down > 0.0 {
                        across.hypot(down)
                    } else {
                        across.max(down)
                    };
                    found("S-7", a.id, b.id, near, floors.beside);
                }
                (What::Surface, _) | (_, What::Surface) => {}
                // Level with each other, and so side by side.
                _ if down < -HAIR => found("S-5", a.id, b.id, across, floors.gap),
                _ => {}
            }
        }
    }
}

/// How far apart two stretches are. Less than nothing where they overlap.
fn apart(a: f64, long: f64, b: f64, wide: f64) -> f64 {
    (b - (a + long)).max(a - (b + wide))
}
