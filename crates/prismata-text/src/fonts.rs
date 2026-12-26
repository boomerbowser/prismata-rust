//! The typefaces, and which letters each one draws.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::{FontContext, FontData, FontFamilyName, GenericFamily, LayoutContext};
use prismata_core::generated::flat::typography::FAMILY;

use crate::block::{Capital, Shaped};
use crate::style::{Family, Style};

/// Manrope as core publishes it: one file with every weight from 200 to 800.
static MANROPE: &[u8] = include_bytes!("../fonts/Manrope.ttf");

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
    #[must_use]
    pub fn new() -> Self {
        Self::with_system(true)
    }

    /// Manrope alone. Every machine sets text alike with it, so a test that
    /// compares where letters go uses this. A letter Manrope lacks is an empty
    /// box, unless [`add`](Self::add) brings a font that has it.
    #[must_use]
    pub fn bundled() -> Self {
        Self::with_system(false)
    }

    fn with_system(system_fonts: bool) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts,
        });
        collection.register_fonts(
            Blob::new(Arc::new(MANROPE)),
            // The file calls its default instance "Manrope ExtraLight".
            Some(FontInfoOverride {
                family_name: Some(FAMILY),
                ..FontInfoOverride::default()
            }),
        );
        Self {
            inner: RefCell::new(Inner {
                fonts: FontContext {
                    collection,
                    source_cache: SourceCache::default(),
                },
                layouts: LayoutContext::new(),
                faces: Faces::default(),
                added: Vec::new(),
                has_system: system_fonts,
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
        let found = inner
            .fonts
            .collection
            .register_fonts(Blob::new(Arc::new(file)), None);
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

impl Inner {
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
