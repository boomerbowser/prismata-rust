//! The debug form: a scene as text, one node per line, children indented two
//! spaces under their group or surface. `Scene`'s `Display` writes it and
//! [`Scene::parse`] reads it back to an equal scene.
//!
//! Numbers are written as Rust writes an `f32`, the shortest digits that read
//! back to the same bits, so the round trip is exact. Recipes are written by
//! reference (the record's id and the part worn) and branches by what
//! selected them, never by their values. Reading goes through the same
//! constructors as building does: text cannot make a scene that code could
//! not, a Resin plane inside a Resin plane included. Reading never panics:
//! any text gives a scene or a [`ParseError`]. The one scene that prints but
//! does not read back is one nested deeper than [`MAX_DEPTH`] levels, which
//! the reader refuses so that hostile text cannot exhaust the stack.
//!
//! ```text
//! prismata-scene 1
//! viewport 800 600
//! shape rect 0 0 800 600 0 0 0 0 fill solid 0.9 0.92 0.95 1
//! surface "frost" opening fallback none fidelity baseline atmosphere aurora shape 24 24 360 552 24 24 24 24
//!   text font 1 size 15 origin 48 64 bounds 48 50 120 18 paint solid 0 0 0 1 glyphs 2 41 0 0 42 9 0 text "Hi"
//!   hit 7 48 96 120 44 22 22 22 22
//! ```

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Display, Formatter, Write};

use prismata_core::fidelity::Tier;
use prismata_core::preferences::{AtmosphereStyle, Overlay};
use prismata_core::surfaces::Fallback;

use crate::geometry::{Affine, Point, Rect, RoundedRect};
use crate::node::{
    Cover, External, FontId, Glyph, Group, HitId, HitRegion, Image, ImageId, Node, Outline, PathEl,
    Sampling, SceneError, Shape, Surface, TextRun, TextureId,
};
use crate::paint::{Color, LinearGradient, Paint, Stop, Stroke};
use crate::scene::Scene;
use crate::surface::{Form, LookId, Part, RecipeRef, Resolution};

/// The first line of every dump, naming the form's version.
const HEADER: &str = "prismata-scene 1";

/// The deepest nesting the reader accepts, so that hostile text cannot
/// exhaust the stack. A real interface nests a few dozen levels at most.
pub const MAX_DEPTH: usize = 256;

/// Why text is not a scene's debug form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The line, counting from 1.
    pub line: usize,
    /// What is wrong with it.
    pub kind: ParseErrorKind,
}

/// What is wrong with a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The text does not start with this form's header.
    Header,
    /// The second line is not `viewport W H`.
    Viewport,
    /// Indentation that is not two spaces per level under a group or
    /// surface.
    Indentation,
    /// A word was expected here.
    Expected(&'static str),
    /// A number that does not read as one.
    Number,
    /// A string that does not close, or an escape that is not `\\`, `\"` or
    /// `\u{…}` naming a character.
    Text,
    /// No record, part, fallback, tier, atmosphere or sampling of that name.
    Unknown(String),
    /// Words left over after a complete node.
    Trailing,
    /// Nesting deeper than [`MAX_DEPTH`] levels.
    TooDeep,
    /// The node cannot be built.
    Scene(SceneError),
}

impl Display for ParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match &self.kind {
            ParseErrorKind::Header => write!(f, "expected `{HEADER}`"),
            ParseErrorKind::Viewport => f.write_str("expected `viewport WIDTH HEIGHT`"),
            ParseErrorKind::Indentation => {
                f.write_str("indentation is two spaces per level, under a group or surface")
            }
            ParseErrorKind::Expected(what) => write!(f, "expected {what}"),
            ParseErrorKind::Number => f.write_str("not a number"),
            ParseErrorKind::Text => f.write_str("an unclosed string or a bad escape"),
            ParseErrorKind::Unknown(name) => write!(f, "unknown name `{name}`"),
            ParseErrorKind::Trailing => f.write_str("words after the end of the node"),
            ParseErrorKind::TooDeep => write!(f, "nested deeper than {MAX_DEPTH} levels"),
            ParseErrorKind::Scene(e) => Display::fmt(e, f),
        }
    }
}

