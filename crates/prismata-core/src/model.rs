//! Core's component model and its states (core 4.0; CONTRACT §3 and §4), read
//! through typed views over the generated trees, as [`crate::surfaces`] reads
//! the surface recipes.
//!
//! The model is each component's specification: its role, parts, layout, the
//! family of each state, motion ids and availability per system. A state is
//! drawn by its family. Geometry names values of the record by path, and
//! [`geometry`] reads the value at one. [`Sizing`] says how a component takes
//! its width (CONTRACT §10), and [`Growth`] how it makes room for what a state
//! brings (CONTRACT §12 and §13).

use crate::generated::data::DATA;
use crate::generated::geometry::GEOMETRY;
use crate::generated::model::MODEL;
use crate::generated::states::STATES;
use crate::json::Json;
use crate::state::{STATE_FAMILIES, StateFamily};

type Pairs = &'static [(&'static str, Json)];

fn text(node: &'static Json, key: &str) -> Option<&'static str> {
    node.get(key).and_then(Json::as_str)
}

fn items(node: &'static Json, key: &str) -> &'static [Json] {
    node.get(key).and_then(Json::as_array).unwrap_or_default()
}

fn pairs(node: &'static Json, key: &str) -> Pairs {
    node.get(key).and_then(Json::as_object).unwrap_or_default()
}

fn texts(node: &'static Json, key: &str) -> impl Iterator<Item = &'static str> {
    items(node, key).iter().filter_map(Json::as_str)
}

fn family(name: &str) -> Option<StateFamily> {
    STATE_FAMILIES.into_iter().find(|f| f.as_str() == name)
}

/// What a component is for: one of the model's twelve roles, which each
/// system's register maps to that system's semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Starts an action.
    Action,
    /// Turns something on or off.
    Toggle,
    /// Takes typed text.
    TextEntry,
    /// Chooses among values.
    Choice,
    /// Sets a value in a range.
    Range,
    /// Moves between places.
    Navigation,
    /// Reports a status.
    Status,
    /// Holds other content.
    Container,
    /// Rises above the scene.
    Overlay,
    /// Shows media.
    Media,
    /// Draws data.
    Chart,
    /// Shows content.
    Display,
}

impl Role {
    /// Every role, in the schema's order.
    pub const ALL: [Self; 12] = [
        Self::Action,
        Self::Toggle,
        Self::TextEntry,
        Self::Choice,
        Self::Range,
        Self::Navigation,
        Self::Status,
        Self::Container,
        Self::Overlay,
        Self::Media,
        Self::Chart,
        Self::Display,
    ];

    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Toggle => "toggle",
            Self::TextEntry => "text-entry",
            Self::Choice => "choice",
            Self::Range => "range",
            Self::Navigation => "navigation",
            Self::Status => "status",
            Self::Container => "container",
            Self::Overlay => "overlay",
            Self::Media => "media",
            Self::Chart => "chart",
            Self::Display => "display",
        }
    }

    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == name)
    }
}

/// How a component is available on a system (B-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Availability {
    /// Prismata's own, the default.
    Prismata,
    /// The system's control, styled to the baseline.
    NativeStyled,
    /// The system's control in Prismata's place.
    NativeSubstitute,
    /// Exists on this system only.
    PlatformOnly,
    /// Not applicable there.
    NotApplicable,
}

impl Availability {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "prismata" => Some(Self::Prismata),
            "native-styled" => Some(Self::NativeStyled),
            "native-substitute" => Some(Self::NativeSubstitute),
            "platform-only" => Some(Self::PlatformOnly),
            "not-applicable" => Some(Self::NotApplicable),
            _ => None,
        }
    }
}

/// Names an enum whose values are core's words.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$each:meta])* $variant:ident = $word:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$each])* $variant,)* }

        impl $name {
            /// Every one, in core's order.
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// Core's name for it.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $word,)* }
            }

            /// Parses core's name for it.
            #[must_use]
            pub fn parse(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.as_str() == name)
            }
        }
    };
}

