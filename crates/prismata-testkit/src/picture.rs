//! Golden pictures, drawn on the software renderer (design 09 §5): every
//! component, state, form, mode and density, with no graphics processor.
//!
//! [`capture`] writes the screen as [`prismata_ui::Root`] lays it out, through
//! the renderer's own software path: [`draw_plain`](prismata_render::picture::draw_plain)
//! where the screen cannot blur, and [`Software`](prismata_render::software::Software)
//! for the pixels. A [`Shot`] is four bytes to a pixel, red then green then blue
//! then alpha. Kept shots are PNGs; comparing allows a tolerance in levels of
//! 255 that the caller chooses, as the native tolerances are proposed (design
//! 09 §5.1).

use std::fmt;
use std::path::Path;

use prismata_core::preferences::Mode;
use prismata_platform::settings::Accent;
use prismata_render::compositor::Size;
use prismata_render::look::{Look, Missing};
use prismata_render::picture::draw_plain;
use prismata_render::software::Software;
use prismata_text::{FaceId, Fonts};
use prismata_ui::{Canvas, Root, View};

/// Why a screen could not be drawn as a [`Shot`].
#[derive(Debug)]
pub enum DrawError {
    /// Core gives no value that a material needs.
    Missing(Missing),
    /// Some of the scene cannot be drawn yet; the count is how many things.
    Left(usize),
    /// The software renderer could not draw it, in its own words.
    Trouble(String),
    /// The viewport has no fixed height, so there is no picture to take.
    NoHeight,
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(missing) => write!(f, "{missing}"),
            Self::Left(count) => write!(f, "{count} thing(s) of the scene cannot be drawn"),
            Self::Trouble(words) => write!(f, "the software renderer: {words}"),
            Self::NoHeight => f.write_str("the viewport has no fixed height to capture"),
        }
    }
}

impl std::error::Error for DrawError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Missing(missing) => Some(missing),
            Self::Left(_) | Self::Trouble(_) | Self::NoHeight => None,
        }
    }
}

/// How one theme is painted: its palette and mode, and a person's contrast
/// colours over them.
///
/// # Errors
///
/// [`Missing`] names what core does not have.
fn look_of(theme: &prismata_ui::Theme) -> Result<Look, Missing> {
    let used = theme.used();
    let look = Look::new(used, used.mode == Mode::Dark)?;
    Ok(match theme.contrast() {
        Some(contrast) => look.in_contrast(ink(contrast.canvas), ink(contrast.text)),
        None => look,
    })
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a colour's channels, for which single precision is plenty"
)]
fn ink(colour: Accent) -> [f32; 4] {
    [
        colour.red as f32,
        colour.green as f32,
        colour.blue as f32,
        1.0,
    ]
}

/// A screen as the software renderer draws it: RGBA, four bytes to a pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Shot {
    /// A shot from its bytes: red, green, blue then alpha for each pixel, row
    /// by row from the top.
    ///
    /// # Errors
    ///
    /// [`ShotError::Format`] where either side is zero or the bytes are not
    /// four for each pixel.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, ShotError> {
        if width == 0 || height == 0 {
            return Err(ShotError::Format(format!("{width} by {height} pixels")));
        }
        let expected = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4));
        match expected {
            Some(expected) if expected == pixels.len() => Ok(Self {
                width,
                height,
                pixels,
            }),
            Some(expected) => Err(ShotError::Format(format!(
                "{} bytes for {width} by {height} pixels, where {expected} would fill them",
                pixels.len()
            ))),
            None => Err(ShotError::Format(format!(
                "{width} by {height} pixels is too many to count"
            ))),
        }
    }

    /// How many pixels wide it is.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// How many pixels tall it is.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Red, green, blue then alpha for each pixel, row by row from the top.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Writes the shot as a PNG at `path`.
    ///
    /// # Errors
    ///
    /// [`ShotError::Io`] where the file cannot be created, and
    /// [`ShotError::Encode`] where the PNG cannot be written.
    pub fn write_png(&self, path: &Path) -> Result<(), ShotError> {
        let file = std::fs::File::create(path).map_err(ShotError::Io)?;
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header().map_err(ShotError::Encode)?;
        writer
            .write_image_data(&self.pixels)
            .map_err(ShotError::Encode)
    }

    /// Reads a shot from a PNG at `path`. The picture must be RGBA8 after the
    /// decoder's own expansion.
    ///
    /// # Errors
    ///
    /// [`ShotError::Io`] where the file cannot be opened, [`ShotError::Decode`]
    /// where it is not a PNG, and [`ShotError::Format`] where it is not RGBA8 or
    /// its bytes do not fill its size.
    pub fn read_png(path: &Path) -> Result<Self, ShotError> {
        let file = std::fs::File::open(path).map_err(ShotError::Io)?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(ShotError::Decode)?;
        let wanted = reader
            .output_buffer_size()
            .ok_or_else(|| ShotError::Format("no output size".to_owned()))?;
        let mut buffer = vec![0u8; wanted];
        let info = reader.next_frame(&mut buffer).map_err(ShotError::Decode)?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(ShotError::Format(format!(
                "{:?} at {:?}",
                info.color_type, info.bit_depth
            )));
        }
        buffer.truncate(info.buffer_size());
        let expected = usize::try_from(info.width)
            .ok()
            .and_then(|width| {
                usize::try_from(info.height)
                    .ok()
                    .map(|height| (width, height))
            })
            .map_or(usize::MAX, |(width, height)| {
                width.saturating_mul(height).saturating_mul(4)
            });
        if buffer.len() != expected {
            return Err(ShotError::Format(format!(
                "{} bytes for {} by {} pixels",
                buffer.len(),
                info.width,
                info.height
            )));
        }
        Ok(Self {
            width: info.width,
            height: info.height,
            pixels: buffer,
        })
    }
}

