//! Words set in lines.

use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;

use icu_segmenter::GraphemeClusterSegmenter;
use parley::{
    Alignment, AlignmentOptions, BaseDirection, FontFamily, FontFeature, FontFeatures, FontWeight,
    Layout, LineHeight, OverflowWrap, PositionedLayoutItem, StyleProperty, TextWrapMode,
};

use crate::fonts::{FaceId, Fonts, Inner};
use crate::style::{Align, Family, Style, Wrap};

/// What stands for the words that were cut.
const ELLIPSIS: char = '…';

/// How much wider a line may be than its room before it breaks, in points. A
/// text is often given the very width it asked for, and that comes back a hair
/// less in single precision.
const HAIR: f64 = 1.0 / 64.0; // lint-tokens: allow(tolerance of single precision, not a design value)

/// The room there is for words, across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Room {
    /// All they want: no line is broken but where the writer broke it.
    Widest,
    /// As little as they can do with: every line is broken where it may be.
    Narrowest,
    /// This many points.
    Within(f64),
}

/// A rectangle, in points from the top left of the block.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Across, to its left edge.
    pub x: f64,
    /// Down, to its top.
    pub y: f64,
    /// How wide.
    pub width: f64,
    /// How tall.
    pub height: f64,
}

/// One line of a block, in points from the block's top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The line's own room: its letters and its share of the space between
    /// lines.
    pub area: Rect,
    /// Down to the foot of its letters.
    pub baseline: f64,
    /// Which bytes of [`Block::shown`] are on it.
    pub text: Range<usize>,
}

/// A glyph: its number in the face, and where it stands, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// Its number in the face.
    pub id: u32,
    /// Across. It may stand between two pixels, so that letters keep the
    /// distances the typeface gives them.
    pub x: f32,
    /// Down. An unraised letter stands on a whole pixel.
    pub y: f32,
}

/// Glyphs of one face, side by side.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// What draws them ([`Fonts::face`]).
    pub face: FaceId,
    /// How large, in pixels.
    pub size: f32,
    /// The face has no weight this heavy, so its strokes are to be thickened.
    pub embolden: bool,
    /// The face has no slant, so it is to lean by this many degrees.
    pub skew: Option<f32>,
    /// The glyphs, from left to right.
    pub glyphs: Vec<Glyph>,
    /// Which bytes of [`Block::shown`] they draw.
    pub text: Range<usize>,
}

/// A style's own face, in points.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Capital {
    /// How tall its capitals are.
    tall: f32,
    /// How tall a line of it is.
    line: f32,
}

/// Words that were shaped, and not yet put on lines.
pub(crate) struct Shaped {
    layout: Layout<()>,
    narrowest: f64,
    /// How tall the capitals of its own face are.
    capitals: f64,
}

/// Words set in lines.
#[derive(Clone)]
pub struct Block {
    layout: Layout<()>,
    /// What is on the lines.
    shown: Rc<str>,
    /// How much of the whole is on them, where not all of it is.
    cut: Option<usize>,
    /// How far in from the left its lines stand, besides where the layout has
    /// them.
    inset: f64,
    capitals: f64,
}

impl core::fmt::Debug for Block {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Block")
            .field("shown", &self.shown)
            .field("cut", &self.cut)
            .field("lines", &self.lines().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Parley works in single precision, and what is handed to it is a length on a screen"
)]
pub(crate) fn single(value: f64) -> f32 {
    value as f32
}

/// Whether words have a direction of their own. Figures and signs have none.
fn has_direction(words: &str) -> bool {
    // The two marks that say a direction and draw nothing count as well.
    words
        .chars()
        .any(|c| c.is_alphabetic() || matches!(c, '\u{200e}' | '\u{200f}'))
}

impl Style {
    pub(crate) fn leading_bits(&self) -> u64 {
        self.leading.to_bits()
    }
}

/// Whether a letter has no glyph in the fonts there are. What is not drawn, as the
/// end of a line, needs none.
fn lacks(layout: &Layout<()>, words: &str) -> bool {
    let mut layout = layout.clone();
    layout.break_all_lines(None);
    let drawn = |c: char| !c.is_whitespace() && !c.is_control();
    layout.lines().any(|line| {
        line.runs().any(|run| {
            run.clusters().any(|cluster| {
                let its = words.get(cluster.text_range()).unwrap_or_default();
                its.contains(drawn) && cluster.glyphs().any(|glyph| glyph.id == 0)
            })
        })
    })
}

