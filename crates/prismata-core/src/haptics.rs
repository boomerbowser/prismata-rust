//! Prismata's touch feedback (`tokens/haptics.json`), through typed views:
//! each cue's own pattern, and what each system plays for it.
//!
//! Core's own pattern plays wherever strength can be set. Elsewhere the system
//! pattern core names plays, and where core names none, nothing does
//! (design 07 §3).

use alloc::vec::Vec;

use crate::generated::haptics::HAPTICS;
use crate::json::Json;
use crate::model::words;

words! {
    /// A moment that may be felt, and heard (design 07 §2).
    Cue {
        /// A control is pressed.
        Tap = "tap",
        /// The finger comes up.
        Release = "release",
        /// A choice changes.
        Select = "select",
        /// A switch or a checkbox goes on.
        ToggleOn = "toggle-on",
        /// It goes off.
        ToggleOff = "toggle-off",
        /// A value crosses a step.
        Detent = "detent",
        /// A value or a scroll reaches its end.
        Limit = "limit",
        /// A sheet, dialog, menu or drawer arrives.
        Present = "present",
        /// It leaves.
        Dismiss = "dismiss",
        /// Focus moves at room distance.
        Focus = "focus",
        /// A message or an item arrives while the person is looking.
        Arrive = "arrive",
        /// What the person started has succeeded.
        Success = "success",
        /// Something needs review.
        Attention = "attention",
        /// An action was refused.
        Danger = "danger",
        /// A dragged item is picked up.
        Lift = "lift",
        /// It is set down.
        Drop = "drop",
    }
}

words! {
    /// The three patterns a Mac's trackpad has.
    MacPattern {
        /// The plain one.
        Generic = "Generic",
        /// For lining up.
        Alignment = "Alignment",
        /// For moving between levels.
        LevelChange = "Level change",
    }
}

words! {
    /// How heavy an impact is, on iPhone and iPad.
    Weight {
        /// Soft.
        Soft = "soft",
        /// Light.
        Light = "light",
        /// Medium.
        Medium = "medium",
        /// Heavy.
        Heavy = "heavy",
        /// Rigid.
        Rigid = "rigid",
    }
}

words! {
    /// What an iPhone's notification feedback says.
    Notice {
        /// It worked.
        Success = "success",
        /// Take care.
        Warning = "warning",
        /// It did not work.
        Error = "error",
    }
}

/// A pattern of iOS's or iPadOS's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ApplePattern {
    /// An impact, at a strength from 0 to 1 where core sets one.
    Impact(Weight, Option<f64>),
    /// The selection changed.
    Selection,
    /// A notification.
    Notification(Notice),
    /// Something lined up (Pencil and trackpad).
    Alignment,
    /// A path was completed (Pencil and trackpad).
    PathCompleted,
}

/// What a system plays for a cue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plays<T> {
    /// Core's own pattern.
    Own,
    /// A pattern of the system's.
    System(T),
    /// Nothing.
    Nothing,
}

/// One event of a pattern. Times are milliseconds from the action; strength and
/// crispness go from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beat {
    /// One tap.
    Tap {
        /// When.
        at: f64,
        /// How strong.
        strength: f64,
        /// How crisp.
        crispness: f64,
    },
    /// A hum whose strength moves from one value to another.
    Hum {
        /// When it starts.
        at: f64,
        /// When it ends.
        until: f64,
        /// The strength it starts at.
        from: f64,
        /// The strength it ends at.
        to: f64,
        /// How crisp.
        crispness: f64,
    },
}

/// The shortest time between two plays of one cue, in milliseconds.
#[must_use]
pub fn repeat_gap() -> f64 {
    HAPTICS
        .get("repeatGap")
        .and_then(Json::as_f64)
        .unwrap_or(0.0)
}

fn number(v: &'static Json, key: &str) -> Option<f64> {
    v.get(key)?.as_f64()
}

fn beat(v: &'static Json) -> Option<Beat> {
    let at = number(v, "at")?;
    let strength = number(v, "i")?;
    let crispness = number(v, "s")?;
    match v.get("k")?.as_str()? {
        "t" => Some(Beat::Tap {
            at,
            strength,
            crispness,
        }),
        "c" => Some(Beat::Hum {
            at,
            until: number(v, "to")?,
            from: strength,
            to: number(v, "j")?,
            crispness,
        }),
        _ => None,
    }
}

