//! What draws a window. `prismata-render` will be one (plan entry F-06).

use prismata_ui::{Element, ElementId, Theme, Tree};

/// A window as it is to be drawn.
#[derive(Debug, Clone, Copy)]
pub struct Picture<'a> {
    /// Everything there is, and where it stands.
    pub tree: &'a Tree,
    /// The outermost element. What floats is in the tree's layers.
    pub element: Option<ElementId>,
    /// The theme of the whole window.
    pub theme: &'a Theme,
    /// How wide the window is, in points.
    pub width: f64,
    /// How tall it is, in points.
    pub height: f64,
    /// How many pixels there are to a point.
    pub scale: f64,
}

impl Picture<'_> {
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
}

impl<F: FnMut(&Picture<'_>)> Painter for F {
    fn paint(&mut self, picture: &Picture<'_>) {
        self(picture);
    }
}
