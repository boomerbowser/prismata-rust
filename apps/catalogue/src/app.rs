//! The catalogue's state and its view.

use prismata_core::fidelity::Tier;
use prismata_core::generated::flat::PALETTES;
use prismata_core::generated::tokens::semantic::range as ranges;
use prismata_core::preferences::{
    AtmosphereStyle, Density, Font, Mode, Overlay, PaletteChoice, Preferences,
};
use prismata_core::types::Range;
use prismata_shell::{App, Error, Window};
use prismata_ui::act::on_press;
use prismata_ui::basic::{column, row, text};
use prismata_ui::field::field;
use prismata_ui::scroll::scroll;
use prismata_ui::theme::{reads, themed};
use prismata_ui::{AnyView, Form, Is, Local, Reading, Space, Step, Takes, View, says};

use crate::entries::{Entry, entries, search};

const TITLE: &str = "Prismata catalogue";

#[cfg(target_os = "macos")]
const SYSTEM: &str = "macos";
#[cfg(target_os = "windows")]
const SYSTEM: &str = "windows";
#[cfg(target_os = "linux")]
const SYSTEM: &str = "linux";
#[cfg(target_os = "ios")]
const SYSTEM: &str = "ios";
#[cfg(target_os = "tvos")]
const SYSTEM: &str = "tv";
#[cfg(target_os = "android")]
const SYSTEM: &str = "android";
#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    target_os = "linux",
    target_os = "ios",
    target_os = "tvos",
    target_os = "android"
)))]
const SYSTEM: &str = "unknown";

/// A preview of the text sizes: usual, larger and the largest the system
/// interface uses.
const TEXT_SIZES: [f64; 3] = [1.0, 1.5, 2.0];

/// The catalogue application's state: core's entries, what was searched and
/// chosen, and the theme axes being previewed.
#[derive(Debug)]
pub struct Catalogue {
    entries: Vec<Entry>,
    query: String,
    matches: Vec<usize>,
    chosen: Option<usize>,
    local: Local,
}

impl Catalogue {
    /// The catalogue, with no search, its first entry chosen and core's defaults.
    #[must_use]
    pub fn new() -> Self {
        let mut catalogue = Self {
            entries: entries(),
            query: String::new(),
            matches: Vec::new(),
            chosen: Some(0),
            local: default_local(),
        };
        catalogue.refresh();
        catalogue
    }

    fn refresh(&mut self) {
        self.matches = search(&self.entries, &self.query);
        if self.chosen.is_some_and(|at| !self.matches.contains(&at)) {
            self.chosen = self.matches.first().copied();
        }
    }

    fn set_query(&mut self, words: &str) {
        words.clone_into(&mut self.query);
        self.refresh();
    }

    fn choose(&mut self, at: usize) {
        if at < self.entries.len() {
            self.chosen = Some(at);
        }
    }

    fn next_palette(&mut self) {
        let current = match self.local.palette.as_ref() {
            Some(PaletteChoice::Named(name)) => name.as_str(),
            _ => PALETTES.first().map_or("", |palette| palette.key),
        };
        let at = PALETTES
            .iter()
            .position(|palette| palette.key == current)
            .map_or(0, |at| next_index(PALETTES.len(), Some(at)));
        if let Some(palette) = PALETTES.get(at) {
            self.local.palette = Some(PaletteChoice::Named(palette.key.to_owned()));
        }
    }

    fn next_mode(&mut self) {
        let current = self.local.mode.unwrap_or(Preferences::defaults().mode);
        self.local.mode = Some(next_in(&[Mode::Light, Mode::Dark, Mode::System], current));
    }

    fn next_overlay(&mut self) {
        let current = self
            .local
            .overlay
            .unwrap_or(Preferences::defaults().overlay);
        self.local.overlay = Some(next_in(&Overlay::ALL, current));
    }