pub(crate) use words;

words! {
    /// How a component takes width (CONTRACT §10).
    SizingKind {
        /// As wide as its content.
        Hug = "hug",
        /// As wide as the space it is given, between its minimum and maximum.
        Fill = "fill",
        /// Drawn at one size.
        Fixed = "fixed",
        /// Fills the width and keeps its proportions.
        Ratio = "ratio",
        /// Lays out its children in the width its parent gives.
        Container = "container",
        /// Draws no box of its own.
        None = "none",
    }
}

words! {
    /// What a component does with less room than its minimum (CONTRACT §10).
    Below {
        /// Parts side by side go one above the other.
        Stack = "stack",
        /// Its items flow onto further rows.
        Wrap = "wrap",
        /// What does not fit folds into a More menu.
        Collapse = "collapse",
        /// Its content scrolls sideways inside it.
        Scroll = "scroll",
        /// Its columns become rows.
        Reflow = "reflow",
        /// Its options become a select.
        Select = "select",
        /// Fewer ticks and labels.
        Simplify = "simplify",
        /// One line with an ellipsis, where the full text stays reachable.
        Truncate = "truncate",
        /// It grows taller instead.
        Grow = "grow",
        /// Its boxes narrow until they fit, and stay as tall.
        Shrink = "shrink",
    }
}

words! {
    /// The step between the parts of a component once its rule has moved them
    /// (CONTRACT §10).
    Between {
        /// A line that moves under what it belongs to.
        Bound = "bound",
        /// Things of a kind.
        Item = "item",
        /// Actions under their text.
        Group = "group",
        /// Blocks of a view.
        Section = "section",
        /// Parts of a view that stand by themselves.
        Region = "region",
        /// One of the first three, by what the parts are to each other.
        Relationship = "relationship",
    }
}

words! {
    /// The way a component grows for a sub-element (CONTRACT §12).
    GrowthAxis {
        /// Wider.
        Width = "width",
        /// Taller.
        Height = "height",
        /// Not at all: the room is already there.
        None = "none",
    }
}

words! {
    /// Where the room opens (CONTRACT §12).
    GrowthSide {
        /// Before the content, in reading order.
        Leading = "leading",
        /// After the content.
        Trailing = "trailing",
        /// Under the content.
        Below = "below",
        /// In the place of what was there.
        Replaces = "replaces",
    }
}

/// A named size of the sizing contract, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// At comfortable density.
    pub comfortable: f64,
    /// At compact density.
    pub compact: f64,
}

/// The size `name` of `group` (`min` or `max`) in core's sizing numbers.
fn size(group: &str, name: &str) -> Option<Size> {
    let value = DATA.get("sizing")?.get(group)?.get(name)?;
    match value.as_f64() {
        Some(one) => Some(Size {
            comfortable: one,
            compact: one,
        }),
        None => Some(Size {
            comfortable: value.get("comfortable")?.as_f64()?,
            compact: value.get("compact")?.as_f64()?,
        }),
    }
}

/// How a component takes its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizing(&'static Json);

impl Sizing {
    /// How it takes width.
    #[must_use]
    pub fn kind(&self) -> Option<SizingKind> {
        text(self.0, "kind").and_then(SizingKind::parse)
    }
    /// What it does with less room than its minimum.
    #[must_use]
    pub fn below(&self) -> Option<Below> {
        text(self.0, "below").and_then(Below::parse)
    }
    /// The step between its parts once [`below`](Self::below) has moved them.
    #[must_use]
    pub fn between(&self) -> Option<Between> {
        text(self.0, "between").and_then(Between::parse)
    }
    /// The name of its minimum.
    #[must_use]
    pub fn min_name(&self) -> Option<&'static str> {
        text(self.0, "min")
    }
    /// Its minimum width.
    #[must_use]
    pub fn min(&self) -> Option<Size> {
        self.min_name().and_then(|n| size("min", n))
    }
    /// The name of its maximum.
    #[must_use]
    pub fn max_name(&self) -> Option<&'static str> {
        text(self.0, "max")
    }
    /// Its maximum width. For `bubble` it is a fraction of the thread's width.
    #[must_use]
    pub fn max(&self) -> Option<Size> {
        self.max_name().and_then(|n| size("max", n))
    }
    /// The exception to the target it has leave for, such as `calendar-day`.
    #[must_use]
    pub fn exception(&self) -> Option<&'static str> {
        text(self.0, "exception")
    }
}

