//! The typefaces, and which letters each one draws.

use skrifa::instance::Size;
use skrifa::raw::types::F2Dot14;
use skrifa::{FontRef, MetadataProvider};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::{FontContext, FontData, FontFamilyName, GenericFamily, LayoutContext};
use prismata_core::generated::flat::typography::FAMILY;

use crate::block::{Capital, Shaped};
use crate::style::{Family, Style};

/// Manrope as core publishes it: one file with every weight from 200 to 800.
static MANROPE: &[u8] = prismata_core::assets::MANROPE_TTF;

/// How many texts are kept shaped, and how many bytes of them, before those
/// that were not asked for since the last time are let go.
const KEPT: usize = 2048;
const KEPT_BYTES: usize = 256 * 1024;

/// A typeface at one place on each of its own scales, numbered in the order
/// they were first needed. The scene's `FontId` holds the same number.
///
/// The file is not enough. Manrope is one file whose own default is its
/// lightest weight, so whoever draws it by the file draws everything thin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FaceId(pub u32);

/// What a renderer needs to draw a [`FaceId`].
#[derive(Debug, Clone)]
pub struct Face {
    data: FontData,
    coords: Arc<[i16]>,
}

// Drawing is on a thread of its own (design 01 §8).
const _: fn() = || {
    fn send_and_sync<T: Send + Sync>() {}
    send_and_sync::<Face>();
    send_and_sync::<crate::block::Run>();
};

impl Face {
    /// The font file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.data.data.data()
    }
    /// Which font of the file, where it holds several.
    #[must_use]
    pub fn index(&self) -> u32 {
        self.data.index
    }
    /// Where it stands on each of the font's own scales, such as its weight:
    /// normalised, in 16384ths (`F2Dot14`), in the font's order.
    #[must_use]
    pub fn coords(&self) -> &[i16] {
        &self.coords
    }
    /// The file and its number, in the form Vello and Parley share it.
    #[must_use]
    pub fn data(&self) -> &FontData {
        &self.data
    }
    /// Its letters are pictures, or some are, as those of an emoji font can be.
    #[must_use]
    pub fn has_pictures(&self) -> bool {
        FontRef::from_index(self.bytes(), self.index())
            .is_ok_and(|font| !font.bitmap_strikes().is_empty())
    }
    /// How far a letter of it reaches from where it stands, in pixels at this size: to
    /// the left, up, to the right and down. No letter of the font reaches further, and
    /// most reach less.
    #[must_use]
    pub fn reach(&self, size: f32) -> [f32; 4] {
        let coords: Vec<_> = self.coords.iter().map(|c| F2Dot14::from_bits(*c)).collect();
        let all = FontRef::from_index(self.bytes(), self.index())
            .ok()
            .and_then(|font| font.metrics(Size::new(size), coords.as_slice()).bounds);
        all.map_or([size; 4], |all| {
            [-all.x_min, all.y_max, all.x_max, -all.y_min].map(|side| side.max(0.0))
        })
    }
}

/// A font file and where on its scales it stands.
type Instance = (u64, u32, Arc<[i16]>);

#[derive(Default)]
pub(crate) struct Faces {
    all: Vec<Face>,
    ids: HashMap<Instance, FaceId>,
}

impl Faces {
    pub(crate) fn id(&mut self, data: &FontData, coords: Arc<[i16]>) -> FaceId {
        let key = (data.data.id(), data.index, Arc::clone(&coords));
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let id = FaceId(u32::try_from(self.all.len()).unwrap_or(u32::MAX));
        self.all.push(Face {
            data: data.clone(),
            coords,
        });
        self.ids.insert(key, id);
        id
    }
}

/// Texts already shaped: those asked for lately, and those asked for before.
#[derive(Default)]
struct Kept {
    now: HashMap<Key, Rc<Shaped>>,
    before: HashMap<Key, Rc<Shaped>>,
    /// How many bytes of words are in `now`.
    bytes: usize,
}

/// Everything that decides how words are shaped.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    words: Box<str>,
    style: Cast,
}

/// A [`Style`] without what only decides where lines break.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Cast {
    kind: crate::style::Type,
    family: Family,
    numbers: [u64; 2],
    right_to_left: bool,
    language: Option<String>,
}

pub(crate) struct Inner {
    pub(crate) fonts: FontContext,
    pub(crate) layouts: LayoutContext<()>,
    pub(crate) faces: Faces,
    /// Families asked before the system's, in order.
    added: Vec<String>,
    has_system: bool,
    /// The system's fonts, which another thread reads. None once they are here.
    waits: Option<Receiver<Collection>>,
    /// The files that are not the system's, Manrope the first.
    files: Vec<Blob<u8>>,
    kept: Kept,
    pub(crate) capitals: HashMap<Cast, Capital>,
}

/// The typefaces of an application, and the texts set with them.
pub struct Fonts {
    pub(crate) inner: RefCell<Inner>,
}