    fn next_density(&mut self) {
        let current = self
            .local
            .density
            .unwrap_or(Preferences::defaults().density);
        self.local.density = Some(next_in(&[Density::Comfortable, Density::Compact], current));
    }

    fn next_font(&mut self) {
        let current = self.local.font.unwrap_or(Preferences::defaults().font);
        self.local.font = Some(next_in(&[Font::Manrope, Font::System], current));
    }

    fn next_atmosphere(&mut self) {
        let current = self
            .local
            .atmosphere
            .unwrap_or(Preferences::defaults().atmosphere);
        self.local.atmosphere = Some(next_number(steps(ranges::ATMOSPHERE_RANGE), current));
    }

    fn next_atmosphere_style(&mut self) {
        let list = [
            None,
            Some(AtmosphereStyle::Aurora),
            Some(AtmosphereStyle::Horizon),
            Some(AtmosphereStyle::Spotlight),
            Some(AtmosphereStyle::Mesh),
            Some(AtmosphereStyle::Still),
        ];
        self.local.atmosphere_style = next_in(&list, self.local.atmosphere_style);
    }

    fn next_translucency(&mut self) {
        let current = self
            .local
            .translucency
            .unwrap_or(Preferences::defaults().translucency);
        self.local.translucency = Some(next_number(steps(ranges::TRANSLUCENCY_RANGE), current));
    }

    fn next_elevation(&mut self) {
        let current = self
            .local
            .elevation
            .unwrap_or(Preferences::defaults().elevation);
        self.local.elevation = Some(next_number(steps(ranges::ELEVATION_RANGE), current));
    }

    fn next_radius(&mut self) {
        let current = self.local.radius.unwrap_or(Preferences::defaults().radius);
        self.local.radius = Some(next_number(steps(ranges::RADIUS_RANGE), current));
    }

    fn next_effects(&mut self) {
        let on = self
            .local
            .reduced
            .unwrap_or(Preferences::defaults().reduced);
        self.local.reduced = Some(!on);
    }

    fn next_reduce_motion(&mut self) {
        let on = self
            .local
            .reduce_motion
            .unwrap_or(Preferences::defaults().reduce_motion);
        self.local.reduce_motion = Some(!on);
    }

    fn next_motion_speed(&mut self) {
        let current = self
            .local
            .motion_speed
            .unwrap_or(Preferences::defaults().motion_speed);
        let list = [
            ranges::MOTION_SPEED_RANGE.min,
            Preferences::defaults().motion_speed,
            ranges::MOTION_SPEED_RANGE.max,
        ];
        self.local.motion_speed = Some(next_number(list, current));
    }

    fn next_fidelity(&mut self) {
        let list = [
            None,
            Some(Tier::Baseline),
            Some(Tier::Lite),
            Some(Tier::Full),
        ];
        self.local.fidelity = next_in(&list, self.local.fidelity);
    }

    fn next_form(&mut self) {
        let current = self.local.form.unwrap_or(Form::Auto);
        let list = [Form::Auto, Form::Compact, Form::Regular, Form::Room];
        self.local.form = Some(next_in(&list, current));
    }

    fn next_direction(&mut self) {
        let on = self.local.right_to_left.unwrap_or(false);
        self.local.right_to_left = Some(!on);
    }

    fn next_text_size(&mut self) {
        let current = self
            .local
            .text_scale
            .unwrap_or_else(|| TEXT_SIZES.first().copied().unwrap_or(1.0));
        self.local.text_scale = Some(next_number(TEXT_SIZES, current));
    }

    fn reset(&mut self) {
        self.local = default_local();
    }
}

impl Default for Catalogue {
    fn default() -> Self {
        Self::new()
    }
}