// ---- Writing ----

/// Whether a character is written as an escape: anything invisible or that
/// reorders text (controls, bidirectional controls, zero-width characters),
/// so a dump shows exactly what a run holds.
fn escaped(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

fn write_str(out: &mut impl Write, text: &str) -> fmt::Result {
    out.write_char('"')?;
    for c in text.chars() {
        match c {
            '"' => out.write_str("\\\"")?,
            '\\' => out.write_str("\\\\")?,
            c if escaped(c) => write!(out, "\\u{{{:x}}}", u32::from(c))?,
            c => out.write_char(c)?,
        }
    }
    out.write_char('"')
}

fn write_rect(out: &mut impl Write, r: Rect) -> fmt::Result {
    write!(out, "{} {} {} {}", r.x(), r.y(), r.width(), r.height())
}

fn write_rrect(out: &mut impl Write, shape: RoundedRect) -> fmt::Result {
    write_rect(out, shape.rect())?;
    for radius in shape.radii() {
        write!(out, " {radius}")?;
    }
    Ok(())
}

fn write_color(out: &mut impl Write, color: Color) -> fmt::Result {
    let [red, green, blue, alpha] = color.channels();
    write!(out, "{red} {green} {blue} {alpha}")
}

fn write_paint(out: &mut impl Write, paint: &Paint) -> fmt::Result {
    match paint {
        Paint::Text(look) => write!(out, "text {}", look.0),
        Paint::Solid(c) => {
            out.write_str("solid ")?;
            write_color(out, *c)
        }
        Paint::Linear(g) => {
            let (s, e) = (g.start(), g.end());
            write!(
                out,
                "linear {} {} {} {} {}",
                s.x(),
                s.y(),
                e.x(),
                e.y(),
                g.stops().len()
            )?;
            for stop in g.stops() {
                write!(out, " {} ", stop.offset())?;
                write_color(out, stop.color())?;
            }
            Ok(())
        }
    }
}

fn write_point(out: &mut impl Write, p: Point) -> fmt::Result {
    write!(out, " {} {}", p.x(), p.y())
}

fn write_surface(out: &mut impl Write, s: &Surface) -> fmt::Result {
    let recipe = s.recipe();
    out.write_str("surface ")?;
    write_str(out, recipe.id())?;
    match recipe.part() {
        Part::Base => {}
        Part::Also(key) => {
            out.write_str(" also ")?;
            write_str(out, key)?;
        }
        Part::Alternative(key) => {
            out.write_str(" alternative ")?;
            write_str(out, key)?;
        }
    }
    out.write_str(match s.form() {
        Form::Opening => " opening",
        Form::Nested => " nested",
    })?;
    write_look(out, s.look())?;
    write_resolution(out, s.resolution())?;
    out.write_str(" shape ")?;
    write_rrect(out, s.shape())?;
    Ok(())
}

/// The window's own theme is not written.
fn write_look(out: &mut impl Write, look: LookId) -> fmt::Result {
    if look == LookId::default() {
        return Ok(());
    }
    write!(out, " look {}", look.0)
}

fn write_resolution(out: &mut impl Write, r: Resolution) -> fmt::Result {
    write!(
        out,
        " fallback {} fidelity {} atmosphere {}",
        r.fallback().map_or("none", Fallback::key),
        r.fidelity().name(),
        r.atmosphere().as_str()
    )
}

fn write_shape(out: &mut impl Write, s: &Shape) -> fmt::Result {
    out.write_str("shape ")?;
    match s.outline() {
        Outline::Rect(r) => {
            out.write_str("rect ")?;
            write_rrect(out, *r)?;
        }
        Outline::Path(els) => {
            write!(out, "path {}", els.len())?;
            for el in els {
                match *el {
                    PathEl::MoveTo(p) => {
                        out.write_str(" M")?;
                        write_point(out, p)?;
                    }
                    PathEl::LineTo(p) => {
                        out.write_str(" L")?;
                        write_point(out, p)?;
                    }
                    PathEl::QuadTo(p, q) => {
                        out.write_str(" Q")?;
                        write_point(out, p)?;
                        write_point(out, q)?;
                    }
                    PathEl::CubicTo(p, q, r) => {
                        out.write_str(" C")?;
                        write_point(out, p)?;
                        write_point(out, q)?;
                        write_point(out, r)?;
                    }
                    PathEl::Close => out.write_str(" Z")?,
                }
            }
        }
    }
    if let Some(fill) = s.fill() {
        out.write_str(" fill ")?;
        write_paint(out, fill)?;
    }
    if let Some(stroke) = s.stroke() {
        write!(out, " stroke {} ", stroke.width())?;
        write_paint(out, stroke.paint())?;
    }
    Ok(())
}

fn write_text(out: &mut impl Write, t: &TextRun) -> fmt::Result {
    write!(out, "text font {} size {} origin", t.font().0, t.size())?;
    write_point(out, t.origin())?;
    out.write_str(" bounds ")?;
    write_rect(out, t.bounds())?;
    out.write_str(" paint ")?;
    write_paint(out, t.paint())?;
    write!(out, " glyphs {}", t.glyphs().len())?;
    for g in t.glyphs() {
        write!(out, " {}", g.id())?;
        write_point(out, g.offset())?;
    }
    if t.embolden() {
        out.write_str(" embolden")?;
    }
    if let Some(skew) = t.skew() {
        write!(out, " skew {skew}")?;
    }
    out.write_str(" text ")?;
    write_str(out, t.text())?;
    Ok(())
}

fn write_node(out: &mut impl Write, node: &Node, depth: usize) -> fmt::Result {
    for _ in 0..depth {
        out.write_str("  ")?;
    }
    let children = match node {
        Node::Group(g) => {
            out.write_str("group matrix")?;
            for coefficient in g.transform().coefficients() {
                write!(out, " {coefficient}")?;
            }
            write!(out, " opacity {}", g.opacity())?;
            if let Some(clip) = g.clip() {
                out.write_str(" clip ")?;
                write_rrect(out, clip)?;
            }
            g.children()
        }
        Node::Surface(s) => {
            write_surface(out, s)?;
            s.children()
        }
        Node::Cover(c) => {
            write!(out, "cover {}", c.overlay().as_str())?;
            write_look(out, c.look())?;
            write_resolution(out, c.resolution())?;
            out.write_str(" dest ")?;
            write_rect(out, c.dest())?;
            &[]
        }
        Node::Shape(s) => {
            write_shape(out, s)?;
            &[]
        }
        Node::Text(t) => {
            write_text(out, t)?;
            &[]
        }
        Node::Image(i) => {
            write!(out, "image {} dest ", i.image().0)?;
            write_rect(out, i.dest())?;
            write!(
                out,
                " sampling {} opacity {}",
                match i.sampling() {
                    Sampling::Linear => "linear",
                    Sampling::Nearest => "nearest",
                },
                i.opacity()
            )?;
            &[]
        }
        Node::External(e) => {
            write!(out, "external {} dest ", e.texture().0)?;
            write_rect(out, e.dest())?;
            &[]
        }
        Node::Hit(h) => {
            write!(out, "hit {} ", h.id().0)?;
            write_rrect(out, h.shape())?;
            &[]
        }
    };
    out.write_char('\n')?;
    for child in children {
        write_node(out, child, depth.saturating_add(1))?;
    }
    Ok(())
}

impl Display for Scene {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "{HEADER}")?;
        writeln!(f, "viewport {} {}", self.width(), self.height())?;
        for node in self.nodes() {
            write_node(f, node, 0)?;
        }
        Ok(())
    }
}