/// What reading or writing a [`Shot`] failed with.
#[derive(Debug)]
pub enum ShotError {
    /// The file system's own.
    Io(std::io::Error),
    /// The PNG decoder's own.
    Decode(png::DecodingError),
    /// The PNG encoder's own.
    Encode(png::EncodingError),
    /// The picture is not what a shot is: RGBA8, filled to its size.
    Format(String),
}

impl fmt::Display for ShotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::Decode(error) => write!(f, "decoding a PNG: {error}"),
            Self::Encode(error) => write!(f, "encoding a PNG: {error}"),
            Self::Format(why) => write!(f, "not an RGBA8 picture: {why}"),
        }
    }
}

impl std::error::Error for ShotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Decode(error) => Some(error),
            Self::Encode(error) => Some(error),
            Self::Format(_) => None,
        }
    }
}

/// How a shot drawn now differs from the one kept.
#[derive(Debug, Clone, PartialEq)]
pub enum Apart {
    /// They are not the same size, as width by height in pixels.
    Size {
        /// The kept shot's size.
        kept: (u32, u32),
        /// The shot drawn now.
        now: (u32, u32),
    },
    /// Pixels differ by more than allowed, in levels of 255.
    Levels {
        /// The greatest difference in any channel.
        most: u8,
        /// What was allowed.
        allowed: u8,
        /// How many channels differ by more than allowed.
        over: usize,
        /// The mean difference over every channel.
        mean: f64,
        /// The first pixel over the allowance, from the top left.
        at: (u32, u32),
        /// Its kept channels, red then green then blue then alpha.
        kept: [u8; 4],
        /// Its channels now.
        now: [u8; 4],
    },
}

impl fmt::Display for Apart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { kept, now } => write!(
                f,
                "the kept picture is {}x{}, the one drawn now {}x{}",
                kept.0, kept.1, now.0, now.1
            ),
            Self::Levels {
                most,
                allowed,
                over,
                mean,
                at,
                kept,
                now,
            } => write!(
                f,
                "{most} levels apart at the most, {allowed} allowed; {over} channels over, \
                 mean {mean:.2}; first pixel ({}, {}): kept {kept:?}, now {now:?}",
                at.0, at.1
            ),
        }
    }
}

impl std::error::Error for Apart {}

/// Draws the screen `root` lays out as the software renderer draws it, in a
/// canvas of `canvas` points and pixels at `canvas.scale`.
///
/// # Errors
///
/// [`DrawError`] where a material's value is missing, something of the scene
/// cannot be drawn, or the renderer reports trouble.
pub fn capture<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &Root<S, V, F>,
    fonts: &Fonts,
    canvas: Canvas,
) -> Result<Shot, DrawError> {
    let staged = root.stage().write(fonts, canvas);
    let looks = staged
        .looks
        .iter()
        .map(|theme| look_of(theme))
        .collect::<Result<Vec<_>, _>>()
        .map_err(DrawError::Missing)?;
    let face = |font: prismata_scene::node::FontId| fonts.face(FaceId(font.0));
    let drawing = draw_plain(&staged.scene, &looks, &face, scaled(canvas.scale));
    if drawing.left_out > 0 {
        return Err(DrawError::Left(drawing.left_out));
    }
    let size = Size {
        width: scaled(canvas.width),
        height: scaled(canvas.height),
        scale: scaled(canvas.scale),
    };
    let mut software = Software::default();
    let pixels = software.draw(size, &drawing.paints).to_vec();
    if let Some(trouble) = software.trouble() {
        return Err(DrawError::Trouble(trouble.to_owned()));
    }
    let (width, height) = size.in_pixels();
    Ok(Shot {
        width,
        height,
        pixels,
    })
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a canvas size or scale, for which single precision is plenty"
)]
fn scaled(value: f64) -> f32 {
    value as f32
}