fn default_local() -> Local {
    let defaults = Preferences::defaults();
    Local {
        palette: Some(defaults.palette),
        mode: Some(defaults.mode),
        overlay: Some(defaults.overlay),
        atmosphere: Some(defaults.atmosphere),
        atmosphere_style: defaults.atmosphere_style,
        translucency: Some(defaults.translucency),
        elevation: Some(defaults.elevation),
        radius: Some(defaults.radius),
        density: Some(defaults.density),
        reduced: Some(defaults.reduced),
        font: Some(defaults.font),
        reduce_motion: Some(defaults.reduce_motion),
        motion_speed: Some(defaults.motion_speed),
        fidelity: None,
        form: Some(Form::Auto),
        right_to_left: Some(false),
        text_scale: Some(1.0),
        language: None,
    }
}

fn next_index(len: usize, current: Option<usize>) -> usize {
    current
        .and_then(|at| at.checked_add(1))
        .filter(|at| *at < len)
        .unwrap_or(0)
}

fn next_in<T: Copy + PartialEq>(list: &[T], current: T) -> T {
    let at = list
        .iter()
        .position(|value| *value == current)
        .map_or(0, |at| next_index(list.len(), Some(at)));
    list.get(at).copied().unwrap_or(current)
}

fn next_number(list: [f64; 3], current: f64) -> f64 {
    let at = list
        .iter()
        .position(|value| (*value - current).abs() <= f64::EPSILON)
        .map_or(0, |at| next_index(list.len(), Some(at)));
    list.get(at).copied().unwrap_or(current)
}

fn steps(range: Range) -> [f64; 3] {
    let mid = range.min + (range.max - range.min) * 0.5;
    [range.min, mid, range.max]
}

fn palette_name(choice: &PaletteChoice) -> String {
    match choice {
        PaletteChoice::Named(name) => name.clone(),
        PaletteChoice::Entry(_) => "generated".to_owned(),
    }
}

fn form_name(form: Form) -> &'static str {
    match form {
        Form::Auto => "auto",
        Form::Compact => "compact",
        Form::Regular => "regular",
        Form::Room => "room",
    }
}

fn control(label: String, action: fn(&mut Catalogue)) -> AnyView<Catalogue> {
    on_press(text(label).step(Step::Label), action).any()
}

fn controls(state: &Catalogue) -> AnyView<Catalogue> {
    let defaults = Preferences::defaults();
    let palette = palette_name(state.local.palette.as_ref().unwrap_or(&defaults.palette));
    let mode = state.local.mode.unwrap_or(defaults.mode).as_str();
    let overlay = state.local.overlay.unwrap_or(defaults.overlay).as_str();
    let density = state.local.density.unwrap_or(defaults.density).as_str();
    let font = state.local.font.unwrap_or(defaults.font).as_str();
    let atmosphere = state.local.atmosphere.unwrap_or(defaults.atmosphere);
    let style = state
        .local
        .atmosphere_style
        .map_or("default", AtmosphereStyle::as_str);
    let translucency = state.local.translucency.unwrap_or(defaults.translucency);
    let elevation = state.local.elevation.unwrap_or(defaults.elevation);
    let radius = state.local.radius.unwrap_or(defaults.radius);
    let reduced = state.local.reduced.unwrap_or(defaults.reduced);
    let reduce_motion = state.local.reduce_motion.unwrap_or(defaults.reduce_motion);
    let speed = state.local.motion_speed.unwrap_or(defaults.motion_speed);
    let fidelity = state.local.fidelity.map_or("auto", Tier::name);
    let form = form_name(state.local.form.unwrap_or(Form::Auto));
    let direction = if state.local.right_to_left.unwrap_or(false) {
        "rtl"
    } else {
        "ltr"
    };
    let scale = state
        .local
        .text_scale
        .unwrap_or_else(|| TEXT_SIZES.first().copied().unwrap_or(1.0));
    let items = vec![
        control(format!("Palette: {palette}"), Catalogue::next_palette),
        control(format!("Mode: {mode}"), Catalogue::next_mode),
        control(format!("Overlay: {overlay}"), Catalogue::next_overlay),
        control(format!("Density: {density}"), Catalogue::next_density),
        control(format!("Font: {font}"), Catalogue::next_font),
        control(
            format!("Atmosphere: {atmosphere:.0}"),
            Catalogue::next_atmosphere,
        ),
        control(
            format!("Atmosphere style: {style}"),
            Catalogue::next_atmosphere_style,
        ),
        control(
            format!("Translucency: {translucency:.0}"),
            Catalogue::next_translucency,
        ),
        control(
            format!("Elevation: {elevation:.0}"),
            Catalogue::next_elevation,
        ),
        control(format!("Radius: {radius:.0}"), Catalogue::next_radius),
        control(
            format!("Effects: {}", if reduced { "reduced" } else { "full" }),
            Catalogue::next_effects,
        ),
        control(
            format!(
                "Reduce motion: {}",
                if reduce_motion { "on" } else { "off" }
            ),
            Catalogue::next_reduce_motion,
        ),
        control(
            format!("Motion speed: {speed:.2}"),
            Catalogue::next_motion_speed,
        ),
        control(format!("Fidelity: {fidelity}"), Catalogue::next_fidelity),
        control(format!("Form: {form}"), Catalogue::next_form),
        control(format!("Direction: {direction}"), Catalogue::next_direction),
        control(format!("Text size: {scale:.2}"), Catalogue::next_text_size),
        control("Reset theme".to_owned(), Catalogue::reset),
    ];
    row(items).gap(Space::Sm).wrap().any()
}