impl Inner {
    pub(crate) fn shape(&mut self, words: &str, style: &Style) -> Shaped {
        // Its own face is one of the system's, or a mark asks for a picture that
        // Manrope has only as a letter.
        let system = style.family == Family::System || words.contains(['\u{FE0F}', '\u{20E3}']);
        self.arrive(system);
        let shaped = self.shape_with_these(words, style);
        if self.waits() && lacks(&shaped.layout, words) {
            self.arrive(true);
            return self.shape_with_these(words, style);
        }
        shaped
    }

    fn shape_with_these(&mut self, words: &str, style: &Style) -> Shaped {
        let capital = self.capital(style);
        let layout = self.layout_of(words, style, LineHeight::Absolute(capital.line));
        Shaped {
            narrowest: f64::from(layout.calculate_content_widths().min),
            layout,
            capitals: f64::from(capital.tall),
        }
    }

    /// The style's own face, measured on one letter. So it is the same whatever
    /// the words are and whichever other faces they need.
    fn capital(&mut self, style: &Style) -> Capital {
        let cast = style.cast();
        if let Some(capital) = self.capitals.get(&cast) {
            return *capital;
        }
        let mut layout = self.layout_of("H", style, LineHeight::NORMAL);
        layout.break_all_lines(None);
        let tall = layout
            .lines()
            .next()
            .and_then(|line| line.runs().next())
            .and_then(|run| run.font_metrics().cap_height)
            .unwrap_or(single(style.size));
        let capital = Capital {
            tall,
            line: single(style.line()),
        };
        self.capitals.insert(cast, capital);
        capital
    }

    fn layout_of(&mut self, words: &str, style: &Style, line: LineHeight) -> Layout<()> {
        let families = self.families(style.family);
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, words, 1.0, false);
        let mut set = |property: StyleProperty<'_, ()>| builder.push_default(property);
        set(StyleProperty::FontFamily(FontFamily::List(Cow::Owned(
            families,
        ))));
        set(StyleProperty::FontSize(single(style.size)));
        set(StyleProperty::FontWeight(FontWeight::new(single(
            style.weight,
        ))));
        set(StyleProperty::LetterSpacing(single(style.tracking)));
        set(StyleProperty::LineHeight(line));
        // A word that is longer than its line is broken anywhere, because
        // letters never cross the edge of what holds them.
        set(StyleProperty::OverflowWrap(OverflowWrap::BreakWord));
        if style.kind.wrap == Wrap::Never {
            set(StyleProperty::TextWrapMode(TextWrapMode::NoWrap));
        }
        if style.kind.tabular {
            set(StyleProperty::FontFeatures(FontFeatures::List(Cow::Owned(
                vec![FontFeature::new(parley::setting::Tag::new(b"tnum"), 1)],
            ))));
        }
        if let Some(language) = style
            .language
            .as_deref()
            .and_then(|l| parley::fontique::Language::parse(l).ok())
        {
            set(StyleProperty::Locale(Some(language)));
        }
        builder.set_base_direction(match (has_direction(words), style.right_to_left) {
            (true, _) => BaseDirection::Auto,
            (false, true) => BaseDirection::Rtl,
            (false, false) => BaseDirection::Ltr,
        });
        builder.build(words)
    }
}

/// The edge lines keep to. It is the person's and not the words': an English
/// name in an Arabic list keeps to the right with the names around it.
fn edge(style: &Style) -> Alignment {
    match (style.kind.align, style.right_to_left) {
        (Align::Start, false) | (Align::End, true) => Alignment::Left,
        (Align::Start, true) | (Align::End, false) => Alignment::Right,
        (Align::Centre, _) => Alignment::Center,
    }
}

/// Puts shaped words on lines no wider than `width`.
fn put(layout: &mut Layout<()>, width: Option<f64>, style: &Style) {
    layout.set_alignment(edge(style), AlignmentOptions::default());
    layout.break_all_lines(width.map(|w| single(w.max(0.0) + HAIR)));
}