/// Compares `kept` with the shot drawn `now`: every channel must differ by no
/// more than `tolerance` levels of 255.
///
/// # Errors
///
/// [`Apart`] names the size difference, or the greatest difference and where it
/// first goes past the tolerance.
#[allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "pixel indices and levels over a checked buffer"
)]
pub fn compare(kept: &Shot, now: &Shot, tolerance: u8) -> Result<(), Apart> {
    if (kept.width, kept.height) != (now.width, now.height) {
        return Err(Apart::Size {
            kept: (kept.width, kept.height),
            now: (now.width, now.height),
        });
    }
    let mut most = 0u8;
    let mut over = 0usize;
    let mut sum = 0f64;
    let mut total = 0usize;
    let mut first: Option<(u32, u32, [u8; 4], [u8; 4])> = None;
    let (kept_pixels, _) = kept.pixels.as_chunks::<4>();
    let (now_pixels, _) = now.pixels.as_chunks::<4>();
    let rows = kept_pixels.iter().zip(now_pixels.iter());
    for (at, (kept_pixel, now_pixel)) in rows.enumerate() {
        let mut over_here = false;
        for (one, other) in kept_pixel.iter().zip(now_pixel.iter()) {
            let apart = one.abs_diff(*other);
            most = most.max(apart);
            if apart > tolerance {
                over = over.saturating_add(1);
                over_here = true;
            }
            sum += f64::from(apart);
            total = total.saturating_add(1);
        }
        if over_here && first.is_none() {
            let x = at as u32 % kept.width.max(1);
            let y = at as u32 / kept.width.max(1);
            first = Some((x, y, *kept_pixel, *now_pixel));
        }
    }
    if over > 0 {
        let (x, y, kept_pixel, now_pixel) = first.unwrap_or((0, 0, [0; 4], [0; 4]));
        let mean = if total == 0 { 0.0 } else { sum / total as f64 };
        return Err(Apart::Levels {
            most,
            allowed: tolerance,
            over,
            mean,
            at: (x, y),
            kept: kept_pixel,
            now: now_pixel,
        });
    }
    Ok(())
}

/// Whether `PRISMATA_BLESS` is set: kept pictures are rewritten instead of
/// compared.
#[must_use]
pub fn blessing() -> bool {
    std::env::var_os("PRISMATA_BLESS").is_some()
}

/// What checking a shot against its kept PNG failed with.
#[derive(Debug)]
pub enum CheckError {
    /// The kept picture could not be read or written.
    Shot(ShotError),
    /// The shot drawn now differs from the one kept.
    Diff(Apart),
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shot(error) => write!(f, "{error}"),
            Self::Diff(apart) => write!(f, "{apart}"),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shot(error) => Some(error),
            Self::Diff(apart) => Some(apart),
        }
    }
}

/// Compares `now` with the PNG kept at `path`, allowing `tolerance` levels of
/// 255, or rewrites that PNG when `PRISMATA_BLESS` is set.
///
/// # Errors
///
/// [`CheckError::Shot`] where the kept PNG cannot be read or written, and
/// [`CheckError::Diff`] where the pictures differ by more than allowed.
pub fn check(path: &Path, now: &Shot, tolerance: u8) -> Result<(), CheckError> {
    check_with(path, now, tolerance, blessing())
}

/// The same as [`check`], with blessing chosen rather than read from the
/// environment.
///
/// # Errors
///
/// [`CheckError::Shot`] where the kept PNG cannot be read or written, and
/// [`CheckError::Diff`] where the pictures differ by more than allowed.
pub fn check_with(path: &Path, now: &Shot, tolerance: u8, bless: bool) -> Result<(), CheckError> {
    if bless {
        return now.write_png(path).map_err(CheckError::Shot);
    }
    let kept = Shot::read_png(path).map_err(CheckError::Shot)?;
    compare(&kept, now, tolerance).map_err(CheckError::Diff)
}
