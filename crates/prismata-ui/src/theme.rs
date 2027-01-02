//! What a part of the screen is drawn with (design 01 §5.3): the product's
//! choices, with what the person asked their system for on top.
//!
//! A theme holds for everything under it, and [`themed`] changes some of it
//! for a part. A view reads one axis at a time through [`Reading`], so one that
//! reads the density is not described again when the mode changes.

use std::cell::Cell;
use std::rc::Rc;

use prismata_core::fidelity::Tier;
use prismata_core::generated::tokens::semantic::range as ranges;
use prismata_core::preferences::{
    AtmosphereStyle, Density, Font, Mode, Overlay, PaletteChoice, Preferences, clamp,
};
use prismata_core::types::Range;
use prismata_platform::SystemSettings;
use prismata_platform::settings::Contrast;
use prismata_scene::surface::{Conditions, Resolution};
use prismata_text::{Family, Setting, Style, Type};

use crate::form::{Facts, Form, SizeClass};
use crate::tree::{Change, ElementId, ScopeId};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// Some of what a theme says, as a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Axes(u32);

impl Axes {
    /// Nothing.
    pub const NONE: Self = Self(0);
    /// The colours.
    pub const PALETTE: Self = Self(1);
    /// Light or dark.
    pub const MODE: Self = Self(1 << 1);
    /// What a dialog arrives over.
    pub const OVERLAY: Self = Self(1 << 2);
    /// How strong Plastic's atmosphere is, and which.
    pub const ATMOSPHERE: Self = Self(1 << 3);
    /// Frost's translucency.
    pub const TRANSLUCENCY: Self = Self(1 << 4);
    /// How deep shadows are.
    pub const ELEVATION: Self = Self(1 << 5);
    /// How round corners are.
    pub const RADIUS: Self = Self(1 << 6);
    /// The spacing.
    pub const DENSITY: Self = Self(1 << 7);
    /// Full or reduced effects.
    pub const EFFECTS: Self = Self(1 << 8);
    /// The typeface.
    pub const FONT: Self = Self(1 << 9);
    /// How fast things move, and whether they do.
    pub const MOTION: Self = Self(1 << 10);
    /// How faithfully materials are drawn.
    pub const FIDELITY: Self = Self(1 << 11);
    /// How much larger the person wants text.
    pub const TEXT_SCALE: Self = Self(1 << 12);
    /// Which way the person reads.
    pub const DIRECTION: Self = Self(1 << 13);
    /// The person's settings that have no axis of their own.
    pub const SYSTEM: Self = Self(1 << 14);

    /// Which form components take.
    pub const FORM: Self = Self(1 << 15);
    /// How wide the window is, by core's breakpoints.
    pub const SIZE: Self = Self(1 << 16);
    /// The language, which some letters are drawn by.
    pub const LANGUAGE: Self = Self(1 << 17);

    /// Both together.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether they have any in common.
    #[must_use]
    pub const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Whether it is nothing.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    /// What has to be done again for an element when these change.
    pub(crate) fn touches(self) -> Change {
        const PLACE: Axes = Axes::DENSITY
            .and(Axes::TEXT_SCALE)
            .and(Axes::DIRECTION)
            .and(Axes::LANGUAGE)
            .and(Axes::FONT);
        // Movement is read when something moves, and the rest by whoever asks.
        const NEITHER: Axes = Axes::MOTION
            .and(Axes::SYSTEM)
            .and(Axes::FORM)
            .and(Axes::SIZE);
        if self.meets(PLACE) {
            Change::ALL
        } else if self.0 & !NEITHER.0 != 0 {
            Change::PAINT
        } else {
            Change::NONE
        }
    }
}

/// Everything a part of the screen is drawn with.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// What the product chose.
    product: Preferences,
    fidelity: Option<Tier>,
    system: SystemSettings,
    right_to_left: bool,
    text_scale: Option<f64>,
    language: Option<Rc<str>>,
    /// The person's own language, which the words need not be in.
    reader: Option<Rc<str>>,
    form: Form,
    pub(crate) facts: Facts,
    /// The product's choices, with the person's on top.
    used: Preferences,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(Preferences::defaults())
    }
}