/// `Impact, soft 60`, `Notification, warning`, `Selection changed`, and so on.
fn apple(text: &str) -> Option<ApplePattern> {
    const PERCENT: f64 = 100.0; // lint-tokens: allow(core writes the strength in percent)
    let (kind, detail) = text.split_once(", ").unwrap_or((text, ""));
    match kind {
        "Impact" => {
            let (weight, strength) = match detail.split_once(' ') {
                Some((w, s)) => (w, Some(s.parse::<f64>().ok()? / PERCENT)),
                None => (detail, None),
            };
            Some(ApplePattern::Impact(Weight::parse(weight)?, strength))
        }
        "Notification" => Some(ApplePattern::Notification(Notice::parse(detail)?)),
        "Selection changed" => Some(ApplePattern::Selection),
        "Alignment" => Some(ApplePattern::Alignment),
        "Path completed" => Some(ApplePattern::PathCompleted),
        _ => None,
    }
}

impl Cue {
    fn record(self) -> Option<&'static Json> {
        HAPTICS
            .get("cues")?
            .as_array()?
            .iter()
            .find(|c| c.get("id").and_then(Json::as_str) == Some(self.as_str()))
    }

    fn list(self, key: &str) -> &'static [Json] {
        self.record()
            .and_then(|r| r.get(key)?.as_array())
            .unwrap_or_default()
    }

    fn says(self, system: &str) -> Option<&'static str> {
        // Core writes "None" where a system plays nothing, and leaves the
        // value out where it has nothing to say.
        self.record()?
            .get(system)?
            .as_str()
            .filter(|s| *s != "None")
    }

    fn plays<T>(self, system: &str, read: impl Fn(&'static str) -> Option<T>) -> Plays<T> {
        match self.says(system) {
            None => Plays::Nothing,
            Some("*") => Plays::Own,
            Some(text) => read(text).map_or(Plays::Nothing, Plays::System),
        }
    }

    /// Whether it plays unless the person turned it off. The others play only
    /// when they are turned on.
    #[must_use]
    pub fn on_by_default(self) -> bool {
        matches!(
            self.record().and_then(|r| r.get("on")),
            Some(Json::Bool(true))
        )
    }

    /// Core's own pattern.
    #[must_use]
    pub fn pattern(self) -> Vec<Beat> {
        self.list("pattern").iter().filter_map(beat).collect()
    }

    /// What an iPhone plays.
    #[must_use]
    pub fn iphone(self) -> Plays<ApplePattern> {
        self.plays("ios", apple)
    }

    /// What an iPad plays for a Pencil or a trackpad.
    #[must_use]
    pub fn pencil(self) -> Plays<ApplePattern> {
        self.plays("pencil", apple)
    }

    /// What a Mac's trackpad plays: each pattern, and how many milliseconds
    /// after the first it comes. Empty for nothing.
    ///
    /// Core names one pattern or two and not the time between them. The second
    /// falls where core's own pattern has its strongest tap after it begins,
    /// so the hand feels the same rhythm as on a phone.
    #[must_use]
    pub fn mac(self) -> Vec<(f64, MacPattern)> {
        let mut times = Some(0.0).into_iter().chain(self.second_beat());
        self.says("mac")
            .into_iter()
            .flat_map(|text| text.split(", "))
            .filter_map(MacPattern::parse)
            .filter_map(|pattern| Some((times.next()?, pattern)))
            .collect()
    }

    /// Milliseconds from the first beat of core's pattern to the strongest tap
    /// after it, or the first of the strongest.
    fn second_beat(self) -> Option<f64> {
        let beats = self.pattern();
        let (first, rest) = beats.split_first()?;
        let start = match *first {
            Beat::Tap { at, .. } | Beat::Hum { at, .. } => at,
        };
        rest.iter()
            .filter_map(|b| match *b {
                Beat::Tap { at, strength, .. } => Some((at, strength)),
                Beat::Hum { .. } => None,
            })
            .reduce(|best, tap| if tap.1 > best.1 { tap } else { best })
            .map(|(at, _)| at - start)
    }

    /// Android's name for the haptic constant that plays where strength cannot
    /// be set.
    #[must_use]
    pub fn android_constant(self) -> Plays<&'static str> {
        self.plays("a34", Some)
    }

    /// The strength, from 0 to 1, of the one tick that plays in place of the
    /// waveform where Android's motor has a tick of its own.
    #[must_use]
    pub fn tick(self) -> Option<f64> {
        const PERCENT: f64 = 100.0; // lint-tokens: allow(core writes the strength in percent)
        let strength = self.says("a30")?.strip_prefix("TICK ")?;
        Some(strength.parse::<f64>().ok()? / PERCENT)
    }

    /// The waveform for Android's motor: pairs of milliseconds and a strength
    /// from 0 to 255.
    #[must_use]
    pub fn waveform(self) -> Vec<(f64, f64)> {
        self.list("wave")
            .iter()
            .filter_map(|step| match step.as_array()? {
                [time, strength] => Some((time.as_f64()?, strength.as_f64()?)),
                _ => None,
            })
            .collect()
    }

    /// Windows' name for the waveform it plays.
    #[must_use]
    pub fn windows(self) -> Plays<&'static str> {
        self.plays("win", Some)
    }
}