// ---- Reading ----

/// One word of a line, or one string.
#[derive(Debug, Clone, PartialEq)]
enum Token<'a> {
    Word(&'a str),
    Str(String),
}

/// Splits a line into words and strings.
fn tokenize(line: &str) -> Result<Vec<Token<'_>>, ParseErrorKind> {
    let mut tokens = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches(' ');
        let Some(first) = rest.chars().next() else {
            return Ok(tokens);
        };
        if first == '"' {
            let (text, after) = read_string(rest.get(1..).unwrap_or_default())?;
            tokens.push(Token::Str(text));
            rest = after;
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            let (word, after) = rest.split_at_checked(end).ok_or(ParseErrorKind::Text)?;
            tokens.push(Token::Word(word));
            rest = after;
        }
    }
}

/// Reads a string's body up to its closing quote, and what follows it.
fn read_string(body: &str) -> Result<(String, &str), ParseErrorKind> {
    let mut text = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                let after = body
                    .get(i.saturating_add(1)..)
                    .ok_or(ParseErrorKind::Text)?;
                if !(after.is_empty() || after.starts_with(' ')) {
                    return Err(ParseErrorKind::Text);
                }
                return Ok((text, after));
            }
            '\\' => match chars.next() {
                Some((_, '"')) => text.push('"'),
                Some((_, '\\')) => text.push('\\'),
                Some((_, 'u')) => {
                    if chars.next().map(|(_, c)| c) != Some('{') {
                        return Err(ParseErrorKind::Text);
                    }
                    let mut code = 0u32;
                    let mut digits = 0u32;
                    loop {
                        let (_, d) = chars.next().ok_or(ParseErrorKind::Text)?;
                        if d == '}' {
                            break;
                        }
                        let v = d.to_digit(16).ok_or(ParseErrorKind::Text)?;
                        digits = digits.saturating_add(1);
                        if digits > 6 {
                            return Err(ParseErrorKind::Text);
                        }
                        code = code.saturating_mul(16).saturating_add(v);
                    }
                    if digits == 0 {
                        return Err(ParseErrorKind::Text);
                    }
                    text.push(char::from_u32(code).ok_or(ParseErrorKind::Text)?);
                }
                _ => return Err(ParseErrorKind::Text),
            },
            c => text.push(c),
        }
    }
    Err(ParseErrorKind::Text)
}