/// The least width that needs no more lines than `width` does.
fn balanced(layout: &mut Layout<()>, width: f64, narrowest: f64, style: &Style) -> f64 {
    put(layout, Some(width), style);
    let lines = layout.len();
    if lines < 2 {
        return width;
    }
    let (mut short, mut long) = (narrowest.min(width), f64::from(layout.width()).min(width));
    // Halved until no letter could be the difference.
    while long - short > 0.5 {
        let middle = f64::midpoint(short, long);
        put(layout, Some(middle), style);
        if layout.len() > lines {
            short = middle;
        } else {
            long = middle;
        }
    }
    long
}

impl Fonts {
    /// `words` in lines, in `room`.
    #[must_use]
    pub fn block(&self, words: &str, style: &Style, room: Room) -> Block {
        let whole = self.put(words, style, room);
        let most = style.kind.lines.map_or(usize::MAX, |n| {
            usize::try_from(n.get()).unwrap_or(usize::MAX)
        });
        if whole.layout.len() <= most {
            return whole;
        }
        self.cut(words, style, room, &whole, most)
    }

    /// Words that are not kept for the next time, because the next time they
    /// are others: a person is typing them.
    pub(crate) fn passing(&self, words: &str, style: &Style, room: Room) -> Block {
        let shaped = self.inner.borrow_mut().shape(words, style);
        self.put_shaped(words, &shaped, style, room)
    }

    fn put(&self, words: &str, style: &Style, room: Room) -> Block {
        self.put_shaped(words, &self.shaped(words, style), style, room)
    }

    fn put_shaped(&self, words: &str, shaped: &Shaped, style: &Style, room: Room) -> Block {
        let mut layout = shaped.layout.clone();
        let width = match room {
            Room::Widest => None,
            Room::Narrowest => Some(self.least(shaped, style)),
            Room::Within(width) => Some(width),
        };
        let mut inset = 0.0;
        if let (Wrap::Balance, Some(width)) = (style.kind.wrap, width) {
            let narrower = balanced(&mut layout, width, shaped.narrowest, style);
            put(&mut layout, Some(narrower), style);
            // The lines keep their breaks and stand in all the room there is.
            let left = (width - narrower).max(0.0);
            inset = match edge(style) {
                Alignment::Right => left,
                Alignment::Center => left / 2.0,
                _ => 0.0,
            };
        } else {
            put(&mut layout, width, style);
        }
        Block {
            layout,
            shown: words.into(),
            cut: None,
            inset,
            capitals: shaped.capitals,
        }
    }

    /// How narrow words can be. Those that may be cut can always be cut more.
    fn least(&self, shaped: &Shaped, style: &Style) -> f64 {
        if style.kind.lines.is_none() {
            return shaped.narrowest;
        }
        let mut dots = [0; 4];
        let dots = self.shaped(ELLIPSIS.encode_utf8(&mut dots), style);
        shaped.narrowest.min(dots.narrowest)
    }

    /// As much of `words` as `most` lines take with an ellipsis after it.
    fn cut(&self, words: &str, style: &Style, room: Room, whole: &Block, most: usize) -> Block {
        // The line after the last one counts too: its first word had no room as
        // a whole, and some of its letters may have.
        let end = whole
            .layout
            .get(most)
            .map_or(words.len(), |line| line.text_range().end);
        // What a person sees as one letter is kept or cut as one. The first
        // place to cut is before everything.
        let places: Vec<usize> = GraphemeClusterSegmenter::new()
            .segment_str(words)
            .take_while(|at| *at <= end)
            .collect();
        let part = |place: usize| {
            let at = places.get(place).copied().unwrap_or(0);
            let kept = words.get(..at).unwrap_or_default().trim_end();
            let mut shown = String::with_capacity(kept.len().saturating_add(ELLIPSIS.len_utf8()));
            shown.push_str(kept);
            shown.push(ELLIPSIS);
            let mut block = self.put(&shown, style, room);
            block.cut = Some(kept.len());
            block
        };
        // Halved to the last place that still leaves room for the ellipsis.
        let (mut fits, mut over) = (0, places.len());
        let mut best = part(0);
        while over.saturating_sub(fits) > 1 {
            let middle = fits.midpoint(over);
            let block = part(middle);
            if block.layout.len() <= most {
                fits = middle;
                best = block;
            } else {
                over = middle;
            }
        }
        best
    }
}

