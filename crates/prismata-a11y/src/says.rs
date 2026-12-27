//! What a component says of itself.

use accesskit::{CustomAction, Invalid, Live, Node, Toggled};

use crate::is::Is;

/// How a thing that is on or off is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Checked {
    /// It is not.
    No,
    /// It is.
    Yes,
    /// Some of what it stands for is, and some is not.
    Some,
}

impl From<bool> for Checked {
    fn from(yes: bool) -> Self {
        if yes { Self::Yes } else { Self::No }
    }
}

/// What a thing is set to.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// These words.
    Words(String),
    /// A number.
    Number {
        /// The number. Nothing where it is not known, as when it is not said how
        /// far something has come.
        now: Option<f64>,
        /// The least it can be.
        least: f64,
        /// The most it can be.
        most: f64,
        /// How much one step is, where a person changes it.
        step: Option<f64>,
        /// How it is said, where a number alone does not say it: "3 of 8", or
        /// "loud".
        words: Option<String>,
    },
}

/// What a component says of itself, besides what is seen on it.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a state of its own that a component says"
)]
pub struct Says {
    /// What it is.
    pub is: Option<Is>,
    /// What it is called, where that is not what is written on it.
    pub name: Option<String>,
    /// More about it: what it is for, or what is wrong with it.
    pub detail: Option<String>,
    /// What it is set to.
    pub value: Option<Value>,
    /// Whether it is the one that is chosen, or one of those.
    pub selected: Option<bool>,
    /// Whether it is on.
    pub checked: Option<Checked>,
    /// Whether what it opens is open.
    pub expanded: Option<bool>,
    /// What would be typed in it, as it is shown while it is empty.
    pub example: Option<String>,
    /// It is at work, and is not to be read until it is done.
    pub busy: bool,
    /// Something has to be filled in or chosen.
    pub required: bool,
    /// It can be read and not changed.
    pub read_only: bool,
    /// Something is wrong with it. `detail` says what.
    pub invalid: bool,
    /// More than one of what it holds may be chosen.
    pub many: bool,
    /// It is nothing to who does not see it, and neither is what it holds.
    pub hidden: bool,
    /// It goes up and down by steps, without a drag.
    pub adjusts: bool,
    /// How many things it is inside, of its own kind. The outermost is none.
    pub depth: Option<usize>,
    /// What can be done with it besides pressing it, by name. A swipe, a drag to
    /// another place and a double press are each one.
    pub acts: Vec<String>,
}

impl Says {
    /// Whether it says nothing.
    #[must_use]
    pub fn is_silent(&self) -> bool {
        *self == Self::default()
    }

    /// What it says where `outer`, a view around the same thing, says more. The
    /// outer one knows what the thing is used for, and where both say something
    /// it is right.
    #[must_use]
    pub fn and(self, outer: Self) -> Self {
        let mut acts = self.acts;
        acts.extend(outer.acts);
        Self {
            is: outer.is.or(self.is),
            name: outer.name.or(self.name),
            detail: outer.detail.or(self.detail),
            value: outer.value.or(self.value),
            selected: outer.selected.or(self.selected),
            checked: outer.checked.or(self.checked),
            expanded: outer.expanded.or(self.expanded),
            example: outer.example.or(self.example),
            busy: self.busy || outer.busy,
            required: self.required || outer.required,
            read_only: self.read_only || outer.read_only,
            invalid: self.invalid || outer.invalid,
            many: self.many || outer.many,
            hidden: self.hidden || outer.hidden,
            adjusts: self.adjusts || outer.adjusts,
            depth: outer.depth.or(self.depth),
            acts,
        }
    }

    /// Writes all but the name and the value's words into a node.
    pub fn tell(&self, is: Is, node: &mut Node) {
        if let Some(detail) = &self.detail {
            node.set_description(detail.clone());
        }
        if let Some(example) = &self.example {
            node.set_placeholder(example.clone());
        }
        if let Some(Value::Number {
            now,
            least,
            most,
            step,
            ..
        }) = &self.value
        {
            // Without a number a bar only says that something is at work.
            if let Some(now) = now {
                node.set_numeric_value(*now);
                node.set_min_numeric_value(*least);
                node.set_max_numeric_value(*most);
            }
            if let Some(step) = step {
                node.set_numeric_value_step(*step);
            }
        }
        if let Some(selected) = self.selected {
            node.set_selected(selected);
        }
        if let Some(checked) = self.checked {
            node.set_toggled(match checked {
                Checked::No => Toggled::False,
                Checked::Yes => Toggled::True,
                Checked::Some => Toggled::Mixed,
            });
        }
        if let Some(expanded) = self.expanded {
            node.set_expanded(expanded);
        }
        if self.busy {
            node.set_busy();
        }
        if self.required {
            node.set_required();
        }
        if self.read_only {
            node.set_read_only();
        }
        if self.invalid {
            node.set_invalid(Invalid::True);
        }
        if self.many {
            node.set_multiselectable();
        }
        match is {
            Is::Status => node.set_live(Live::Polite),
            Is::Alert => node.set_live(Live::Assertive),
            _ => {}
        }
        let level = match is {
            Is::Heading(level) => Some(usize::from(level.saturating_sub(1))),
            _ => self.depth,
        };
        if let Some(level) = level {
            node.set_level(level);
        }
        if !self.acts.is_empty() {
            let named = (0_i32..).zip(&self.acts);
            let acts = named.map(|(id, name)| CustomAction {
                id,
                description: name.as_str().into(),
            });
            node.set_custom_actions(acts.collect::<Vec<_>>());
        }
    }
}
