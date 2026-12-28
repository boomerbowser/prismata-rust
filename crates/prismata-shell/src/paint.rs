//! What draws a window. [`Renderer`](crate::Renderer) is one, and a product with a
//! renderer of its own writes another.

use prismata_ui::stage::{Canvas, Stage, Staged};
use prismata_ui::{Element, ElementId, Fonts, Theme, Tree};

/// A window as it is to be drawn.
#[derive(Debug, Clone, Copy)]
pub struct Picture<'a> {
    /// Everything there is, and where it stands.
    pub tree: &'a Tree,
    /// The outermost element. What floats is in the tree's layers.
    pub element: Option<ElementId>,
    /// The theme of the whole window.
    pub theme: &'a Theme,
    /// The same with what is not in the tree, such as the focus.
    pub stage: Stage<'a>,
    /// The typefaces it was laid out with.
    pub fonts: &'a Fonts,
    /// How wide the window is, in points.
    pub width: f64,
    /// How tall it is, in points.
    pub height: f64,
    /// How many pixels there are to a point.
    pub scale: f64,
}

impl Picture<'_> {
    /// Everything there is to draw, as a scene.
    #[must_use]
    pub fn write(&self) -> Staged {
        let canvas = Canvas {
            width: self.width,
            height: self.height,
            scale: self.scale,
        };
        self.stage.write(self.fonts, canvas)
    }

    /// Goes through every element, those beneath first, with where each stands
    /// in the window.
    pub fn each(&self, mut see: impl FnMut(ElementId, &Element)) {
        let floating = self.tree.layers().iter();
        let floating = floating.filter_map(prismata_ui::layer::Layer::element);
        for outermost in self.element.into_iter().chain(floating) {
            let mut waiting = vec![outermost];
            while let Some(id) = waiting.pop() {
                if let Some(element) = self.tree.get(id) {
                    see(id, element);
                    waiting.extend(element.children().iter().rev());
                }
            }
        }
    }
}

/// Draws a window, each time that something in it changed.
pub trait Painter {
    /// Draws all of it.
    fn paint(&mut self, picture: &Picture<'_>);

    /// The system is short of memory. Whatever can be made again is let go of.
    fn spare_memory(&mut self) {}
}

impl<F: FnMut(&Picture<'_>)> Painter for F {
    fn paint(&mut self, picture: &Picture<'_>) {
        self(picture);
    }
}
