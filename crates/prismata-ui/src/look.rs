//! The state a component is drawn in, by its family (core's `states.json`).
//!
//! A person does something with it ([`Interaction`]), and it may have a state of
//! its own, as `loading` or `selected`. Core says how each bends the material.
//! What draws it asks for one answer, and keeps no table of its own.

use prismata_core::generated::flat::room;
use prismata_core::model::component;
use prismata_core::state::{StateFamily, state_family_for};

use crate::form::Form;
use crate::route::Interaction;

/// Core's names for what a person does.
const DISABLED: &str = "disabled";
const DRAGGING: &str = "dragging";
/// What a divider calls it.
const RESIZING: &str = "resizing";
const PRESSED: &str = "pressed";
const HOVER: &str = "hover";
const DEFAULT: &str = "default";

/// Where something stands that rises when the focus comes to it across a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stands {
    /// By itself.
    #[default]
    Free,
    /// In a panel.
    InPanel,
    /// In a bar.
    InBar,
}

/// How a component is drawn now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Core's name for the state.
    pub state: &'static str,
    /// How that bends the material.
    pub family: StateFamily,
    /// It has the focus ring, over whatever the state is. The ring never
    /// replaces a state.
    pub ring: bool,
    /// How far it comes up toward the person, in points: the focus across a
    /// room (Meridian, U8-3).
    pub rise: f64,
}

/// How a state of a component bends the material: as the model says for that
/// component, or else as the state's name means.
#[must_use]
pub fn family_of(id: &str, state: &str) -> StateFamily {
    let said = component(id).and_then(|c| c.state(state)?.family());
    said.unwrap_or_else(|| state_family_for(id, state))
}

/// How the component `id` is drawn. `own` is the state it has by itself, such
/// as `selected` or `loading`, and `disabled` is whether it can be used.
///
/// What cannot be used shows nothing else. What is busy keeps its shallow dip
/// whatever is done to it. Then comes what is dragged or held, what is pressed,
/// what is pointed at, and last what it is by itself.
#[must_use]
pub fn look(
    id: &str,
    own: Option<&'static str>,
    disabled: bool,
    now: Interaction,
    form: Form,
    stands: Stands,
) -> Look {
    let held = own.filter(|o| family_of(id, o) == StateFamily::Held);
    let far = form == Form::Room && now.focused && !disabled;
    let has = |state: &str| component(id).is_none_or(|c| c.state(state).is_some());
    let done = [
        (disabled, DISABLED),
        (now.gripped, DRAGGING),
        (now.gripped, RESIZING),
        (now.pressed, PRESSED),
        (now.hovered || far, HOVER),
    ];
    // A state core's model does not give the component is not drawn: the
    // baseline has not drawn it (c69db).
    let mut done = done.into_iter().filter(|(is, state)| *is && has(state));
    let state = match held {
        Some(held) if !(disabled && has(DISABLED)) => held,
        _ => done
            .next()
            .map_or(own.unwrap_or(DEFAULT), |(_, state)| state),
    };
    // Across a room the focus is the pointer, and swells as that does (U8-3).
    // That holds for everything the focus comes to.
    let swells = far && !(now.gripped || now.pressed) && held.is_none();
    let family = if swells {
        StateFamily::Convex
    } else {
        family_of(id, state)
    };
    let rise = match stands {
        _ if !far => 0.0,
        Stands::Free => room::RISE,
        Stands::InPanel => room::RISE_IN_PANEL,
        Stands::InBar => room::RISE_IN_BAR,
    };
    Look {
        state,
        family,
        ring: now.ring,
        rise,
    }
}