impl Theme {
    /// The product's choices.
    #[must_use]
    pub fn new(product: Preferences) -> Self {
        Self {
            used: product.clone(),
            product,
            fidelity: None,
            system: SystemSettings::default(),
            right_to_left: false,
            text_scale: None,
            language: None,
            reader: None,
            form: Form::Auto,
            facts: Facts::default(),
        }
    }

    /// What the person asked their system for. It is put on top of what the
    /// product chose, here and in every part that is themed on its own: a
    /// product can take movement away, and never give it back to somebody who
    /// asked for less.
    #[must_use]
    pub fn system(mut self, system: SystemSettings) -> Self {
        self.system = system;
        self.used = system.over(&self.product);
        self
    }

    /// The person's own language, from their system. Letters that Chinese, Japanese and
    /// Korean share are drawn by it where nothing says what the words are in. A
    /// screen reader is not told of it: an application in English is not to be
    /// read aloud in Japanese.
    #[must_use]
    pub fn reader(mut self, language: Option<impl Into<Rc<str>>>) -> Self {
        self.reader = language.map(Into::into);
        self
    }

    /// The person's own language, where their system says it.
    #[must_use]
    pub fn reader_name(&self) -> Option<&str> {
        self.reader.as_deref()
    }

    /// The language the words are in, where it is said.
    #[must_use]
    pub fn language_name(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// Whether the person reads from right to left.
    #[must_use]
    pub fn right_to_left(mut self, right_to_left: bool) -> Self {
        self.right_to_left = right_to_left;
        self
    }

    /// The language the words are in, as `"ja"` or `"zh-Hant"`. Chinese,
    /// Japanese and Korean draw the same letter differently, so without it a
    /// person may read theirs in another's shapes.
    #[must_use]
    pub fn language(mut self, language: impl Into<Rc<str>>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// The fidelity the product asks for. With none, the renderer chooses by
    /// core's rules and the device.
    #[must_use]
    pub fn fidelity(mut self, tier: Option<Tier>) -> Self {
        self.fidelity = tier;
        self
    }

    /// The form every component takes. Left to itself, each takes the one the
    /// window, the last input and the distance ask for.
    #[must_use]
    pub fn form(mut self, form: Form) -> Self {
        self.form = form;
        self
    }

    /// The form a component takes: never [`Form::Auto`].
    #[must_use]
    pub fn takes(&self) -> Form {
        self.form.with(&self.facts)
    }

    /// What is drawn with: the product's choices, with the person's on top.
    #[must_use]
    pub fn used(&self) -> &Preferences {
        &self.used
    }

    /// Which branch of core's recipes this is drawn with: the fallback that the person or
    /// the product asks for, and the fidelity. No device takes `lite` by itself yet.
    #[must_use]
    pub fn resolution(&self) -> Resolution {
        let conditions = Conditions {
            // Without the colours of the contrast theme it is less transparency.
            forced_colors: self.contrast().is_some(),
            opaque: self.product.reduced,
            reduced_transparency: self.used.reduced,
            no_backdrop: false,
        };
        let fidelity = self.fidelity.unwrap_or(Tier::Baseline);
        Resolution::for_conditions(conditions, fidelity, AtmosphereStyle::Aurora)
    }

    /// The colours of the person's contrast theme, while one is on.
    #[must_use]
    pub fn contrast(&self) -> Option<Contrast> {
        let on = self.system.forced_colours == Some(true);
        self.system.contrast.filter(|_| on)
    }

    /// How much larger the person wants text.
    #[must_use]
    pub fn text_scale(&self) -> f64 {
        self.text_scale
            .or_else(|| self.system.text_scale.filter(|s| s.is_finite() && *s > 0.0))
            .unwrap_or(1.0)
    }

    /// How a text that asks for `kind` is set here.
    #[must_use]
    pub fn style(&self, kind: Type) -> Style {
        Style::new(
            kind,
            &Setting {
                family: match self.used.font {
                    Font::Manrope => Family::Manrope,
                    Font::System => Family::System,
                },
                density: self.used.density,
                scale: self.text_scale(),
                right_to_left: self.right_to_left,
                language: self.language.as_deref().or(self.reader.as_deref()),
            },
        )
    }

    /// Whether the person reads from right to left.
    #[must_use]
    pub fn reads_right_to_left(&self) -> bool {
        self.right_to_left
    }

    /// This, with some of it changed.
    #[must_use]
    pub fn with(&self, local: &Local) -> Self {
        let mut product = self.product.clone();
        let set = |to: &mut f64, value: Option<f64>, range: Range| {
            // Not a number is not a choice.
            if let Some(value) = value.filter(|v| !v.is_nan()) {
                *to = clamp(value, range);
            }
        };
        set(
            &mut product.atmosphere,
            local.atmosphere,
            ranges::ATMOSPHERE_RANGE,
        );
        set(
            &mut product.translucency,
            local.translucency,
            ranges::TRANSLUCENCY_RANGE,
        );
        set(
            &mut product.elevation,
            local.elevation,
            ranges::ELEVATION_RANGE,
        );
        set(&mut product.radius, local.radius, ranges::RADIUS_RANGE);
        set(
            &mut product.motion_speed,
            local.motion_speed,
            ranges::MOTION_SPEED_RANGE,
        );
        if let Some(palette) = &local.palette {
            product.palette = palette.clone();
        }
        product.mode = local.mode.unwrap_or(product.mode);
        product.overlay = local.overlay.unwrap_or(product.overlay);
        product.density = local.density.unwrap_or(product.density);
        product.font = local.font.unwrap_or(product.font);
        product.reduced = local.reduced.unwrap_or(product.reduced);
        product.reduce_motion = local.reduce_motion.unwrap_or(product.reduce_motion);
        product.atmosphere_style = local.atmosphere_style.or(product.atmosphere_style);
        Self {
            used: self.system.over(&product),
            product,
            fidelity: local.fidelity.or(self.fidelity),
            form: local.form.unwrap_or(self.form),
            right_to_left: local.right_to_left.unwrap_or(self.right_to_left),
            text_scale: local.text_scale.or(self.text_scale),
            language: local.language.clone().or_else(|| self.language.clone()),
            ..self.clone()
        }
    }

    /// What is not the same in `other`.
    #[must_use]
    #[allow(clippy::float_cmp, reason = "the same choice is the same number")]
    pub fn differs(&self, other: &Self) -> Axes {
        let (a, b) = (&self.used, &other.used);
        [
            (a.palette != b.palette, Axes::PALETTE),
            (a.mode != b.mode, Axes::MODE),
            (a.overlay != b.overlay, Axes::OVERLAY),
            (
                a.atmosphere != b.atmosphere || a.atmosphere_style != b.atmosphere_style,
                Axes::ATMOSPHERE,
            ),
            (a.translucency != b.translucency, Axes::TRANSLUCENCY),
            (a.elevation != b.elevation, Axes::ELEVATION),
            (a.radius != b.radius, Axes::RADIUS),
            (a.density != b.density, Axes::DENSITY),
            (
                a.reduced != b.reduced
                    || self.resolution().fallback() != other.resolution().fallback()
                    || self.contrast() != other.contrast(),
                Axes::EFFECTS,
            ),
            (a.font != b.font, Axes::FONT),
            (
                a.reduce_motion != b.reduce_motion || a.motion_speed != b.motion_speed,
                Axes::MOTION,
            ),
            (self.fidelity != other.fidelity, Axes::FIDELITY),
            (self.text_scale() != other.text_scale(), Axes::TEXT_SCALE),
            (self.right_to_left != other.right_to_left, Axes::DIRECTION),
            (
                self.language != other.language || self.reader != other.reader,
                Axes::LANGUAGE,
            ),
            (self.system != other.system, Axes::SYSTEM),
            (self.takes() != other.takes(), Axes::FORM),
            (self.facts.size != other.facts.size, Axes::SIZE),
        ]
        .into_iter()
        .filter(|(differs, _)| *differs)
        .fold(Axes::NONE, |all, (_, axis)| all.and(axis))
    }
}

/// What a part of the screen has of its own. The rest it takes from around it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Local {
    /// The colours.
    pub palette: Option<PaletteChoice>,
    /// Light or dark.
    pub mode: Option<Mode>,
    /// What a dialog arrives over.
    pub overlay: Option<Overlay>,
    /// How strong Plastic's atmosphere is, in percent.
    pub atmosphere: Option<f64>,
    /// Which atmosphere.
    pub atmosphere_style: Option<AtmosphereStyle>,
    /// Frost's translucency, in percent.
    pub translucency: Option<f64>,
    /// How deep shadows are, in percent.
    pub elevation: Option<f64>,
    /// How round corners are, in points.
    pub radius: Option<f64>,
    /// The spacing.
    pub density: Option<Density>,
    /// Reduced effects.
    pub reduced: Option<bool>,
    /// The typeface.
    pub font: Option<Font>,
    /// Nothing moves from place to place.
    pub reduce_motion: Option<bool>,
    /// How much faster things move.
    pub motion_speed: Option<f64>,
    /// How faithfully materials are drawn.
    pub fidelity: Option<Tier>,
    /// The form components take.
    pub form: Option<Form>,
    /// The direction its words and lines take.
    pub right_to_left: Option<bool>,
    /// How much larger its text is than usual.
    pub text_scale: Option<f64>,
    /// The language the words are in.
    pub language: Option<Rc<str>>,
}

/// A theme that is being read. It remembers what was.
#[derive(Debug)]
pub struct Reading<'a> {
    theme: &'a Theme,
    read: Cell<Axes>,
}