/// The words of one line, read in order.
struct Cursor<'a> {
    tokens: core::iter::Peekable<alloc::vec::IntoIter<Token<'a>>>,
}

impl<'a> Cursor<'a> {
    fn new(tokens: Vec<Token<'a>>) -> Self {
        Self {
            tokens: tokens.into_iter().peekable(),
        }
    }
    fn word(&mut self, what: &'static str) -> Result<&'a str, ParseErrorKind> {
        match self.tokens.next() {
            Some(Token::Word(w)) => Ok(w),
            _ => Err(ParseErrorKind::Expected(what)),
        }
    }
    fn keyword(&mut self, word: &'static str) -> Result<(), ParseErrorKind> {
        (self.word(word)? == word)
            .then_some(())
            .ok_or(ParseErrorKind::Expected(word))
    }
    fn peek_is(&mut self, word: &str) -> bool {
        matches!(self.tokens.peek(), Some(Token::Word(w)) if *w == word)
    }
    fn string(&mut self, what: &'static str) -> Result<String, ParseErrorKind> {
        match self.tokens.next() {
            Some(Token::Str(s)) => Ok(s),
            _ => Err(ParseErrorKind::Expected(what)),
        }
    }
    fn f32(&mut self) -> Result<f32, ParseErrorKind> {
        self.word("a number")?
            .parse()
            .map_err(|_| ParseErrorKind::Number)
    }
    fn u32(&mut self) -> Result<u32, ParseErrorKind> {
        self.word("a whole number")?
            .parse()
            .map_err(|_| ParseErrorKind::Number)
    }
    fn u64(&mut self) -> Result<u64, ParseErrorKind> {
        self.word("a whole number")?
            .parse()
            .map_err(|_| ParseErrorKind::Number)
    }
    /// A count of items that follow, each at least `min_words` words long:
    /// a count the line cannot hold is refused before anything is reserved.
    fn count(&mut self, min_words: usize) -> Result<usize, ParseErrorKind> {
        let n: usize = self
            .word("a count")?
            .parse()
            .map_err(|_| ParseErrorKind::Number)?;
        (n.saturating_mul(min_words) <= self.tokens.len())
            .then_some(n)
            .ok_or(ParseErrorKind::Number)
    }
    fn point(&mut self) -> Result<Point, ParseErrorKind> {
        Ok(Point::new(self.f32()?, self.f32()?))
    }
    fn rect(&mut self) -> Result<Rect, ParseErrorKind> {
        Ok(Rect::new(
            self.f32()?,
            self.f32()?,
            self.f32()?,
            self.f32()?,
        ))
    }
    fn rrect(&mut self) -> Result<RoundedRect, ParseErrorKind> {
        let rect = self.rect()?;
        Ok(RoundedRect::new(
            rect,
            [self.f32()?, self.f32()?, self.f32()?, self.f32()?],
        ))
    }
    fn color(&mut self) -> Result<Color, ParseErrorKind> {
        Ok(Color::new(
            self.f32()?,
            self.f32()?,
            self.f32()?,
            self.f32()?,
        ))
    }
    fn paint(&mut self) -> Result<Paint, ParseErrorKind> {
        match self.word("`solid`, `linear` or `text`")? {
            "text" => Ok(Paint::Text(LookId(self.u32()?))),
            "solid" => Ok(Paint::Solid(self.color()?)),
            "linear" => {
                let (start, end) = (self.point()?, self.point()?);
                let n = self.count(5)?;
                let mut stops = Vec::with_capacity(n);
                for _ in 0..n {
                    stops.push(Stop::new(self.f32()?, self.color()?));
                }
                Ok(Paint::Linear(LinearGradient::new(start, end, stops)))
            }
            other => Err(ParseErrorKind::Unknown(other.into())),
        }
    }
    fn end(mut self) -> Result<(), ParseErrorKind> {
        self.tokens
            .next()
            .is_none()
            .then_some(())
            .ok_or(ParseErrorKind::Trailing)
    }
}

/// A line: its number, its depth and its words after the indentation.
struct Line<'a> {
    number: usize,
    depth: usize,
    text: &'a str,
}