/// How a component makes room for what a state brings, and gives it back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth(&'static Json);

impl Growth {
    /// The state that brings it.
    #[must_use]
    pub fn state(&self) -> &'static str {
        text(self.0, "state").unwrap_or_default()
    }
    /// Which of the eight approved patterns it follows, `A` to `H`.
    #[must_use]
    pub fn pattern(&self) -> &'static str {
        text(self.0, "pattern").unwrap_or_default()
    }
    /// What arrives, such as `loading ring`; `None` where nothing new does.
    #[must_use]
    pub fn sub_element(&self) -> Option<&'static str> {
        text(self.0, "subElement")
    }
    /// The way the component grows.
    #[must_use]
    pub fn axis(&self) -> Option<GrowthAxis> {
        text(self.0, "axis").and_then(GrowthAxis::parse)
    }
    /// Where the room opens.
    #[must_use]
    pub fn side(&self) -> Option<GrowthSide> {
        text(self.0, "side").and_then(GrowthSide::parse)
    }
    /// The path of the sub-element's size.
    #[must_use]
    pub fn size(&self) -> Option<&'static str> {
        text(self.0, "size")
    }
    /// The path of the gap beside it.
    #[must_use]
    pub fn gap(&self) -> Option<&'static str> {
        text(self.0, "gap")
    }
    /// The recipe that opens the room.
    #[must_use]
    pub fn enter(&self) -> Option<&'static str> {
        text(self.0, "enter")
    }
    /// The recipe that closes it.
    #[must_use]
    pub fn exit(&self) -> Option<&'static str> {
        text(self.0, "exit")
    }
    /// How long what arrived stays, in milliseconds, once `enter` has settled
    /// and before `exit` plays; `None` where the state itself decides.
    #[must_use]
    pub fn hold_ms(&self) -> Option<f64> {
        self.0.get("hold")?.as_f64()
    }
    /// How the label changes with the state, where core rules it.
    #[must_use]
    pub fn label(&self) -> Option<LabelChange> {
        text(self.0, "label").and_then(LabelChange::parse)
    }
}

words! {
    /// How a label changes as a component grows (CONTRACT §12).
    LabelChange {
        /// The word changes as the movement begins, both ways, with no
        /// cross-fade, while the width eases.
        AtOnce = "at-once",
    }
}

words! {
    /// What a component follows (CONTRACT §16).
    FollowedInput {
        /// How far its content has scrolled.
        Scroll = "scroll",
    }
}

/// A change that follows an input, on no clock and no curve of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follows(&'static Json);

impl Follows {
    /// What it follows.
    #[must_use]
    pub fn input(&self) -> Option<FollowedInput> {
        text(self.0, "input").and_then(FollowedInput::parse)
    }
    /// The state at the start of the distance.
    #[must_use]
    pub fn from(&self) -> &'static str {
        text(self.0, "from").unwrap_or_default()
    }
    /// The state at its end.
    #[must_use]
    pub fn to(&self) -> &'static str {
        text(self.0, "to").unwrap_or_default()
    }
    /// The distance it takes, in points.
    #[must_use]
    pub fn distance(&self) -> f64 {
        self.0.get("distance").and_then(Json::as_f64).unwrap_or(0.0)
    }
    /// How far along it is after `travelled` points, 0 to 1. With
    /// `reduce_motion` it changes at once, when the distance is passed.
    #[must_use]
    pub fn progress(&self, travelled: f64, reduce_motion: bool) -> f64 {
        let distance = self.distance();
        if travelled >= distance {
            1.0
        } else if reduce_motion || travelled.is_nan() {
            0.0
        } else {
            (travelled / distance).clamp(0.0, 1.0)
        }
    }
}