macro_rules! reads {
    ($($(#[$doc:meta])* $name:ident, $axis:ident, $type:ty, $theme:ident => $value:expr;)*) => {
        $($(#[$doc])*
        #[must_use]
        pub fn $name(&self) -> $type {
            self.read.set(self.read.get().and(Axes::$axis));
            let $theme = self.theme;
            $value
        })*
    };
}

impl<'a> Reading<'a> {
    fn new(theme: &'a Theme) -> Self {
        Self {
            theme,
            read: Cell::new(Axes::NONE),
        }
    }

    reads! {
        /// The colours.
        palette, PALETTE, &PaletteChoice, t => &t.used.palette;
        /// Light or dark. Still `System` where the system gave no answer.
        mode, MODE, Mode, t => t.used.mode;
        /// What a dialog arrives over.
        overlay, OVERLAY, Overlay, t => t.used.overlay;
        /// How strong Plastic's atmosphere is, in percent, and which, where one
        /// was chosen.
        atmosphere, ATMOSPHERE, (f64, Option<AtmosphereStyle>), t =>
            (t.used.atmosphere, t.used.atmosphere_style);
        /// Frost's translucency, in percent.
        translucency, TRANSLUCENCY, f64, t => t.used.translucency;
        /// How deep shadows are, in percent.
        elevation, ELEVATION, f64, t => t.used.elevation;
        /// How round corners are, in points.
        radius, RADIUS, f64, t => t.used.radius;
        /// The spacing.
        density, DENSITY, Density, t => t.used.density;
        /// Whether effects are reduced.
        reduced, EFFECTS, bool, t => t.used.reduced;
        /// The typeface.
        font, FONT, Font, t => t.used.font;
        /// How much faster things move, or nothing where they do not.
        motion, MOTION, Option<f64>, t => (!t.used.reduce_motion).then_some(t.used.motion_speed);
        /// The fidelity the product asks for.
        fidelity, FIDELITY, Option<Tier>, t => t.fidelity;
        /// How much larger the person wants text.
        text_scale, TEXT_SCALE, f64, t => t.text_scale();
        /// Whether the person reads from right to left.
        right_to_left, DIRECTION, bool, t => t.right_to_left;
        /// The person's settings, for what has no axis of its own.
        system, SYSTEM, &SystemSettings, t => &t.system;
        /// The form a component takes: never [`Form::Auto`].
        form, FORM, Form, t => t.takes();
        /// How wide the window is, by core's breakpoints.
        size_class, SIZE, SizeClass, t => t.facts.size;
    }
}

// ------------------------------------------------------------------- views

/// A view with a theme of its own.
#[derive(Debug, Clone)]
pub struct Themed<V> {
    local: Local,
    view: V,
}

/// Changes some of the theme for `view` and everything in it.
pub fn themed<V>(local: Local, view: V) -> Themed<V> {
    Themed { local, view }
}

/// What [`Themed`] keeps.
#[derive(Debug)]
pub struct ThemedMemo<M> {
    scope: ScopeId,
    memo: M,
}

/// It adds no element and no step to the way: an event passes through.
impl<S: 'static, V: View<S>> View<S> for Themed<V> {
    type Memo = ThemedMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let scope = cx.add_scope(cx.theme().with(&self.local));
        let (element, memo) = cx.in_scope(scope, Axes::NONE, |cx| self.view.build(state, cx));
        (element, ThemedMemo { scope, memo })
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let changed = if cx.changed().is_none() && self.local == prev.local {
            Axes::NONE
        } else {
            let theme = cx.theme().with(&self.local);
            cx.set_scope(memo.scope, theme)
        };
        cx.in_scope(memo.scope, changed, |cx| {
            self.view
                .rebuild(&prev.view, state, &mut memo.memo, cx, element)
        })
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        self.view.teardown(&mut memo.memo, cx, element);
        cx.remove_scope(memo.scope);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        self.view.event(&mut memo.memo, path, event, state)
    }
}

/// A view that depends on the theme around it.
pub struct Reads<F>(F);

impl<F> core::fmt::Debug for Reads<F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Reads").finish_non_exhaustive()
    }
}