/// What a group or surface line says, before its children are read.
enum Head {
    Group(Affine, f32, Option<RoundedRect>),
    Surface(RecipeRef, Form, LookId, Resolution, RoundedRect),
    Leaf(Node),
}

fn parse_surface(c: &mut Cursor<'_>) -> Result<Head, ParseErrorKind> {
    let id = c.string("a record's id")?;
    let mut recipe = RecipeRef::new(&id).ok_or(ParseErrorKind::Unknown(id))?;
    if c.peek_is("also") {
        c.keyword("also")?;
        let key = c.string("a selector")?;
        recipe = recipe.also(&key).ok_or(ParseErrorKind::Unknown(key))?;
    } else if c.peek_is("alternative") {
        c.keyword("alternative")?;
        let key = c.string("an alternative")?;
        recipe = recipe
            .alternative(&key)
            .ok_or(ParseErrorKind::Unknown(key))?;
    }
    let form = match c.word("`opening` or `nested`")? {
        "opening" => Form::Opening,
        "nested" => Form::Nested,
        other => return Err(ParseErrorKind::Unknown(other.into())),
    };
    let (look, resolution) = (parse_look(c)?, parse_resolution(c)?);
    c.keyword("shape")?;
    let shape = c.rrect()?;
    Ok(Head::Surface(recipe, form, look, resolution, shape))
}

fn parse_look(c: &mut Cursor<'_>) -> Result<LookId, ParseErrorKind> {
    if !c.peek_is("look") {
        return Ok(LookId::default());
    }
    c.keyword("look")?;
    Ok(LookId(c.u32()?))
}

fn parse_resolution(c: &mut Cursor<'_>) -> Result<Resolution, ParseErrorKind> {
    c.keyword("fallback")?;
    let fallback = match c.word("a fallback")? {
        "none" => None,
        key => Some(
            Fallback::ALL
                .into_iter()
                .find(|f| f.key() == key)
                .ok_or_else(|| ParseErrorKind::Unknown(key.into()))?,
        ),
    };
    c.keyword("fidelity")?;
    let tier = c.word("a fidelity tier")?;
    let fidelity = Tier::from_name(tier).ok_or_else(|| ParseErrorKind::Unknown(tier.into()))?;
    c.keyword("atmosphere")?;
    let style = c.word("an atmosphere style")?;
    let atmosphere =
        AtmosphereStyle::parse(style).ok_or_else(|| ParseErrorKind::Unknown(style.into()))?;
    Ok(Resolution::new(fallback, fidelity, atmosphere))
}

