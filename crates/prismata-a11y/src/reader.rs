//! Tells the systems only what differs from last time.

use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};

use crate::announce::Announcement;
use accesskit::{Action, ActionRequest, Node, NodeId, Role, Toggled, TreeId, TreeInfo, TreeUpdate};

/// Everything there is on a screen, for who hears it.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Every node, and what it says.
    pub nodes: HashMap<NodeId, Node>,
    /// The outermost: the window.
    pub window: NodeId,
    /// What has the focus, or the window.
    pub focus: NodeId,
}

impl Screen {
    fn outline(&self, id: NodeId, deep: usize, f: &mut Formatter<'_>) -> fmt::Result {
        let Some(node) = self.nodes.get(&id) else {
            return Ok(());
        };
        for _ in 0..deep {
            f.write_str("  ")?;
        }
        write!(f, "{:?}", node.role())?;
        if let Some(level) = node.level() {
            write!(f, " {}", level.saturating_add(1))?;
        }
        if let Some(label) = node.label() {
            write!(f, " \"{label}\"")?;
        }
        let runs = node.children().iter().filter_map(|c| self.nodes.get(c));
        let runs = runs.filter(|n| n.role() == Role::TextRun);
        let typed: String = runs.clone().filter_map(Node::value).collect();
        let typed = (runs.count() > 0).then_some(typed.as_str());
        if let Some(value) = node.value().or(typed) {
            write!(f, " = \"{value}\"")?;
        }
        if let Some((now, most)) = node.numeric_value().zip(node.max_numeric_value()) {
            write!(f, " {now} of {most}")?;
        }
        if let Some(detail) = node.description() {
            write!(f, " ({detail})")?;
        }
        if let Some(place) = node.position_in_set() {
            write!(f, " #{}", place.saturating_add(1))?;
        }
        if let Some(count) = node.size_of_set() {
            write!(f, " [{count}]")?;
        }
        let toggled = node.toggled().map(|t| match t {
            Toggled::False => "off",
            Toggled::True => "on",
            Toggled::Mixed => "partly on",
        });
        let selected = node
            .is_selected()
            .map(|s| if s { "chosen" } else { "not chosen" });
        let expanded = node
            .is_expanded()
            .map(|e| if e { "open" } else { "closed" });
        let states = [
            toggled,
            selected,
            expanded,
            node.is_disabled().then_some("disabled"),
            node.is_required().then_some("required"),
            node.is_read_only().then_some("read only"),
            node.is_busy().then_some("busy"),
            node.invalid().map(|_| "wrong"),
            node.is_modal().then_some("modal"),
            node.live().map(|_| "read when it changes"),
            (self.focus == id && id != self.window).then_some("focus"),
        ];
        for state in states.into_iter().flatten() {
            write!(f, ", {state}")?;
        }
        let does = [
            (Action::Click, "press"),
            (Action::Increment, "more and less"),
            (Action::ShowContextMenu, "menu"),
            (Action::ScrollUp, "scroll up"),
            (Action::ScrollDown, "scroll down"),
            (Action::ScrollLeft, "scroll left"),
            (Action::ScrollRight, "scroll right"),
        ];
        let does = does
            .iter()
            .filter(|(action, _)| node.supports_action(*action));
        let named = node.custom_actions().iter().map(|a| &*a.description);
        let does: Vec<_> = does.map(|(_, name)| *name).chain(named).collect();
        if !does.is_empty() {
            write!(f, " <{}>", does.join(", "))?;
        }
        f.write_str("\n")?;
        let runs = typed.is_some();
        for child in node.children().iter().filter(|_| !runs) {
            self.outline(*child, deep.saturating_add(1), f)?;
        }
        Ok(())
    }
}

/// The tree as a person would read it, a line to a node, for a test to keep.
impl Display for Screen {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.outline(self.window, 0, f)
    }
}

/// What an adapter is told, and what is said.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Told {
    /// What differs from last time. Nothing where nothing does.
    pub update: Option<TreeUpdate>,
    /// What is said aloud, the first first.
    pub say: Vec<Announcement>,
}

/// A screen that assistive technology reads and works. A bridge to a system
/// holds one, and knows nothing else of the library.
///
/// The system may ask while the library is busy with something else. There is no
/// answer then, and all of it is told after the next frame.
pub trait Source {
    /// Everything there is, for who has just come.
    fn whole(&self) -> Option<TreeUpdate>;

    /// What differs since either of these was last asked.
    fn changes(&self) -> Told;

    /// Does what is asked.
    fn act(&self, request: &ActionRequest);

