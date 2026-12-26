//! The services a component asks the system for (design 04 §4.4 and §4.5).

use std::cell::Cell;
use std::fs::File;
use std::io;
use std::time::{Duration, Instant};

use prismata_core::haptics::{Cue, repeat_gap};

use crate::capabilities::Capabilities;
use crate::document::{self, Access, Document};
use crate::menus::SystemMenus;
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
    File(Document),
}

/// A rectangle in the window, in points from its top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
    /// How wide.
    pub width: f64,
    /// How tall.
    pub height: f64,
}

/// A panel the system draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Panel {
    /// Choose files to open.
    OpenFile {
        /// Media types, such as `image/png`, or `image/*` for every image.
        /// Empty means any file.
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
        /// What was pressed. A Mac and an iPad open the panel beside it, or
        /// in the middle where this is empty.
        from: Option<Place>,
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
    Files(Vec<Document>),
    /// It was done: shared, printed, allowed or confirmed.
    Done,
}

/// Told once, when a panel closes or could not open.
pub type Answer = Box<dyn FnOnce(Result<Outcome, Refusal>)>;

/// Touch feedback (design 07 §3).
pub trait Haptics {
    /// Plays a cue as core says this system plays it, if the person's own
    /// setting allows it. The same cue again within core's smallest gap is
    /// not played, and that is no refusal.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unsupported`] where the device has none, or core has no
    /// answer for this cue here. Nothing is wrong then, and nothing is said.
    fn play(&self, cue: Cue) -> Result<(), Refusal>;
}

/// Keeps one cue from playing again before core's smallest gap has passed.
/// Every backend has one.
#[derive(Debug, Default)]
pub struct Spacing {
    last: Cell<Option<(Cue, Instant)>>,
}

impl Spacing {
    /// Whether `cue` may play at `now`; if it may, it counts as played.
    pub fn allows(&self, cue: Cue, now: Instant) -> bool {
        let gap = Duration::from_millis(1).mul_f64(repeat_gap());
        let soon = self
            .last
            .get()
            .is_some_and(|(last, at)| last == cue && now.saturating_duration_since(at) < gap);
        if !soon {
            self.last.set(Some((cue, now)));
        }
        !soon
    }
}

/// One operating system's services. Asked on the thread that owns its windows.
pub trait Platform {
    /// What it has.
    fn capabilities(&self) -> Capabilities;

    /// What the person set.
    fn settings(&self) -> &dyn Settings;

    /// Touch feedback.
    fn haptics(&self) -> &dyn Haptics;

    /// The menu bar outside the application's windows.
    fn menus(&self) -> &dyn SystemMenus;

    /// Opens a panel. `answer` is called once, now or later.
    ///
    /// The panel is tried and never asked about first: Android says "nobody"
    /// for a picker that is there until the application declares the question.
    /// One may take ten seconds to appear, so what opened it shows that it is
    /// working until the answer comes.
    fn open(&self, panel: Panel, answer: Answer);

    /// Opens a file the person chose. One that was saved is empty until it is
    /// written to.
    ///
    /// # Errors
    ///
    /// The system's own. A document can go, or its owner take it back.
    fn open_file(&self, file: &Document, access: Access) -> io::Result<File> {
        document::open_file(file, access)
    }

    /// What is in a folder the person chose, in the order of its names.
    ///
    /// # Errors
    ///
    /// The system's own, and where it is not a folder.
    fn list(&self, folder: &Document) -> io::Result<Vec<Document>> {
        document::list(folder)
    }
}