words! {
    /// The keyboard pattern a composite component is built to (CONTRACT §16).
    KeyboardPattern {
        /// Cells in rows, one tab stop.
        Grid = "grid",
        /// Plain buttons, each a tab stop.
        Buttons = "buttons",
        /// Items that open and close.
        Tree = "tree",
        /// A divider that moves.
        Separator = "separator",
        /// Options in one list.
        Listbox = "listbox",
        /// A field with a list.
        Combobox = "combobox",
        /// One choice of several.
        RadioGroup = "radiogroup",
        /// Commands.
        Menu = "menu",
    }
}

/// How a composite component answers the keyboard, where the common patterns
/// leave it open. Ruled for every web library (CONTRACT §16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyboard(&'static Json);

impl Keyboard {
    /// The pattern to build.
    #[must_use]
    pub fn pattern(&self) -> Option<KeyboardPattern> {
        text(self.0, "pattern").and_then(KeyboardPattern::parse)
    }
    /// The rule, in core's words.
    #[must_use]
    pub fn says(&self) -> &'static str {
        text(self.0, "says").unwrap_or_default()
    }
}

/// A rule that holds for every composite component: `disabledItems` or
/// `floating`, in core's words.
#[must_use]
pub fn composite_rule(name: &str) -> Option<&'static str> {
    text(MODEL.get("index")?, name)
}

/// The record's value at a `path` the model's geometry names: a length in
/// points unless its unit says otherwise, or a word of Prismata's own.
#[must_use]
pub fn geometry(path: &str) -> Option<&'static Json> {
    GEOMETRY.get("paths")?.get(path)?.get("value")
}

/// A component of the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Component(&'static Json);

impl Component {
    /// Its id, such as `date-picker`.
    #[must_use]
    pub fn id(&self) -> &'static str {
        text(self.0, "id").unwrap_or_default()
    }
    /// Its display name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        text(self.0, "name").unwrap_or_default()
    }
    /// Its category, such as `inputs`.
    #[must_use]
    pub fn category(&self) -> &'static str {
        text(self.0, "category").unwrap_or_default()
    }
    /// Its role.
    #[must_use]
    pub fn role(&self) -> Option<Role> {
        text(self.0, "role").and_then(Role::parse)
    }
    /// How its parts are laid out: `row`, `column`, `stack` or `layer`.
    #[must_use]
    pub fn direction(&self) -> Option<&'static str> {
        self.0.get("layout").and_then(|l| text(l, "direction"))
    }
    /// The components it is composed of.
    pub fn uses(&self) -> impl Iterator<Item = &'static str> {
        texts(self.0, "uses")
    }
    /// Its top-level parts, in drawing order.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        items(self.0, "parts").iter().map(Part)
    }
    /// Its states.
    pub fn states(&self) -> impl Iterator<Item = State> {
        pairs(self.0, "states")
            .iter()
            .map(|(name, node)| State { name, node })
    }
    /// The state `name`.
    #[must_use]
    pub fn state(&self, name: &str) -> Option<State> {
        self.states().find(|s| s.name == name)
    }
    /// The ids of the motion recipes it plays.
    pub fn motion(&self) -> impl Iterator<Item = &'static str> {
        texts(self.0, "motion")
    }
    /// How it takes its size.
    #[must_use]
    pub fn sizing(&self) -> Option<Sizing> {
        self.0.get("sizing").map(Sizing)
    }
    /// How it answers the keyboard, where core rules it.
    #[must_use]
    pub fn keyboard(&self) -> Option<Keyboard> {
        self.0.get("keyboard").map(Keyboard)
    }
    /// How it makes room for what each state brings.
    pub fn grows(&self) -> impl Iterator<Item = Growth> {
        items(self.0, "grows").iter().map(Growth)
    }
    /// The input it changes with, where it follows one.
    #[must_use]
    pub fn follows(&self) -> Option<Follows> {
        self.0.get("follows").map(Follows)
    }
    /// Its availability on `system` (`windows`, `linux`, `macos`, `ios`,
    /// `android`, `tv` or `web`).
    #[must_use]
    pub fn availability(&self, system: &str) -> Option<Availability> {
        self.0
            .get("availability")
            .and_then(|a| text(a, system))
            .and_then(Availability::parse)
    }
}

