//! The services a component asks the system for (design 04 §4.4 and §4.5).

use std::path::PathBuf;

use crate::capabilities::Capabilities;
use crate::settings::Settings;

/// Why a service did not do what was asked.
///
/// A kind, never the system's own sentence: that comes in the application's
/// language and wording, and a component says it in Prismata's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// This system has no such service.
    Unsupported,
    /// The person closed the panel, or went back.
    Cancelled,
    /// The person, or the owner of the device, said no.
    Denied,
    /// The application did not declare what this needs (a permission, a usage
    /// sentence, a query).
    Undeclared,
    /// Nothing is set up to answer: no face enrolled, no printer, no
    /// application that takes this.
    NothingSetUp,
    /// The system failed, and asking again may work.
    Failed,
}

impl core::fmt::Display for Refusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "this system has no such service",
            Self::Cancelled => "the person closed it",
            Self::Denied => "permission was refused",
            Self::Undeclared => "the application has not declared what this needs",
            Self::NothingSetUp => "nothing is set up to answer",
            Self::Failed => "the system failed",
        })
    }
}

impl core::error::Error for Refusal {}

/// Something to share or print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Words.
    Text(String),
    /// An address.
    Link(String),
    /// A file.
    File(PathBuf),
}

/// A panel the system draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    /// Choose files to open.
    OpenFile {
        /// Media types, such as `image/png`. Empty means any file.
        kinds: Vec<String>,
        /// More than one may be chosen.
        many: bool,
    },
    /// Choose where to save.
    SaveFile {
        /// The name offered.
        name: String,
    },
    /// Choose a folder.
    ChooseFolder,
    /// Choose photos or video.
    ChoosePhotos {
        /// The most that may be chosen, or no limit.
        most: Option<u32>,
    },
    /// Hand something to another application or person.
    Share {
        /// What to hand over.
        items: Vec<Item>,
    },
    /// Print.
    Print {
        /// What to print.
        item: Item,
    },
    /// Ask for leave to notify.
    LeaveToNotify,
    /// Confirm that the person is who they say.
    ConfirmPerson {
        /// Why, in the application's words; the system shows it.
        reason: String,
    },
}

/// What a panel came back with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Files or folders the person chose.
    Files(Vec<PathBuf>),
    /// It was done: shared, printed, allowed or confirmed.
    Done,
}

/// Told once, when a panel closes or could not open.
pub type Answer = Box<dyn FnOnce(Result<Outcome, Refusal>)>;

/// Touch feedback (design 07 §3).
pub trait Haptics {
    /// Plays core's cue of this name (`haptics.json`), if the person's own
    /// setting allows it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unsupported`] where the device has none, or core has no
    /// answer for this cue here. Nothing is wrong then, and nothing is said.
    fn play(&self, cue: &str) -> Result<(), Refusal>;
}

/// One operating system's services. Asked on the thread that owns its windows.
pub trait Platform {
    /// What it has.
    fn capabilities(&self) -> Capabilities;

    /// What the person set.
    fn settings(&self) -> &dyn Settings;

    /// Touch feedback.
    fn haptics(&self) -> &dyn Haptics;

    /// Opens a panel. `answer` is called once, now or later.
    ///
    /// The panel is tried and never asked about first: Android says "nobody"
    /// for a picker that is there until the application declares the question.
    /// One may take ten seconds to appear, so what opened it shows that it is
    /// working until the answer comes.
    fn open(&self, panel: Panel, answer: Answer);
}