impl Block {
    pub(crate) fn layout(&self) -> &Layout<()> {
        &self.layout
    }

    /// How wide its widest line is, in points.
    #[must_use]
    pub fn width(&self) -> f64 {
        f64::from(self.layout.width())
    }

    /// How tall its lines are together, in points.
    #[must_use]
    pub fn height(&self) -> f64 {
        f64::from(self.layout.height())
    }

    /// From its top to the top of its first line's capitals, in points. It is
    /// the same in every [`Room`].
    #[must_use]
    pub fn above(&self) -> f64 {
        self.layout
            .first_baseline()
            .map_or(0.0, |down| f64::from(down) - self.capitals)
    }

    /// From the foot of its last line's letters to its bottom, in points.
    #[must_use]
    pub fn below(&self) -> f64 {
        self.layout
            .last_baseline()
            .map_or(0.0, |down| self.height() - f64::from(down))
    }

    /// What is on its lines: the words, or as many as there was room for and
    /// an ellipsis.
    #[must_use]
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// How many bytes of the words are shown, where they were cut. Assistive
    /// technology is given all of them, and a person has a way to them
    /// (design 08 §5).
    #[must_use]
    pub fn cut(&self) -> Option<usize> {
        self.cut
    }

    /// Whether its words are read from right to left.
    #[must_use]
    pub fn is_right_to_left(&self) -> bool {
        self.layout.is_rtl()
    }

    /// Its lines, from the top.
    pub fn lines(&self) -> impl Iterator<Item = Line> + '_ {
        self.layout.lines().map(|line| {
            let m = line.metrics();
            // The space a line ends with has no room of its own. Read from the
            // right, it is on the left of the letters.
            let after = if self.layout.is_rtl() {
                m.hanging_advance
            } else {
                0.0
            };
            Line {
                area: Rect {
                    x: self.inset + f64::from(m.offset + after),
                    y: f64::from(m.block_min_coord),
                    width: f64::from(m.advance - m.hanging_advance),
                    height: f64::from(m.block_max_coord - m.block_min_coord),
                },
                baseline: f64::from(m.baseline),
                text: line.text_range(),
            }
        })
    }
}

impl Fonts {
    /// The glyphs of `block`, with its top left at `at` in points, on a screen
    /// with `scale` pixels to the point.
    ///
    /// Every line's foot is a whole number of points below the top of the block, as on the
    /// baseline's boards, and on a whole pixel, which keeps the feet and the crossbars of
    /// letters sharp at 125 and 175 per cent as well.
    #[must_use]
    pub fn runs(&self, block: &Block, at: (f64, f64), scale: f64) -> Vec<Run> {
        let faces = &mut self.inner.borrow_mut().faces;
        let mut runs = Vec::new();
        for line in block.layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                    continue;
                };
                let run = glyphs.run();
                let coords = run.normalized_coords().iter().map(|c| c.to_bits());
                // In points first, as the baseline's boards have it: a line stands at the
                // same height of its room on every screen.
                let foot = at.1 + f64::from(glyphs.baseline()).round();
                let foot = (foot * scale).round();
                let synthesis = run.synthesis();
                runs.push(Run {
                    face: faces.id(run.font(), coords.collect()),
                    size: single(f64::from(run.font_size()) * scale),
                    embolden: synthesis.embolden(),
                    skew: synthesis.skew(),
                    glyphs: glyphs
                        .positioned_glyphs()
                        .map(|g| Glyph {
                            id: g.id,
                            x: single((at.0 + block.inset + f64::from(g.x)) * scale),
                            // How far it is raised from the line's foot.
                            y: single(
                                foot + (f64::from(g.y) - f64::from(glyphs.baseline())) * scale,
                            ),
                        })
                        .collect(),
                    text: run.text_range(),
                });
            }
        }
        runs
    }
}