/// A part of a component or a pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part(&'static Json);

impl Part {
    /// Its name, as the baseline names its layer.
    #[must_use]
    pub fn name(&self) -> &'static str {
        text(self.0, "name").unwrap_or_default()
    }
    /// Its kind, such as `shell` or `label`; `None` for a pattern's instance.
    #[must_use]
    pub fn kind(&self) -> Option<&'static str> {
        text(self.0, "kind")
    }
    /// The shared pattern it is an instance of.
    #[must_use]
    pub fn pattern(&self) -> Option<Pattern> {
        text(self.0, "pattern").and_then(pattern)
    }
    /// The variant of that pattern.
    #[must_use]
    pub fn variant(&self) -> Option<&'static str> {
        text(self.0, "variant")
    }
    /// Whether this instance draws the pattern's optional part `name` in the
    /// state `state`.
    #[must_use]
    pub fn draws(&self, name: &str, state: &str) -> bool {
        match self.0.get("with").and_then(|w| w.get(name)) {
            Some(Json::Bool(drawn)) => *drawn,
            Some(Json::Array(states)) => states.iter().any(|s| s.as_str() == Some(state)),
            _ => false,
        }
    }
    /// The surface it wears, an id of `surfaces.json`.
    #[must_use]
    pub fn surface(&self) -> Option<&'static str> {
        text(self.0, "surface")
    }
    /// Whether it stands `raised` or `dipped`.
    #[must_use]
    pub fn form(&self) -> Option<&'static str> {
        text(self.0, "form")
    }
    /// Its elevation level.
    #[must_use]
    pub fn level(&self) -> Option<&'static str> {
        text(self.0, "level")
    }
    /// The step of the type scale its text takes.
    #[must_use]
    pub fn type_step(&self) -> Option<&'static str> {
        text(self.0, "type")
    }
    /// Its own role, where it has one.
    #[must_use]
    pub fn role(&self) -> Option<Role> {
        text(self.0, "role").and_then(Role::parse)
    }
    /// The states it is drawn in; empty where it is always drawn.
    pub fn when(&self) -> impl Iterator<Item = &'static str> {
        texts(self.0, "when")
    }
    /// Whether an instance chooses to draw it.
    #[must_use]
    pub fn is_optional(&self) -> bool {
        matches!(self.0.get("optional"), Some(Json::Bool(true)))
    }
    /// The component it is an instance of.
    #[must_use]
    pub fn component(&self) -> Option<&'static str> {
        text(self.0, "component")
    }
    /// Its geometry: a name, and the path of the record's value for it.
    pub fn geometry(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        pairs(self.0, "geometry")
            .iter()
            .filter_map(|(k, v)| Some((*k, v.as_str()?)))
    }
    /// The parts inside it, in drawing order.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        items(self.0, "parts").iter().map(Part)
    }
}

/// A state of a component.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    name: &'static str,
    node: &'static Json,
}

impl State {
    /// Its name, such as `pressed`.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// The family that says how the material bends.
    #[must_use]
    pub fn family(&self) -> Option<StateFamily> {
        text(self.node, "family").and_then(family)
    }
    /// What it changes on named parts.
    pub fn changes(&self) -> impl Iterator<Item = (&'static str, Change)> {
        pairs(self.node, "parts")
            .iter()
            .map(|(name, node)| (*name, Change(node)))
    }
}