fn parse_shape(c: &mut Cursor<'_>) -> Result<Head, ParseErrorKind> {
    let outline = match c.word("`rect` or `path`")? {
        "rect" => Outline::Rect(c.rrect()?),
        "path" => {
            let n = c.count(1)?;
            let mut els = Vec::with_capacity(n);
            for _ in 0..n {
                els.push(match c.word("a path element")? {
                    "M" => PathEl::MoveTo(c.point()?),
                    "L" => PathEl::LineTo(c.point()?),
                    "Q" => PathEl::QuadTo(c.point()?, c.point()?),
                    "C" => PathEl::CubicTo(c.point()?, c.point()?, c.point()?),
                    "Z" => PathEl::Close,
                    other => return Err(ParseErrorKind::Unknown(other.into())),
                });
            }
            Outline::Path(els)
        }
        other => return Err(ParseErrorKind::Unknown(other.into())),
    };
    let fill = if c.peek_is("fill") {
        c.keyword("fill")?;
        Some(c.paint()?)
    } else {
        None
    };
    let stroke = if c.peek_is("stroke") {
        c.keyword("stroke")?;
        let width = c.f32()?;
        Some(Stroke::new(width, c.paint()?))
    } else {
        None
    };
    Ok(Head::Leaf(Shape::new(outline, fill, stroke).into()))
}

fn parse_text(c: &mut Cursor<'_>) -> Result<Head, ParseErrorKind> {
    c.keyword("font")?;
    let font = FontId(c.u32()?);
    c.keyword("size")?;
    let size = c.f32()?;
    c.keyword("origin")?;
    let origin = c.point()?;
    c.keyword("bounds")?;
    let bounds = c.rect()?;
    c.keyword("paint")?;
    let paint = c.paint()?;
    c.keyword("glyphs")?;
    let n = c.count(3)?;
    let mut glyphs = Vec::with_capacity(n);
    for _ in 0..n {
        let id = c.u32()?;
        glyphs.push(Glyph::new(id, c.point()?));
    }
    let embolden = c.peek_is("embolden");
    if embolden {
        c.keyword("embolden")?;
    }
    let skew = if c.peek_is("skew") {
        c.keyword("skew")?;
        Some(c.f32()?)
    } else {
        None
    };
    c.keyword("text")?;
    let text = c.string("the run's text")?;
    let run = TextRun::new(font, size, origin, bounds, paint, glyphs, text);
    Ok(Head::Leaf(run.made(embolden, skew).into()))
}

fn parse_head(text: &str) -> Result<Head, ParseErrorKind> {
    let mut c = Cursor::new(tokenize(text)?);
    let head = match c.word("a node")? {
        "group" => {
            c.keyword("matrix")?;
            let mut m = [0.0f32; 6];
            for v in &mut m {
                *v = c.f32()?;
            }
            c.keyword("opacity")?;
            let opacity = c.f32()?;
            let clip = if c.peek_is("clip") {
                c.keyword("clip")?;
                Some(c.rrect()?)
            } else {
                None
            };
            Head::Group(Affine::new(m), opacity, clip)
        }
        "surface" => parse_surface(&mut c)?,
        "cover" => {
            let name = c.word("an overlay")?;
            let overlay = Overlay::parse(name);
            let overlay = overlay.ok_or_else(|| ParseErrorKind::Unknown(name.into()))?;
            let (look, resolution) = (parse_look(&mut c)?, parse_resolution(&mut c)?);
            c.keyword("dest")?;
            Head::Leaf(Cover::new(overlay, look, resolution, c.rect()?).into())
        }
        "shape" => parse_shape(&mut c)?,
        "text" => parse_text(&mut c)?,
        "image" => {
            let image = ImageId(c.u64()?);
            c.keyword("dest")?;
            let dest = c.rect()?;
            c.keyword("sampling")?;
            let sampling = match c.word("`linear` or `nearest`")? {
                "linear" => Sampling::Linear,
                "nearest" => Sampling::Nearest,
                other => return Err(ParseErrorKind::Unknown(other.into())),
            };
            c.keyword("opacity")?;
            Head::Leaf(Image::new(image, dest, sampling, c.f32()?).into())
        }
        "external" => {
            let texture = TextureId(c.u64()?);
            c.keyword("dest")?;
            Head::Leaf(External::new(texture, c.rect()?).into())
        }
        "hit" => {
            let id = HitId(c.u64()?);
            Head::Leaf(HitRegion::new(id, c.rrect()?).into())
        }
        other => return Err(ParseErrorKind::Unknown(other.into())),
    };
    c.end()?;
    Ok(head)
}