impl core::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Fonts").finish_non_exhaustive()
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    /// Manrope and the system's fonts.
    ///
    /// Manrope is there at once. The system's are read beside it, on another
    /// thread, because that takes longer than a frame does. Only a text that has a
    /// letter Manrope lacks waits for them, and so nobody sees an empty box.
    #[must_use]
    pub fn new() -> Self {
        Self::beside(|| {
            Collection::new(CollectionOptions {
                shared: false,
                system_fonts: true,
            })
        })
    }

    fn beside(read: impl FnOnce() -> Collection + Send + 'static) -> Self {
        let this = Self::bundled();
        let (gives, waits) = channel();
        let reads = std::thread::Builder::new().name("prismata-fonts".to_owned());
        let begun = reads.spawn(move || {
            // Nobody waits for them any more where the application is over.
            let _ = gives.send(read());
        });
        let mut inner = this.inner.borrow_mut();
        if begun.is_ok() {
            inner.waits = Some(waits);
        } else {
            // There is no thread to be had, and so they are read here.
            inner.fonts.collection.load_system_fonts();
            inner.has_system = true;
        }
        drop(inner);
        this
    }

    /// Manrope alone. Every machine sets text alike with it, so a test that
    /// compares where letters go uses this. A letter Manrope lacks is an empty
    /// box, unless [`add`](Self::add) brings a font that has it.
    #[must_use]
    pub fn bundled() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let manrope: Blob<u8> = Blob::new(Arc::new(MANROPE));
        register_manrope(&mut collection, manrope.clone());
        Self {
            inner: RefCell::new(Inner {
                fonts: FontContext {
                    collection,
                    source_cache: SourceCache::default(),
                },
                layouts: LayoutContext::new(),
                faces: Faces::default(),
                added: Vec::new(),
                has_system: false,
                waits: None,
                files: vec![manrope],
                kept: Kept::default(),
                capitals: HashMap::new(),
            }),
        }
    }

    /// Adds a font of the application's own, for letters that Manrope lacks.
    /// It is asked before the system's. Gives the families it holds, which are
    /// none when it is not a font.
    pub fn add(&self, file: Vec<u8>) -> Vec<String> {
        let mut inner = self.inner.borrow_mut();
        let file: Blob<u8> = Blob::new(Arc::new(file));
        inner.files.push(file.clone());
        let found = inner.fonts.collection.register_fonts(file, None);
        let names: Vec<String> = found
            .iter()
            .filter_map(|(id, _)| {
                let name = inner.fonts.collection.family_name(*id)?;
                Some(name.to_owned())
            })
            .collect();
        for name in &names {
            if !inner.added.contains(name) {
                inner.added.push(name.clone());
            }
        }
        // What was shaped without it may look different with it.
        inner.kept = Kept::default();
        inner.capitals.clear();
        names
    }

    /// What draws a face, or nothing if these fonts never gave out that number.
    #[must_use]
    pub fn face(&self, id: FaceId) -> Option<Face> {
        let at = usize::try_from(id.0).ok()?;
        self.inner.borrow().faces.all.get(at).cloned()
    }

    /// `words`, shaped in `style`, now or before.
    pub(crate) fn shaped(&self, words: &str, style: &Style) -> Rc<Shaped> {
        let key = Key {
            words: words.into(),
            style: style.cast(),
        };
        let inner = &mut *self.inner.borrow_mut();
        if let Some(shaped) = inner.kept.now.get(&key) {
            return Rc::clone(shaped);
        }
        let shaped = match inner.kept.before.remove(&key) {
            Some(shaped) => shaped,
            None => Rc::new(inner.shape(words, style)),
        };
        if inner.kept.now.len() >= KEPT || inner.kept.bytes >= KEPT_BYTES {
            inner.kept.before = std::mem::take(&mut inner.kept.now);
            inner.kept.bytes = 0;
        }
        inner.kept.bytes = inner.kept.bytes.saturating_add(words.len());
        inner.kept.now.insert(key, Rc::clone(&shaped));
        shaped
    }
}

/// The file calls its default instance `Manrope ExtraLight`.
fn register_manrope(to: &mut Collection, file: Blob<u8>) {
    to.register_fonts(
        file,
        Some(FontInfoOverride {
            family_name: Some(FAMILY),
            ..FontInfoOverride::default()
        }),
    );
}

impl Inner {
    /// Whether the system's fonts are still being read.
    pub(crate) fn waits(&self) -> bool {
        self.waits.is_some()
    }

    /// Has the system's fonts from now on, if they are read, and otherwise waits
    /// for them where the text `needs` them. What was shaped without them had every
    /// letter, and stays as it is.
    pub(crate) fn arrive(&mut self, needs: bool) {
        let Some(waits) = &self.waits else { return };
        let read = if needs {
            waits.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            waits.try_recv()
        };
        match read {
            Ok(mut collection) => {
                // The same files, so that a face keeps its number.
                for (at, file) in self.files.iter().enumerate() {
                    if at == 0 {
                        register_manrope(&mut collection, file.clone());
                    } else {
                        collection.register_fonts(file.clone(), None);
                    }
                }
                self.fonts.collection = collection;
                self.has_system = true;
            }
            Err(TryRecvError::Empty) => return,
            // The thread is gone, and there are no more fonts than these.
            Err(TryRecvError::Disconnected) => {}
        }
        self.waits = None;
    }