/// What a state changes on one part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change(&'static Json);

impl Change {
    fn flag(self, key: &str) -> bool {
        matches!(self.0.get(key), Some(Json::Bool(true)))
    }
    /// The part's own family in this state.
    #[must_use]
    pub fn family(&self) -> Option<StateFamily> {
        text(self.0, "family").and_then(family)
    }
    /// The part appears in this state.
    #[must_use]
    pub fn appears(&self) -> bool {
        self.flag("appears")
    }
    /// The part is hidden in this state.
    #[must_use]
    pub fn hidden(&self) -> bool {
        self.flag("hidden")
    }
    /// The part is lifted in this state.
    #[must_use]
    pub fn lift(&self) -> bool {
        self.flag("lift")
    }
    /// The part takes the selected tint.
    #[must_use]
    pub fn is_selected(&self) -> bool {
        text(self.0, "tint") == Some("selected")
    }
    /// The signal it shows: `success`, `attention`, `danger` or `info`.
    #[must_use]
    pub fn signal(&self) -> Option<&'static str> {
        text(self.0, "signal")
    }
    /// Which end it sits at, `start` or `end`.
    #[must_use]
    pub fn at(&self) -> Option<&'static str> {
        text(self.0, "at")
    }
}

/// Parts several components share, such as the button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pattern(&'static Json);

impl Pattern {
    /// The variant an instance takes when it names none.
    #[must_use]
    pub fn default_variant(&self) -> Option<&'static str> {
        text(self.0, "defaultVariant")
    }
    /// Its variants' names.
    pub fn variants(&self) -> impl Iterator<Item = &'static str> {
        pairs(self.0, "variants").iter().map(|(name, _)| *name)
    }
    /// Whether `variant` leaves the part `name` out.
    #[must_use]
    pub fn hides(&self, variant: &str, name: &str) -> bool {
        self.0
            .get("variants")
            .and_then(|v| v.get(variant))
            .is_some_and(|v| texts(v, "hidden").any(|p| p == name))
    }
    /// Its parts, in drawing order.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        items(self.0, "parts").iter().map(Part)
    }
}

/// Every component, category by category in the index's order.
pub fn components() -> impl Iterator<Item = Component> {
    items(&MODEL, "files")
        .iter()
        .filter_map(Json::as_str)
        .filter_map(|file| MODEL.get(file))
        .flat_map(|category| items(category, "components"))
        .map(Component)
}

/// The component `id`.
#[must_use]
pub fn component(id: &str) -> Option<Component> {
    components().find(|c| c.id() == id)
}

/// The shared pattern `name`.
#[must_use]
pub fn pattern(name: &str) -> Option<Pattern> {
    MODEL
        .get("patterns")?
        .get("patterns")?
        .get(name)
        .map(Pattern)
}

/// The family `states.json` gives each state of the component `id`.
pub fn recorded_families(
    id: &str,
) -> impl Iterator<Item = (&'static str, Option<StateFamily>)> + use<> {
    items(&STATES, "components")
        .iter()
        .find(|c| text(c, "id") == Some(id))
        .map_or(&[][..], |c| pairs(c, "states"))
        .iter()
        .map(|(name, f)| (*name, f.as_str().and_then(family)))
}

/// A recipe of `states.json`: `control`, `skeleton` or `progressBar`.
#[must_use]
pub fn state_recipe(name: &str) -> Option<&'static Json> {
    STATES.get("recipes")?.get(name)
}

/// The layers `states.json` resolves for a palette and a mode (`light` or
/// `dark`), at the default settings.
#[must_use]
pub fn resolved(palette: &str, mode: &str) -> Option<&'static Json> {
    STATES.get("resolved")?.get(palette)?.get(mode)
}