fn applied(theme: &Reading<'_>) -> AnyView<Catalogue> {
    let motion = theme
        .motion()
        .map_or_else(|| "reduced".to_owned(), |speed| format!("{speed:.2}"));
    let fidelity = theme
        .fidelity()
        .map_or("auto".to_owned(), |tier| tier.name().to_owned());
    let direction = if theme.right_to_left() { "rtl" } else { "ltr" };
    let (atmosphere, style) = theme.atmosphere();
    let lines = vec![
        text("Applied theme").step(Step::Heading).any(),
        text(format!(
            "System: {SYSTEM} · Mode: {} · Effects reduced: {}",
            theme.mode().as_str(),
            theme.reduced()
        ))
        .any(),
        text(format!(
            "Palette: {} · Density: {} · Font: {}",
            palette_name(theme.palette()),
            theme.density().as_str(),
            theme.font().as_str()
        ))
        .any(),
        text(format!(
            "Fidelity requested: {fidelity} · Form: {} · Text size: {:.2}",
            form_name(theme.form()),
            theme.text_scale()
        ))
        .any(),
        text(format!(
            "Direction: {direction} · Motion speed: {motion} · Overlay: {}",
            theme.overlay().as_str()
        ))
        .any(),
        text(format!(
            "Atmosphere: {atmosphere:.0} {} · Translucency: {:.0} · Elevation: {:.0} · Radius: {:.0}",
            style.map_or("default", AtmosphereStyle::as_str),
            theme.translucency(),
            theme.elevation(),
            theme.radius()
        ))
        .any(),
    ];
    column(lines).gap(Space::Xs).any()
}

fn detail(state: &Catalogue) -> AnyView<Catalogue> {
    let Some(entry) = state.chosen.and_then(|at| state.entries.get(at)) else {
        return text("Choose an entry from the list.").any();
    };
    let availability = entry
        .availability
        .iter()
        .map(|(system, value)| format!("{system}: {value}"))
        .collect::<Vec<_>>()
        .join(", ");
    let lines = vec![
        text(entry.name).step(Step::Heading).any(),
        text(format!(
            "{} · {} · {}",
            entry.id, entry.category, entry.role
        ))
        .any(),
        text(format!("States: {}", entry.states.join(", "))).any(),
        text(format!("Motion: {}", entry.motion.join(", "))).any(),
        text(format!("Parts: {}", entry.parts.join(", "))).any(),
        text(format!("Availability: {availability}")).any(),
        text("No specimen screen is built for this entry yet.").any(),
    ];
    column(lines).gap(Space::Xs).any()
}

