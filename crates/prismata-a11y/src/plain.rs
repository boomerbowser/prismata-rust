//! A screen for the systems whose own interface has fewer words.
//!
//! Windows and Linux have no place for what can be done with something by its
//! name. A person finds a button for it inside the thing instead, as their own
//! lists have. Linux's adapter has no way to say something that nobody asked
//! for either, and there a line that says how it is comes and goes with it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use accesskit::{Action, ActionData, ActionRequest, Live, Node, NodeId, Role, TreeId, TreeUpdate};

use crate::announce::{Announcement, Occasion};
use crate::reader::{Source, Told};

/// A source, with nodes in place of what a system has no words for.
pub struct Plain {
    source: Rc<dyn Source>,
    /// What each button does: with which node, and which of its acts.
    buttons: RefCell<HashMap<NodeId, (NodeId, i32)>>,
    /// Announcements are lines on the screen.
    writes: bool,
    window: Cell<Option<NodeId>>,
    line: RefCell<Option<(NodeId, Announcement)>>,
    lines: Cell<u64>,
}

impl core::fmt::Debug for Plain {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Plain")
            .field("writes", &self.writes)
            .finish_non_exhaustive()
    }
}

/// The bit that no element's name has. The words of a field have it, too, with
/// the number of a stretch in [`WHICH`], from nought up. These count down from
/// the other end.
const MADE: u64 = 1 << 63;
const WHICH: u32 = 44;
const MOST: u64 = 0x7_FFFF;

fn button_of(node: NodeId, which: i32) -> Option<NodeId> {
    let which = u64::try_from(which).ok().filter(|w| *w < MOST / 2)?;
    let place = MOST.saturating_sub(which) << WHICH;
    Some(NodeId(MADE | place | (node.0 & ((1 << WHICH) - 1))))
}

/// A line's own name. The window's is the very last of all, and these are some
/// way before it.
fn line_of(count: u64) -> NodeId {
    const FROM: u64 = u64::MAX - 0x1_0000;
    NodeId(FROM.saturating_add(count & 0xFFF))
}

impl Plain {
    /// A screen as it is on a system that has no place for named acts.
    #[must_use]
    pub fn new(source: Rc<dyn Source>) -> Self {
        Self {
            source,
            buttons: RefCell::default(),
            writes: false,
            window: Cell::new(None),
            line: RefCell::default(),
            lines: Cell::new(0),
        }
    }

    /// What is said aloud is a line on the screen, too, because the system's
    /// adapter reads nothing else unasked.
    #[must_use]
    pub fn writing(mut self) -> Self {
        self.writes = true;
        self
    }

    fn with_buttons(&self, mut update: TreeUpdate) -> TreeUpdate {
        let mut buttons = self.buttons.borrow_mut();
        let mut made = Vec::new();
        for (id, node) in &mut update.nodes {
            for act in node.custom_actions().to_vec() {
                let Some(name) = button_of(*id, act.id) else {
                    continue;
                };
                let mut button = Node::new(Role::Button);
                button.set_label(act.description);
                if let Some(bounds) = node.bounds() {
                    button.set_bounds(bounds);
                }
                if node.is_disabled() {
                    button.set_disabled();
                } else {
                    button.add_action(Action::Click);
                }
                node.push_child(name);
                buttons.insert(name, (*id, act.id));
                made.push((name, button));
            }
        }
        // What an act was of may be gone.
        if !made.is_empty() {
            buttons.retain(|_, (node, _)| self.source.node(*node).is_some());
        }
        update.nodes.extend(made);
        update
    }

    /// Hangs the line that was written last beneath the window, wherever the
    /// window is told.
    fn with_line(&self, update: &mut TreeUpdate) {
        let line = self.line.borrow();
        let Some((name, said)) = line.as_ref() else {
            return;
        };
        let window = self.window.get();
        for (id, node) in &mut update.nodes {
            if Some(*id) == window {
                node.push_child(*name);
            }
        }
        let mut node = Node::new(Role::Label);
        node.set_value(said.words.clone());
        node.set_live(match said.occasion {
            Occasion::Urgent => Live::Assertive,
            Occasion::Opened | Occasion::Asked => Live::Polite,
        });
        update.nodes.push((*name, node));
    }

    fn write(&self, said: Announcement, told: &mut Told) {
        let Some(window) = self.window.get() else {
            return;
        };
        // Another name each time, or the same words twice would be said once.
        let count = self.lines.get();
        self.lines.set(count.wrapping_add(1));
        *self.line.borrow_mut() = Some((line_of(count), said));
        let update = told.update.get_or_insert_with(|| TreeUpdate {
            nodes: Vec::new(),
            tree: None,
            tree_id: TreeId::ROOT,
            focus: self.source.focus().unwrap_or(window),
        });
        if update.nodes.iter().all(|(id, _)| *id != window) {
            update
                .nodes
                .extend(self.source.node(window).map(|node| (window, node)));
        }
    }
}

impl Source for Plain {
    fn whole(&self) -> Option<TreeUpdate> {
        let update = self.source.whole()?;
        self.window.set(update.tree.as_ref().map(|t| t.root));
        // What was said before anyone listened is not said to them.
        *self.line.borrow_mut() = None;
        Some(self.with_buttons(update))
    }

    fn changes(&self) -> Told {
        let mut told = self.source.changes();
        // These systems' readers read a dialog by themselves as it opens.
        told.say.retain(|said| said.occasion != Occasion::Opened);
        if let Some(root) = told.update.as_ref().and_then(|u| u.tree.as_ref()) {
            self.window.set(Some(root.root));
        }
        if self.writes
            && let Some(last) = told.say.pop()
        {
            // One line holds all of them, or only the last would be read.
            let words = told.say.drain(..).map(|s| s.words);
            let words = crate::announce::joined(words.chain([last.words]));
            self.write(Announcement { words, ..last }, &mut told);
        }
        told.update = told.update.map(|update| {
            let mut update = self.with_buttons(update);
            self.with_line(&mut update);
            update
        });
        told
    }

    fn act(&self, request: &ActionRequest) {
        let button = self.buttons.borrow().get(&request.target_node).copied();
        let Some((target_node, which)) = button else {
            self.source.act(request);
            return;
        };
        if request.action == Action::Click {
            self.source.act(&ActionRequest {
                action: Action::CustomAction,
                target_tree: request.target_tree,
                target_node,
                data: Some(ActionData::CustomAction(which)),
            });
        }
    }

    fn set_scale(&self, scale: f64) {
        self.source.set_scale(scale);
    }

    fn node(&self, node: NodeId) -> Option<Node> {
        self.source.node(node)
    }

    fn focus(&self) -> Option<NodeId> {
        self.source.focus()
    }

    fn named(&self) -> Vec<NodeId> {
        self.source.named()
    }
}