    /// The families to ask for each letter, in order. After the last, the
    /// letter's script is asked of the system.
    pub(crate) fn families(&self, family: Family) -> Vec<FontFamilyName<'static>> {
        let named = |name: &str| FontFamilyName::Named(Cow::Owned(name.to_owned()));
        let system = self
            .has_system
            .then_some(FontFamilyName::Generic(GenericFamily::SystemUi));
        let added = self.added.iter().map(|name| named(name));
        match family {
            Family::Manrope => std::iter::once(named(FAMILY))
                .chain(added)
                .chain(system)
                .collect(),
            // Without a system's there is still something to read.
            Family::System => system
                .into_iter()
                .chain(added)
                .chain(std::iter::once(named(FAMILY)))
                .collect(),
        }
    }
}

impl Style {
    pub(crate) fn cast(&self) -> Cast {
        let mut kind = self.kind;
        // These decide where lines break and stand, and no letter's shape.
        if kind.wrap == crate::style::Wrap::Balance {
            kind.wrap = crate::style::Wrap::Fill;
        }
        kind.align = crate::style::Align::Start;
        kind.lines = None;
        Cast {
            kind,
            family: self.family,
            // Its weight and tracking are its step's.
            numbers: [self.size.to_bits(), self.leading_bits()],
            right_to_left: self.right_to_left,
            language: self.language.clone(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test: it may panic")]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    use super::*;
    use crate::style::{Setting, Type};

    fn style(family: Family) -> Style {
        let setting = Setting {
            family,
            ..Setting::default()
        };
        Style::new(Type::default(), &setting)
    }

    /// Fonts whose system's are read when they are told to be, and whether they
    /// were.
    fn held() -> (Fonts, Sender<()>, Arc<AtomicBool>) {
        let (go, waits) = channel();
        let read = Arc::new(AtomicBool::new(false));
        let was = Arc::clone(&read);
        let fonts = Fonts::beside(move || {
            // Long enough to see that somebody waits, and no longer.
            let _ = waits.recv_timeout(Duration::from_secs(2));
            was.store(true, Ordering::Release);
            Collection::new(CollectionOptions::default())
        });
        (fonts, go, read)
    }

    #[test]
    fn a_text_that_manrope_has_does_not_wait_for_the_systems_fonts() {
        let (fonts, _go, read) = held();
        for words in [
            "Inbox",
            "Größe,\nnaïve",
            "1\t2",
            "",
            "© 2026 – “so”",
            "Zażółć gęślą jaźń, İstanbul",
            "Ξεσκεπάζω την ψυχοφθόρα",
            "Съешь ещё этих булок",
        ] {
            let _ = fonts.shaped(words, &style(Family::Manrope));
            assert!(!read.load(Ordering::Acquire), "{words:?} waited");
        }
        assert!(fonts.inner.borrow().waits());
    }

    #[test]
    fn a_letter_that_it_lacks_waits_and_so_does_the_systems_own_face() {
        for (words, family) in [
            ("日本", Family::Manrope),
            // Core's file of it has no Vietnamese.
            ("Tiếng Việt", Family::Manrope),
            ("Tea 🍵", Family::Manrope),
            // Manrope has these, and the picture is asked for.
            ("©\u{FE0F}", Family::Manrope),
            ("Inbox", Family::System),
        ] {
            let (fonts, go, read) = held();
            let before = fonts.shaped("Inbox", &style(Family::Manrope));
            let tells = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                go.send(()).unwrap();
            });
            let _ = fonts.shaped(words, &style(family));
            assert!(read.load(Ordering::Acquire), "{words}");
            assert!(fonts.inner.borrow().has_system && !fonts.inner.borrow().waits());
            // What was shaped before is not shaped again.
            let after = fonts.shaped("Inbox", &style(Family::Manrope));
            assert!(Rc::ptr_eq(&before, &after));
            tells.join().unwrap();
        }
    }

    #[test]
    fn a_font_of_the_applications_own_stays_when_they_come() {
        let (fonts, go, _) = held();
        let names = fonts.add(MANROPE.to_vec());
        assert_ne!(names, [""; 0]);
        go.send(()).unwrap();
        fonts.inner.borrow_mut().arrive(true);
        let mut inner = fonts.inner.borrow_mut();
        for name in names.iter().map(String::as_str).chain([FAMILY]) {
            assert!(inner.fonts.collection.family_id(name).is_some(), "{name}");
        }
    }

    /// Where the system's cannot be read there is still Manrope.
    #[test]
    fn a_thread_that_is_gone_is_not_waited_for() {
        let fonts = Fonts::beside(|| std::panic::resume_unwind(Box::new(())));
        let _ = fonts.shaped("日本", &style(Family::Manrope));
        assert!(!fonts.inner.borrow().waits() && !fonts.inner.borrow().has_system);
    }
}
