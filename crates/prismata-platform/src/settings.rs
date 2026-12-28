//! The settings the person chose on their system, and what they mean for a
//! Prismata scope (design 04 §4.1).

use prismata_core::preferences::{Mode, Preferences};

/// Light or dark, as the system shows it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// How warm the device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heat {
    /// Nothing to do.
    Normal,
    /// Work that can wait should.
    Warm,
    /// The system is slowing down.
    Hot,
    /// The system is about to stop things.
    Critical,
}

/// An sRGB colour the system gave, each part from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    /// Red.
    pub red: f64,
    /// Green.
    pub green: f64,
    /// Blue.
    pub blue: f64,
}

/// The two colours of a contrast theme that every surface and every word take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contrast {
    /// What is behind words.
    pub canvas: Accent,
    /// Words, and the edges of things.
    pub text: Accent,
}

/// Everything the person set that Prismata follows, read at one moment.
///
/// `None` means that this system has no such setting, or gave no answer. It is
/// never read as "off": a product offers its own switch there (Android has
/// nothing for reduced transparency, macOS nothing for text size).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SystemSettings {
    /// Light or dark.
    pub scheme: Option<Scheme>,
    /// The person asked for less movement.
    pub reduced_motion: Option<bool>,
    /// The person asked for less transparency.
    pub reduced_transparency: Option<bool>,
    /// The person asked for more contrast than usual.
    pub more_contrast: Option<bool>,
    /// The system replaces colours with a palette of the person's own
    /// (Windows contrast themes).
    pub forced_colours: Option<bool>,
    /// The colours of that theme, where there is one.
    pub contrast: Option<Contrast>,
    /// How much larger the person wants text; 1 is the system's usual size.
    pub text_scale: Option<f64>,
    /// A screen reader is running.
    pub screen_reader: Option<bool>,
    /// The device is saving power.
    pub power_saving: Option<bool>,
    /// How warm the device is.
    pub heat: Option<Heat>,
    /// The person's accent colour. An input that a product may opt in to; it
    /// never replaces a named palette by itself.
    pub accent: Option<Accent>,
}

impl SystemSettings {
    /// What a scope draws with: the product's preferences, and what the person
    /// asked their system for on top of them.
    ///
    /// The person can only ask for less. A product that turned motion or
    /// transparency down keeps that, whatever the system says. More contrast
    /// asks for the opaque branch, as less transparency does (export need
    /// X-13 maps it until core draws a branch of its own).
    #[must_use]
    pub fn over(&self, product: &Preferences) -> Preferences {
        let on = |setting: Option<bool>| setting == Some(true);
        let mut out = product.clone();
        if out.mode == Mode::System {
            // With no answer the choice stays open, and the resolver's own
            // rule for it applies.
            match self.scheme {
                Some(Scheme::Light) => out.mode = Mode::Light,
                Some(Scheme::Dark) => out.mode = Mode::Dark,
                None => {}
            }
        }
        out.reduce_motion |= on(self.reduced_motion);
        out.reduced |=
            on(self.reduced_transparency) || on(self.more_contrast) || on(self.forced_colours);
        out
    }

    /// Whether optional work should wait: the device is saving power, or the
    /// system is slowing down.
    #[must_use]
    pub fn spare_the_device(&self) -> bool {
        self.power_saving == Some(true) || self.heat >= Some(Heat::Hot)
    }
}

/// Where the settings come from.
pub trait Settings {
    /// Reads every setting now.
    fn read(&self) -> SystemSettings;

    /// The language that the person wants before all others, as `"ja"` or
    /// `"zh-Hant-TW"`. It is not the language that the application is in. A system
    /// begins an application anew when this changes, so there is no notice of it.
    fn language(&self) -> Option<String> {
        None
    }

    /// Calls `notice` whenever the system says that some setting may have
    /// changed, until the returned [`Notices`] is dropped. The notice carries
    /// no value: see [`Watcher`].
    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices;
}

/// Keeps a notice coming. Dropping it stops them.
#[must_use = "the notices stop when this is dropped"]
pub struct Notices(Option<Box<dyn FnOnce()>>);

impl Notices {
    /// Notices that `stop` ends.
    pub fn new(stop: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }

    /// For a system that never says when something changed.
    pub fn none() -> Self {
        Self(None)
    }
}

impl Drop for Notices {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

impl core::fmt::Debug for Notices {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("Notices").field(&self.0.is_some()).finish()
    }
}

/// Tells a real change from a notice.
///
/// Systems send a notice before the new value can be read (iOS), twice for one
/// change (iOS), or for a setting that did not change (Windows). So a watcher
/// reads everything again on any notice and compares.
#[derive(Debug, Clone, PartialEq)]
pub struct Watcher {
    last: SystemSettings,
}

impl Watcher {
    /// Starts from what is set now.
    #[must_use]
    pub fn new(settings: &dyn Settings) -> Self {
        Self {
            last: settings.read(),
        }
    }

    /// The settings as last read.
    #[must_use]
    pub fn last(&self) -> SystemSettings {
        self.last
    }

    /// Reads again. The new settings if anything changed, and nothing if the
    /// notice was for no change. Call it on a notice, and once more on the next
    /// frame, for the systems that send the notice first.
    pub fn look(&mut self, settings: &dyn Settings) -> Option<SystemSettings> {
        let now = settings.read();
        (now != self.last).then(|| {
            self.last = now;
            now
        })
    }
}