fn page(state: &Catalogue) -> AnyView<Catalogue> {
    let search_field = says(
        field(&state.query, |state: &mut Catalogue, words| {
            state.set_query(words);
        }),
        Is::Field(Takes::Search),
    )
    .named("Search entries")
    .any();
    let results: Vec<AnyView<Catalogue>> = state
        .matches
        .iter()
        .filter_map(|at| {
            let entry = state.entries.get(*at)?;
            let at = *at;
            Some(
                on_press(
                    text(format!("{} ({})", entry.name, entry.id)),
                    move |state: &mut Catalogue| state.choose(at),
                )
                .any(),
            )
        })
        .collect();
    let applied_view = reads(|_: &Catalogue, theme: &Reading<'_>| applied(theme)).any();
    let lines = vec![
        text(TITLE).step(Step::Title).any(),
        search_field,
        controls(state),
        applied_view,
        detail(state),
        text(format!("Entries: {}", state.matches.len()))
            .step(Step::Heading)
            .any(),
        column(results).gap(Space::Xs).any(),
    ];
    column(lines)
        .gap(Space::Md)
        .padding(Space::Lg, Space::Lg)
        .any()
}

/// The catalogue's screen, with the previewed theme on all of it.
#[must_use]
pub fn view(state: &mut Catalogue) -> AnyView<Catalogue> {
    themed(state.local.clone(), scroll(page(state))).any()
}

/// Runs the catalogue application.
///
/// # Errors
///
/// [`Error`] where the system gave no event loop or no window.
pub fn begin() -> Result<(), Error> {
    App::new()?
        .window(Window::new(TITLE, |_| Catalogue::new(), view))
        .run()
}

#[cfg(test)]
#[allow(clippy::panic, reason = "tests fail loudly")]
mod tests {
    use super::*;
    use prismata_ui::{Axes, Theme};

    type Control = (Axes, fn(&mut Catalogue));

    #[test]
    fn every_control_changes_its_own_axis_and_nothing_else() {
        let controls: [Control; 17] = [
            (Axes::PALETTE, Catalogue::next_palette),
            (Axes::MODE, Catalogue::next_mode),
            (Axes::OVERLAY, Catalogue::next_overlay),
            (Axes::DENSITY, Catalogue::next_density),
            (Axes::FONT, Catalogue::next_font),
            (Axes::ATMOSPHERE, Catalogue::next_atmosphere),
            (Axes::ATMOSPHERE, Catalogue::next_atmosphere_style),
            (Axes::TRANSLUCENCY, Catalogue::next_translucency),
            (Axes::ELEVATION, Catalogue::next_elevation),
            (Axes::RADIUS, Catalogue::next_radius),
            (Axes::EFFECTS, Catalogue::next_effects),
            (Axes::MOTION, Catalogue::next_reduce_motion),
            (Axes::MOTION, Catalogue::next_motion_speed),
            (Axes::FIDELITY, Catalogue::next_fidelity),
            (Axes::FORM, Catalogue::next_form),
            (Axes::DIRECTION, Catalogue::next_direction),
            (Axes::TEXT_SCALE, Catalogue::next_text_size),
        ];
        for (axis, action) in controls {
            let mut state = Catalogue::new();
            let base = Theme::default().with(&state.local);
            let mut hit = false;
            for _ in 0..4 {
                action(&mut state);
                let now = Theme::default().with(&state.local);
                let differs = base.differs(&now);
                if differs.meets(axis) {
                    hit = true;
                } else if !differs.is_none() {
                    panic!("{axis:?} also changed {differs:?}");
                }
            }
            assert!(hit, "{axis:?} never changed");
        }
    }
}
