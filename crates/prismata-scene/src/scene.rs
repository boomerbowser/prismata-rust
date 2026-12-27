//! A scene: an immutable snapshot of one frame's paint (design 01 §8), and
//! the strata it composites in (design 02 §3).

use alloc::vec::Vec;

use crate::geometry::{Affine, Point, Rect, RoundedRect, length};
use crate::node::{HitId, HitRegion, Node};

/// One frame's paint, in paint order, over a viewport.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    width: f32,
    height: f32,
    nodes: Vec<Node>,
}

/// A clip in force over an item: a shape, in the coordinates `transform`
/// maps to the viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clip {
    /// The clip's shape, in its group's coordinates.
    pub shape: RoundedRect,
    /// From those coordinates to the viewport.
    pub transform: Affine,
}

/// One node as it is drawn: where, under which clips and at what opacity.
#[derive(Debug, Clone, PartialEq)]
pub struct Item<'a> {
    /// The node. A surface's children are items of their own, after it.
    pub node: &'a Node,
    /// From the node's coordinates to the viewport.
    pub transform: Affine,
    /// The clips in force, outermost first.
    pub clips: Vec<Clip>,
    /// The product of its groups' opacities.
    pub opacity: f32,
    /// Whether it is a surface that samples the strata beneath its own.
    pub samples: bool,
}

/// A stratum: what is composited before the next panes blur. In stratum
/// `n`, a surface that samples blurs its own part of strata `0..n`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stratum<'a> {
    /// Its items, in paint order.
    pub items: Vec<Item<'a>>,
}

impl Scene {
    /// A scene `width` by `height` logical pixels, painting `nodes` in order.
    #[must_use]
    pub fn new(width: f32, height: f32, nodes: Vec<Node>) -> Self {
        Self {
            width: length(width),
            height: length(height),
            nodes,
        }
    }
    /// The viewport's width.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }
    /// The viewport's height.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.height
    }
    /// The top-level nodes, in paint order.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Every painted node in paint order, with what it is drawn under.
    #[must_use]
    pub fn items(&self) -> Vec<Item<'_>> {
        let mut out = Vec::new();
        flatten(&self.nodes, Affine::IDENTITY, &[], 1.0, &mut out);
        out
    }

    /// The strata the scene composites in (design 02 §3).
    ///
    /// Strata follow the paint order of the surfaces that sample. Such a
    /// surface starts a new stratum unless it can join the current one:
    /// that one was itself started by sampling, and nothing painted in it so
    /// far comes within `reach` of the surface. `reach` is the renderer's to
    /// give, once it has resolved the tokens: the farthest a blur reads
    /// beyond a surface's edge or a shadow falls beyond its shape, in logical
    /// pixels. Two Frost panels side by side therefore share a stratum and
    /// blur before one paint pass; a Resin control on a Frost panel starts the
    /// next. A pane's blur is its own and is never shared (S-04).
    ///
    /// The frame budget's three levels are the renderer's to keep (F-06).
    #[must_use]
    pub fn strata(&self, reach: f32) -> Vec<Stratum<'_>> {
        let reach = length(reach);
        let mut strata = Vec::new();
        let mut current = Stratum::default();
        let mut painted: Vec<Rect> = Vec::new();
        let mut opened_by_sampling = false;
        for item in self.items() {
            let bounds = item_bounds(&item).map(|b| b.inflate(reach));
            if item.samples {
                let clear = opened_by_sampling
                    && bounds.is_none_or(|b| !painted.iter().any(|p| p.overlaps(b)));
                if !clear {
                    strata.push(core::mem::take(&mut current));
                    painted.clear();
                    opened_by_sampling = true;
                }
            }
            painted.extend(bounds);
            current.items.push(item);
        }
        strata.push(current);
        strata
    }

    /// The topmost hit region under `point` (in viewport coordinates), or
    /// `None`. A region answers where its shape and every clip over it hold
    /// the point; a region under a transform that flattens the plane never
    /// answers.
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<HitId> {
        let mut regions = Vec::new();
        collect_hits(&self.nodes, Affine::IDENTITY, &[], &mut regions);
        let inside = |shape: RoundedRect, t: Affine| {
            t.inverse()
                .is_some_and(|inv| shape.contains(inv.apply(point)))
        };
        regions.iter().rev().find_map(|(region, transform, clips)| {
            (inside(region.shape(), *transform)
                && clips.iter().all(|c| inside(c.shape, c.transform)))
            .then_some(region.id())
        })
    }
}

fn flatten<'a>(
    nodes: &'a [Node],
    transform: Affine,
    clips: &[Clip],
    opacity: f32,
    out: &mut Vec<Item<'a>>,
) {
    for node in nodes {
        match node {
            Node::Group(g) => {
                let inner = transform.then_after(g.transform());
                let mut clips = clips.to_vec();
                clips.extend(g.clip().map(|shape| Clip {
                    shape,
                    transform: inner,
                }));
                flatten(g.children(), inner, &clips, opacity * g.opacity(), out);
            }
            Node::Hit(_) => {}
            Node::Surface(s) => {
                out.push(Item {
                    node,
                    transform,
                    clips: clips.to_vec(),
                    opacity,
                    samples: s.samples(),
                });
                flatten(s.children(), transform, clips, opacity, out);
            }
            _ => out.push(Item {
                node,
                transform,
                clips: clips.to_vec(),
                opacity,
                samples: matches!(node, Node::Cover(c) if c.samples()),
            }),
        }
    }
}

/// Where an item paints, in viewport coordinates, cut to its clips: `None`
/// when it paints nowhere.
fn item_bounds(item: &Item<'_>) -> Option<Rect> {
    let mut bounds = item.transform.map_rect(item.node.painted_bounds()?);
    for clip in &item.clips {
        bounds = bounds.intersection(clip.transform.map_rect(clip.shape.rect()))?;
    }
    Some(bounds)
}

fn collect_hits(
    nodes: &[Node],
    transform: Affine,
    clips: &[Clip],
    out: &mut Vec<(HitRegion, Affine, Vec<Clip>)>,
) {
    for node in nodes {
        match node {
            Node::Group(g) => {
                let inner = transform.then_after(g.transform());
                let mut clips = clips.to_vec();
                clips.extend(g.clip().map(|shape| Clip {
                    shape,
                    transform: inner,
                }));
                collect_hits(g.children(), inner, &clips, out);
            }
            Node::Surface(s) => collect_hits(s.children(), transform, clips, out),
            Node::Hit(h) => out.push((*h, transform, clips.to_vec())),
            _ => {}
        }
    }
}