    /// How many of the units that the system's adapter counts in there are to a
    /// point. The bridge says so, because only it knows the adapter.
    fn set_scale(&self, scale: f64);

    /// What was told last of one node. Nothing where it is not there. No system's
    /// adapter passes on all that a node says, and a bridge adds the rest.
    fn node(&self, node: NodeId) -> Option<Node>;

    /// What was told last to have the focus.
    fn focus(&self) -> Option<NodeId>;

    /// The nodes that were told last with something to be done by its name.
    fn named(&self) -> Vec<NodeId>;
}

/// What was told last, for one window.
///
/// Every system's adapter keeps the tree itself and is told what is new in it.
/// So this compares, and no part of the library has to remember to say that
/// something changed.
#[derive(Debug, Default)]
pub struct Reader {
    told: HashMap<NodeId, Node>,
    focus: Option<NodeId>,
    /// What says how it is and is not there now, and its words, the oldest
    /// first.
    gone: Vec<(NodeId, Words)>,
    /// What came back as it was, and is not to be read again for that.
    back: HashMap<NodeId, Words>,
}

/// What is read of a node that says how it is: its name and its value.
type Words = (Option<String>, Option<String>);

fn words(node: &Node) -> Words {
    (
        node.label().map(str::to_owned),
        node.value().map(str::to_owned),
    )
}

/// How many are remembered. A message that comes and goes is another each time.
const GONE: usize = 32;

impl Reader {
    /// Nobody has been told anything.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The next time all of it is told: a screen reader was started, or stopped
    /// listening.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Whether a node was told of.
    #[must_use]
    pub fn knows(&self, node: NodeId) -> bool {
        self.told.contains_key(&node)
    }

    /// What was told last of a node.
    #[must_use]
    pub fn node(&self, node: NodeId) -> Option<&Node> {
        self.told.get(&node)
    }

    /// What was told last to have the focus.
    #[must_use]
    pub fn focus(&self) -> Option<NodeId> {
        self.focus
    }

    /// The nodes that were told last with something to be done by its name.
    #[must_use]
    pub fn named(&self) -> Vec<NodeId> {
        let told = self.told.iter();
        let named = told.filter(|(_, node)| !node.custom_actions().is_empty());
        named.map(|(id, _)| *id).collect()
    }

    /// What is beneath a dialog is not told, and comes back when that closes. The
    /// systems read whatever says how it is as it comes, so one that comes back
    /// with the words it had is a quiet thing until it has others.
    fn hush(&mut self, screen: &mut Screen) {
        let left = |id: &NodeId| !screen.nodes.contains_key(id);
        let told = self.told.iter().filter(|(id, _)| left(id));
        let says = told.filter(|(id, node)| node.live().is_some() || self.back.contains_key(id));
        self.gone.extend(says.map(|(id, node)| (*id, words(node))));
        self.back.retain(|id, _| !left(id));
        let many = self.gone.len().saturating_sub(GONE);
        self.gone.drain(..many);
        for (id, node) in &mut screen.nodes {
            if node.live().is_none() {
                continue;
            }
            let now = words(node);
            if let Some(at) = self.gone.iter().position(|(gone, _)| gone == id) {
                let (_, before) = self.gone.remove(at);
                if before == now {
                    self.back.insert(*id, before);
                }
            }
            if self.back.get(id) == Some(&now) {
                node.clear_live();
            } else {
                self.back.remove(id);
            }
        }
    }

    /// What differs on `screen`, in the order of the nodes' names. Nothing where
    /// nothing does.
    pub fn tell(&mut self, mut screen: Screen) -> Option<TreeUpdate> {
        self.hush(&mut screen);
        let first = self.focus.is_none();
        let new = |(id, node): &(&NodeId, &Node)| self.told.get(*id) != Some(*node);
        let differs = screen.nodes.iter().filter(new);
        let mut nodes: Vec<_> = differs.map(|(id, node)| (*id, node.clone())).collect();
        nodes.sort_unstable_by_key(|(id, _)| *id);
        // What is gone is in none of these, and what held it is.
        let moved = self.focus != Some(screen.focus);
        self.told = screen.nodes;
        self.focus = Some(screen.focus);
        (moved || !nodes.is_empty()).then(|| TreeUpdate {
            nodes,
            tree: first.then(|| TreeInfo {
                root: screen.window,
                toolkit_name: Some("Prismata Rust".to_owned()),
                toolkit_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            tree_id: TreeId::ROOT,
            focus: screen.focus,
        })
    }
}