/// A view described from the state and the theme around it. It is described
/// again when the state is, and when something it read of the theme changes.
pub fn reads<S: 'static, V: View<S>, F: Fn(&S, &Reading<'_>) -> V + 'static>(
    describe: F,
) -> Reads<F> {
    Reads(describe)
}

/// What [`Reads`] keeps.
#[derive(Debug)]
pub struct ReadsMemo<V, M> {
    view: V,
    memo: M,
    read: Axes,
}

fn read<S, V>(
    describe: &impl Fn(&S, &Reading<'_>) -> V,
    state: &S,
    theme: &Rc<Theme>,
) -> (V, Axes) {
    let reading = Reading::new(theme);
    let view = describe(state, &reading);
    (view, reading.read.get())
}

impl<S: 'static, V: View<S>, F: Fn(&S, &Reading<'_>) -> V + 'static> View<S> for Reads<F> {
    type Memo = ReadsMemo<V, V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let (view, read) = read(&self.0, state, &cx.theme());
        let (element, memo) = view.build(state, cx);
        (element, ReadsMemo { view, memo, read })
    }

    fn rebuild(
        &self,
        _: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let ReadsMemo {
            view: prev,
            memo,
            read: was,
        } = memo;
        if !cx.described() && !was.meets(cx.changed()) {
            // It would say what it said. Something inside it may not.
            return prev.rebuild(prev, state, memo, cx, element);
        }
        let (view, now) = read(&self.0, state, &cx.theme());
        let element = cx.describing(|cx| view.rebuild(prev, state, memo, cx, element));
        (*prev, *was) = (view, now);
        element
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        memo.view.teardown(&mut memo.memo, cx, element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        memo.view.event(&mut memo.memo, path, event, state)
    }
}