/// Reads the nodes at `depth` from `lines[*at..]`, with their children.
fn parse_nodes(lines: &[Line<'_>], at: &mut usize, depth: usize) -> Result<Vec<Node>, ParseError> {
    let mut nodes = Vec::new();
    while let Some(line) = lines.get(*at) {
        if line.depth < depth {
            break;
        }
        let fail = |kind| ParseError {
            line: line.number,
            kind,
        };
        if line.depth > depth {
            return Err(fail(ParseErrorKind::Indentation));
        }
        *at = at.saturating_add(1);
        let head = parse_head(line.text).map_err(fail)?;
        let node = match head {
            Head::Leaf(node) => {
                if lines.get(*at).is_some_and(|next| next.depth > depth) {
                    return Err(ParseError {
                        line: line.number.saturating_add(1),
                        kind: ParseErrorKind::Indentation,
                    });
                }
                node
            }
            Head::Group(transform, opacity, clip) => {
                let children = parse_nodes(lines, at, depth.saturating_add(1))?;
                Group::new(transform, clip, opacity, children).into()
            }
            Head::Surface(recipe, form, look, resolution, shape) => {
                let children = parse_nodes(lines, at, depth.saturating_add(1))?;
                Surface::new(recipe, form, resolution, shape, children)
                    .map_err(|e| fail(ParseErrorKind::Scene(e)))?
                    .in_look(look)
                    .into()
            }
        };
        nodes.push(node);
    }
    Ok(nodes)
}

impl Scene {
    /// Reads a scene's debug form, as `Display` writes it.
    ///
    /// # Errors
    ///
    /// A [`ParseError`] naming the first line that is not part of a scene,
    /// including one whose node cannot be built (a Resin plane inside a
    /// Resin plane).
    pub fn parse(text: &str) -> Result<Scene, ParseError> {
        let mut raw = text
            .lines()
            .enumerate()
            .map(|(i, l)| (i.saturating_add(1), l));
        let fail = |line, kind| ParseError { line, kind };
        match raw.next() {
            Some((_, h)) if h == HEADER => {}
            _ => return Err(fail(1, ParseErrorKind::Header)),
        }
        let viewport = raw.next().ok_or(fail(2, ParseErrorKind::Viewport))?;
        let mut c =
            Cursor::new(tokenize(viewport.1).map_err(|_| fail(2, ParseErrorKind::Viewport))?);
        let size = (|| {
            c.keyword("viewport")?;
            let size = (c.f32()?, c.f32()?);
            c.end()?;
            Ok::<_, ParseErrorKind>(size)
        })()
        .map_err(|_| fail(2, ParseErrorKind::Viewport))?;
        let mut lines = Vec::new();
        for (number, line) in raw {
            if line.trim().is_empty() {
                continue;
            }
            let text = line.trim_start_matches(' ');
            let indent = line.len().saturating_sub(text.len());
            if indent % 2 != 0 || text.starts_with('\t') {
                return Err(fail(number, ParseErrorKind::Indentation));
            }
            if indent / 2 > MAX_DEPTH {
                return Err(fail(number, ParseErrorKind::TooDeep));
            }
            lines.push(Line {
                number,
                depth: indent / 2,
                text,
            });
        }
        let mut at = 0;
        let nodes = parse_nodes(&lines, &mut at, 0)?;
        Ok(Scene::new(size.0, size.1, nodes))
    }
}
