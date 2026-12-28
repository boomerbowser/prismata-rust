//! Draws a picture (design 02 §3, §4.2): one pass over the picture, broken wherever a
//! glass plate needs what is beneath it.
//!
//! A pane blurs only the pixels under itself and repeats its own edge outward, as the
//! baseline's glass does (S-04 §3). They are reduced first, until the blur is 6 to 12
//! pixels wide. A group is painted, finished, on a copy of what is beneath it, and the
//! copy is laid back at the group's opacity. Words and icons are drawn before all of it, each
//! layer on a picture of its own, and laid between the plates.
#![allow(
    clippy::default_trait_access,
    reason = "a descriptor of wgpu's names each of its own parts already"
)]

pub(crate) mod digest;
mod pipelines;
mod shades;
mod uniforms;

use std::collections::{HashMap, HashSet, VecDeque};

use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, Extent3d, LoadOp,
    Queue, RenderPass, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureView,
};

use crate::content::{Area, Content, ContentRasterizer, Drawn, Graphics};
use crate::grain::Grain;
use crate::plate::{Paint, Plate, Rect};
use crate::shade::Shade;
use digest::{Digest, Under};
use pipelines::Pipelines;
use shades::{Has, Shades};
use uniforms::{Canvas, Four, Numbers, PLACES};

/// Four numbers of four bytes for each place.
const BYTES: u64 = PLACES as u64 * 16;

/// How large a picture is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// How wide it is, in points.
    pub width: f32,
    /// How tall it is, in points.
    pub height: f32,
    /// How many pixels there are to a point.
    pub scale: f32,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a picture's side in pixels: finite, at least 1 and small"
)]
fn pixels(points: f32) -> u32 {
    points.max(1.0) as u32
}

#[allow(clippy::cast_precision_loss, reason = "a picture's side in pixels")]
fn points(pixels: u32) -> f32 {
    pixels as f32
}

impl Size {
    /// In whole pixels.
    #[must_use]
    pub fn in_pixels(self) -> (u32, u32) {
        let side = |long: f32| pixels((long * self.scale).round());
        (side(self.width), side(self.height))
    }

    pub(crate) fn all(self) -> Rect {
        Rect::new(0.0, 0.0, self.width, self.height)
    }
}

/// The two pictures that a frame is painted on: the frame itself, and the copy that a
/// group is finished on.
struct Pictures {
    size: (u32, u32),
    frame: Texture,
    /// One for each group inside a group.
    copies: Vec<Texture>,
}

/// What draws words and icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Letters {
    /// The graphics processor, but for letters that are pictures, such as emoji.
    Graphics,
    /// The processor, which is faster where the graphics are only imitated.
    #[cfg(feature = "software")]
    Software,
}

/// What a picture was drawn for that was not kept from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Made {
    /// Plates whose outer shadows were worked out, for the picture or to be kept.
    pub shadows: usize,
    /// Panes of glass whose blur was worked out.
    pub blurs: usize,
    /// Layers of words and icons that were drawn.
    pub words: usize,
}

/// A layer of words and icons that is drawn already, and where it goes.
type Layer = Option<Laid>;

#[derive(Clone)]
struct Laid {
    drawn: Texture,
    area: Area,
    /// What it depends on.
    what: u64,
}

/// A picture that is kept while what it shows stays as it is.
struct Kept {
    texture: Texture,
    /// The last frame that it was in.
    last: u64,
}

/// The pictures of one kind that are kept, by what they depend on.
type Keeps = HashMap<u64, Kept>;

fn bytes(textures: &Keeps) -> u64 {
    let of = |t: &Texture| u64::from(t.width()).saturating_mul(u64::from(t.height()));
    let all = textures.values().map(|kept| of(&kept.texture));
    all.sum::<u64>().saturating_mul(4)
}

/// Draws on a picture of its own, which can then be shown or read.
pub struct Compositor {
    device: Device,
    queue: Queue,
    format: TextureFormat,
    pipelines: Pipelines,
    grain: f32,
    grained: TextureView,
    nothing: TextureView,
    pictures: Option<Pictures>,
    /// Pictures for the blurs, by their size. A pane's are free again once it is painted.
    blurs: HashMap<(u32, u32), Vec<Texture>>,
    /// Which of their sizes this frame asked for.
    asked: HashSet<(u32, u32)>,
    shades: Shades,
    /// The panes whose blur is kept, and those that were met in this frame and the last.
    /// A blur that stays as it is for two frames is kept from the second. While what is
    /// beneath moves, none is, and all panes have one set of textures between them.
    behind: Keeps,
    met: [HashSet<u64>; 2],
    words: Keeps,
    frame: u64,
    made: Made,
    letters: Letters,
    /// Each is made when its first word is drawn.
    rasterizers: HashMap<Letters, Box<dyn ContentRasterizer>>,
    trouble: Option<String>,
}

impl std::fmt::Debug for Compositor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compositor")
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

/// What a frame is written with: the encoder, and the numbers for every pass.
struct Writing<'a> {
    encoder: &'a mut CommandEncoder,
    numbers: Vec<u8>,
    buffer: &'a Buffer,
    size: Size,
    /// The words and icons, in the order that they are met.
    layers: VecDeque<Layer>,
}

impl Writing<'_> {
    /// Puts numbers where a pass will read them, and says where that is.
    fn put(&mut self, bytes: impl Iterator<Item = u8>) -> u32 {
        let at = self.numbers.len();
        self.numbers.extend(bytes);
        let whole = usize::try_from(BYTES).unwrap_or(usize::MAX);
        self.numbers.resize(at.saturating_add(whole), 0);
        u32::try_from(at).unwrap_or(0)
    }
}

/// How many passes a picture needs numbers for, at the most.
fn passes(of: &[Paint]) -> u64 {
    of.iter()
        .map(|paint| match paint {
            Paint::Plate(plate) if plate.glass.is_some() => 5,
            Paint::Plate(_) => 2,
            Paint::Content(_) => 1,
            Paint::Group { of, .. } => passes(of).saturating_add(1),
        })
        .sum()
}

impl Compositor {
    /// One for a device, whose pictures have this format. It asks of the device what
    /// OpenGL ES 3.0 has, and no more.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        let grain = Grain::new();
        let side = grain.side();
        let upload = |side: u32, data: &[u8]| {
            pipelines::upload(device, queue, side, data).create_view(&Default::default())
        };
        Self {
            pipelines: Pipelines::new(device, format, BYTES),
            grained: upload(side, grain.pixels()),
            nothing: upload(1, &[0; 4]),
            grain: points(side),
            device: device.clone(),
            queue: queue.clone(),
            format,
            pictures: None,
            blurs: HashMap::new(),
            asked: HashSet::new(),
            shades: Shades::default(),
            behind: HashMap::new(),
            met: Default::default(),
            words: HashMap::new(),
            frame: 0,
            made: Made::default(),
            letters: usual(device),
            rasterizers: HashMap::new(),
            trouble: None,
        }
    }

    /// Has words and icons drawn by this, and not by what suits the device.
    #[must_use]
    pub fn with_letters(mut self, letters: Letters) -> Self {
        self.letters = letters;
        self
    }

    /// What the last picture lacks, in words: letters or icons that could not be drawn.
    /// Nothing where all of it is there.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    /// What the last picture was drawn for that could not be kept.
    #[must_use]
    pub fn made(&self) -> Made {
        self.made
    }

    /// How much is kept for the next picture besides what every picture needs, in bytes.
    #[must_use]
    pub fn keeps(&self) -> u64 {
        let kept = [self.shades.bytes(), bytes(&self.behind), bytes(&self.words)];
        kept.into_iter().sum()
    }

    fn texture(&self, (width, height): (u32, u32), usage: TextureUsages) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | usage,
            view_formats: &[],
        })
    }

    /// Draws `paints` from the first to the last. The picture is the compositor's own,
    /// and stays until the next one is drawn.
    pub fn draw(&mut self, size: Size, paints: &[Paint]) -> &Texture {
        let of = size.in_pixels();
        self.trouble = None;
        self.made = Made::default();
        self.begin();
        let mut layers = VecDeque::new();
        self.write(paints, size, &mut layers);
        let copied = TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
        let mut pictures = match self.pictures.take() {
            Some(pictures) if pictures.size == of => pictures,
            _ => Pictures {
                size: of,
                frame: self.texture(of, copied),
                copies: Vec::new(),
            },
        };
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some("prismata plates"),
            size: passes(paints).max(1).saturating_mul(BYTES),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut writing = Writing {
            encoder: &mut encoder,
            numbers: Vec::new(),
            buffer: &buffer,
            size,
            layers,
        };
        let frame = pictures.frame.clone();
        drop(begin(
            writing.encoder,
            &frame.create_view(&Default::default()),
            LoadOp::Clear(wgpu::Color::TRANSPARENT),
        ));
        let mut under = Vec::new();
        self.paint(
            &mut writing,
            &frame,
            &mut pictures.copies,
            &mut under,
            0,
            paints,
        );
        self.queue.write_buffer(&buffer, 0, &writing.numbers);
        self.queue.submit([encoder.finish()]);
        self.end();
        &self.pictures.insert(pictures).frame
    }

    fn begin(&mut self) {
        self.frame = self.frame.saturating_add(1);
        self.shades.begin();
        self.asked.clear();
        self.met.swap(0, 1);
        if let Some(now) = self.met.first_mut() {
            now.clear();
        }
    }

    /// Lets go of what this frame had no use for.
    fn end(&mut self) {
        let now = self.frame;
        self.behind.retain(|_, kept| kept.last == now);
        self.words.retain(|_, kept| kept.last == now);
        self.blurs.retain(|size, _| self.asked.contains(size));
    }

    /// Puts the last picture on a window's texture, which has the compositor's format. A
    /// texture of another size shows as much of it as there is room for.
    pub fn show(&self, onto: &Texture) {
        let Some(pictures) = &self.pictures else {
            return;
        };
        let (width, height) = pictures.size;
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: &floats(&[
                    [0.0; 4],
                    [0.0; 4],
                    [points(width), points(height), 0.0, 0.0],
                    [0.0; 4],
                ])
                .chain(std::iter::repeat(0))
                .take(usize::try_from(BYTES).unwrap_or(0))
                .collect::<Vec<u8>>(),
                usage: BufferUsages::UNIFORM,
            });
        let bind = self.pipelines.picture_group(
            &self.device,
            &buffer,
            &pictures.frame.create_view(&Default::default()),
        );
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let view = onto.create_view(&Default::default());
        let clear = LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut pass = begin(&mut encoder, &view, clear);
        pass.set_pipeline(&self.pipelines.words);
        pass.set_bind_group(0, &bind, &[0]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.queue.submit([encoder.finish()]);
    }

    /// Lets go of every picture it keeps, as when the system asks for memory.
    pub fn empty(&mut self) {
        self.pictures = None;
        self.blurs.clear();
        self.shades.empty();
        self.behind.clear();
        self.met = Default::default();
        self.words.clear();
        for rasterizer in self.rasterizers.values_mut() {
            rasterizer.empty();
        }
    }

    /// Draws the words and icons of every layer that will be seen, before the plates.
    fn write(&mut self, paints: &[Paint], size: Size, layers: &mut VecDeque<Layer>) {
        for paint in paints {
            match paint {
                Paint::Content(content) => layers.push_back(self.layer(content, size)),
                Paint::Group { opacity, of } if *opacity > 0.0 => self.write(of, size, layers),
                Paint::Plate(_) | Paint::Group { .. } => {}
            }
        }
    }

    fn layer(&mut self, content: &Content, size: Size) -> Layer {
        let seen = content.bounds(size.scale).within(size.all());
        let (x, y, width, height) = cut(seen, size.scale, size.in_pixels())?;
        let area = Area {
            x,
            y,
            width: u16::try_from(width).ok()?,
            height: u16::try_from(height).ok()?,
        };
        let what = digest::content(content, area, size.scale);
        if let Some(kept) = self.words.get_mut(&what) {
            kept.last = self.frame;
            let drawn = kept.texture.clone();
            return Some(Laid { drawn, area, what });
        }
        self.made.words = self.made.words.saturating_add(1);
        let by = self.letters;
        #[cfg(feature = "software")]
        let by = if content.has_pictures() {
            Letters::Software
        } else {
            by
        };
        let made = self.rasterize(by, content, area, size.scale);
        #[cfg(feature = "software")]
        let made = if made.0.is_none() && by == Letters::Graphics {
            self.rasterize(Letters::Software, content, area, size.scale)
        } else {
            made
        };
        let (drawn, trouble) = made;
        let Some(drawn) = drawn else {
            self.trouble = trouble;
            return None;
        };
        if trouble.is_some() {
            // It is tried again in the next frame, and said again.
            self.trouble = trouble;
        } else {
            let (texture, last) = (drawn.clone(), self.frame);
            self.words.insert(what, Kept { texture, last });
        }
        Some(Laid { drawn, area, what })
    }

    fn rasterize(&mut self, by: Letters, content: &Content, area: Area, scale: f32) -> Drawn {
        let (device, queue, format) = (&self.device, &self.queue, self.format);
        let rasterizer = self.rasterizers.entry(by).or_insert_with(|| match by {
            Letters::Graphics => Box::new(Graphics::new(device, queue, format)),
            #[cfg(feature = "software")]
            Letters::Software => Box::new(crate::content::Software::new(device, queue)),
        });
        rasterizer.draw(content, area, scale)
    }

    /// Lays a layer of words and icons where it goes.
    fn lay_content(
        &self,
        writing: &mut Writing<'_>,
        view: &TextureView,
        pass: &mut Option<RenderPass<'static>>,
        Laid { drawn, area, .. }: &Laid,
    ) {
        let (width, height) = (area.width.into(), area.height.into());
        let at = writing.put(floats(&[
            [points(area.x), points(area.y), 0.0, 0.0],
            [0.0; 4],
            [points(width), points(height), 0.0, 0.0],
        ]));
        let bind = self.pipelines.picture_group(
            &self.device,
            writing.buffer,
            &drawn.create_view(&Default::default()),
        );
        let on = pass.get_or_insert_with(|| begin(writing.encoder, view, LoadOp::Load));
        on.set_pipeline(&self.pipelines.words);
        on.set_bind_group(0, &bind, &[at]);
        on.set_scissor_rect(area.x, area.y, width, height);
        on.draw(0..3, 0..1);
        let (all_across, all_down) = writing.size.in_pixels();
        on.set_scissor_rect(0, 0, all_across, all_down);
    }

    /// Paints on `to`. `deep` is how many groups this is inside, and `under` what is painted
    /// there already.
    fn paint(
        &mut self,
        writing: &mut Writing<'_>,
        to: &Texture,
        copies: &mut Vec<Texture>,
        under: &mut Vec<Under>,
        deep: usize,
        paints: &[Paint],
    ) {
        let view = to.create_view(&Default::default());
        let mut pass: Option<RenderPass<'static>> = None;
        for paint in paints {
            match paint {
                Paint::Plate(plate) => {
                    let shade = self.shade(writing, &mut pass, plate);
                    let lies = shade.as_ref().map(|(_, lies)| *lies);
                    let mut numbers = Numbers::of(plate, self.canvas(writing.size), lies);
                    let blurred = plate.glass.map(|glass| {
                        self.blur(
                            writing,
                            (to, under),
                            &mut pass,
                            (plate, glass.sigma),
                            &mut numbers,
                        )
                    });
                    let mut what = Digest::default();
                    what.floats(&numbers.what().collect::<Vec<_>>());
                    what.number(blurred.as_ref().map_or(0, |blurred| blurred.what));
                    under.push(Under {
                        covers: paint.bounds(writing.size.scale),
                        what: what.done(),
                    });
                    let at = writing.put(numbers.bytes());
                    let behind = blurred
                        .as_ref()
                        .map_or(&self.nothing, |blurred| &blurred.view);
                    let bind = self.pipelines.plate_group(
                        &self.device,
                        writing.buffer,
                        behind,
                        &self.grained,
                        shade.as_ref().map_or(&self.nothing, |(view, _)| view),
                    );
                    let on =
                        pass.get_or_insert_with(|| begin(writing.encoder, &view, LoadOp::Load));
                    self.lay_plate(on, &bind, at, numbers.split);
                    if let Some(blurred) = blurred {
                        for texture in blurred.free {
                            let size = (texture.width(), texture.height());
                            self.blurs.entry(size).or_default().push(texture);
                        }
                    }
                }
                Paint::Content(_) => {
                    if let Some(layer) = writing.layers.pop_front().flatten() {
                        self.lay_content(writing, &view, &mut pass, &layer);
                        let mut what = Digest::default();
                        what.number(layer.what);
                        what.number(layer.area.x.into());
                        what.number(layer.area.y.into());
                        under.push(Under {
                            covers: paint.bounds(writing.size.scale),
                            what: what.done(),
                        });
                    }
                }
                Paint::Group { opacity, of } if *opacity >= 1.0 => {
                    pass = None;
                    self.paint(writing, to, copies, under, deep, of);
                }
                Paint::Group { opacity, of } if *opacity > 0.0 => {
                    pass = None;
                    self.group(
                        writing,
                        to,
                        copies,
                        under,
                        deep,
                        (*opacity, paint.bounds(writing.size.scale), of),
                    );
                }
                Paint::Group { .. } => {}
            }
        }
    }

    /// The picture of a plate's outer shadows, where there is one, and where it lies. It is
    /// drawn first if it is wanted.
    fn shade(
        &mut self,
        writing: &mut Writing<'_>,
        pass: &mut Option<RenderPass<'static>>,
        plate: &Plate,
    ) -> Option<(TextureView, Four)> {
        let shade = Shade::of(plate, writing.size.scale)?;
        let lies = shade.lies;
        match self.shades.find(&shade) {
            Has::Kept(view) => return Some((view, lies)),
            Has::Not => {
                self.made.shadows = self.made.shadows.saturating_add(1);
                return None;
            }
            Has::Wanted => {}
        }
        self.made.shadows = self.made.shadows.saturating_add(1);
        *pass = None;
        let scale = writing.size.scale;
        let (width, height) = shade.size;
        let own = Size {
            width: points(width) / scale,
            height: points(height) / scale,
            scale,
        };
        let numbers = Numbers::of(&shade.plate, self.canvas(own), None);
        let at = writing.put(numbers.bytes());
        let texture = self.texture(shade.size, TextureUsages::empty());
        let view = texture.create_view(&Default::default());
        let bind = self.pipelines.plate_group(
            &self.device,
            writing.buffer,
            &self.nothing,
            &self.grained,
            &self.nothing,
        );
        let clear = LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut on = begin(writing.encoder, &view, clear);
        on.set_pipeline(&self.pipelines.shade);
        on.set_bind_group(0, &bind, &[at]);
        on.draw(0..4, 0..1);
        drop(on);
        self.shades.keep(shade, view.clone());
        Some((view, lies))
    }

    fn canvas(&self, size: Size) -> Canvas {
        Canvas {
            width: size.width,
            height: size.height,
            scale: size.scale,
            grain: self.grain,
        }
    }

    fn lay_plate(&self, on: &mut RenderPass<'_>, bind: &BindGroup, at: u32, split: bool) {
        on.set_bind_group(0, bind, &[at]);
        if split {
            on.set_pipeline(&self.pipelines.ring);
            on.draw(0..10, 0..1);
            on.set_pipeline(&self.pipelines.middle);
        } else {
            on.set_pipeline(&self.pipelines.plate);
        }
        on.draw(0..4, 0..1);
    }

    fn group(
        &mut self,
        writing: &mut Writing<'_>,
        to: &Texture,
        copies: &mut Vec<Texture>,
        under: &mut Vec<Under>,
        deep: usize,
        (opacity, bounds, of): (f32, Rect, &[Paint]),
    ) {
        let whole = (to.width(), to.height());
        if copies.len() <= deep {
            let both_ways = TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
            copies.push(self.texture(whole, both_ways));
        }
        let Some(copy) = copies.get(deep).cloned() else {
            return;
        };
        writing.encoder.copy_texture_to_texture(
            to.as_image_copy(),
            copy.as_image_copy(),
            to.size(),
        );
        let before = under.len();
        let deeper = deep.saturating_add(1);
        self.paint(writing, &copy, copies, under, deeper, of);
        // Outside the group it is one picture.
        let mut what = Digest::default();
        what.floats(&[opacity]);
        for inside in under.drain(before..) {
            what.number(inside.what);
        }
        under.push(Under {
            covers: bounds,
            what: what.done(),
        });
        let seen = bounds.within(writing.size.all());
        let Some(cut) = cut(seen, writing.size.scale, whole) else {
            return;
        };
        let size = [points(whole.0), points(whole.1)];
        let [width, height] = size;
        let at = writing.put(floats(&[
            [0.0; 4],
            [0.0, 0.0, opacity, 1.0],
            [width, height, 0.0, 0.0],
        ]));
        let bind = self.pipelines.picture_group(
            &self.device,
            writing.buffer,
            &copy.create_view(&Default::default()),
        );
        let view = to.create_view(&Default::default());
        let mut pass = begin(writing.encoder, &view, LoadOp::Load);
        pass.set_pipeline(&self.pipelines.lay);
        pass.set_bind_group(0, &bind, &[at]);
        let (x, y, width, height) = cut;
        pass.set_scissor_rect(x, y, width, height);
        pass.draw(0..3, 0..1);
    }

    /// Blurs what is under a plate, unless that is kept.
    fn blur(
        &mut self,
        writing: &mut Writing<'_>,
        (from, beneath): (&Texture, &[Under]),
        pass: &mut Option<RenderPass<'static>>,
        (plate, sigma): (&Plate, f32),
        numbers: &mut Numbers,
    ) -> Blurred {
        let scale = writing.size.scale;
        let sigma = sigma * scale;
        let Rect {
            x,
            y,
            width,
            height,
        } = plate.rect;
        // Whole pixels, and only those that the picture has.
        let whole = Rect::new(0.0, 0.0, points(from.width()), points(from.height()));
        let edge = |at: f32| (at * scale).round();
        let (left, top) = (edge(x), edge(y));
        let under = Rect::new(left, top, edge(x + width) - left, edge(y + height) - top);
        let under = under.within(whole);
        let factor = (sigma / REDUCED_TO).log2().floor().max(0.0).exp2();
        // The box and the bilinear read widen the result, and the Gaussian after them
        // gives that back.
        let widened = if factor > 1.0 { WIDENED } else { 0.0 };
        let small = (sigma * sigma / (factor * factor) - widened)
            .max(f32::EPSILON)
            .sqrt();
        let reduced = |side: f32| (side / factor).ceil().max(1.0) + 2.0 * AROUND;
        let (w, h) = (reduced(under.width), reduced(under.height));
        // Sizes in steps, so that a pane that grows takes the same textures again.
        let stepped = |side: f32| pixels(side).next_multiple_of(STEP);
        let size = (stepped(w), stepped(h));
        let (across, down) = (points(size.0), points(size.1));
        let back = factor / scale;
        numbers.behind([
            under.x / scale - AROUND * back,
            under.y / scale - AROUND * back,
            across * back,
            down * back,
        ]);
        let what = seen(beneath, under, [whole.width, whole.height, scale, sigma]);
        if let Some(kept) = self.behind.get_mut(&what) {
            kept.last = self.frame;
            return Blurred {
                view: kept.texture.create_view(&Default::default()),
                free: Vec::new(),
                what,
            };
        }
        self.made.blurs = self.made.blurs.saturating_add(1);
        let [now, last] = &mut self.met;
        now.insert(what);
        let stays = last.contains(&what);
        // What is beneath has to be finished before it is read.
        *pass = None;
        self.asked.insert(size);
        let mut used: Vec<Texture> = Vec::new();
        for _ in 0..3 {
            let free = self.blurs.get_mut(&size).and_then(Vec::pop);
            used.push(free.unwrap_or_else(|| self.texture(size, TextureUsages::empty())));
        }
        let views: Vec<TextureView> = std::iter::once(from)
            .chain(&used)
            .map(|texture| texture.create_view(&Default::default()))
            .collect();
        let own = [0.0, 0.0, w, h];
        let under_it = [under.x, under.y, under.width, under.height];
        let reads = (GAUSSIAN_IS * small).ceil();
        let steps: [(Four, [f32; 2], [f32; 2]); 3] = [
            (under_it, [0.0, 0.0], [whole.width, whole.height]),
            (own, [1.0, 0.0], [across, down]),
            (own, [0.0, 1.0], [across, down]),
        ];
        for (nth, (part, [dx, dy], [sw, sh])) in steps.into_iter().enumerate() {
            let (Some(read), Some(write)) = (views.get(nth), views.get(nth.saturating_add(1)))
            else {
                continue;
            };
            let at = writing.put(floats(&[
                part,
                [dx, dy, small, factor],
                [sw, sh, reads, AROUND],
            ]));
            let bind = self
                .pipelines
                .picture_group(&self.device, writing.buffer, read);
            let mut pass = begin(
                writing.encoder,
                write,
                LoadOp::Clear(wgpu::Color::TRANSPARENT),
            );
            pass.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
            pass.set_pipeline(if nth == 0 {
                &self.pipelines.reduce
            } else {
                &self.pipelines.line
            });
            pass.set_bind_group(0, &bind, &[at]);
            pass.draw(0..3, 0..1);
        }
        let last = views.into_iter().next_back();
        if stays && let Some(texture) = used.pop() {
            let last = self.frame;
            self.behind.insert(what, Kept { texture, last });
        }
        Blurred {
            view: last.unwrap_or_else(|| self.nothing.clone()),
            free: used,
            what,
        }
    }
}

/// What a pane's blur depends on: where the pane is, in pixels, and all that can be seen
/// there. `how` is the size of the picture, its scale and the blur's own sigma.
fn seen(beneath: &[Under], pane: Rect, how: [f32; 4]) -> u64 {
    let [.., scale, _] = how;
    let mut what = Digest::default();
    what.floats(&[pane.x, pane.y, pane.width, pane.height]);
    what.floats(&how);
    for thing in beneath {
        let covers = thing.covers;
        let covers = Rect::new(
            covers.x * scale,
            covers.y * scale,
            covers.width * scale,
            covers.height * scale,
        );
        let there = covers.grown(1.0).within(pane);
        if there.width > 0.0 && there.height > 0.0 {
            what.number(thing.what);
        }
    }
    what.done()
}

/// What is behind a pane, blurred.
struct Blurred {
    view: TextureView,
    /// The textures that are free again once the pane is painted.
    free: Vec<Texture>,
    /// What it depends on.
    what: u64,
}

/// Where the graphics are imitated by the processor, Vello's own way of using the processor
/// is hundreds of times as fast (S-05 §4).
#[cfg_attr(
    not(feature = "software"),
    allow(
        unused_variables,
        clippy::missing_const_for_fn,
        reason = "there is one way"
    )
)]
fn usual(device: &Device) -> Letters {
    #[cfg(feature = "software")]
    if device.adapter_info().device_type == wgpu::DeviceType::Cpu {
        return Letters::Software;
    }
    Letters::Graphics
}

/// A blur is reduced until its sigma is this many pixels, or up to twice as many (S-04 §3).
const REDUCED_TO: f32 = 6.0; // lint-tokens: allow(the resolution that a blur is worked out at, within 0.27 of a level)
/// What the reduction adds to the variance: 1/12 for the box, and 1/6 for the bilinear read.
const WIDENED: f32 = 0.25; // lint-tokens: allow(1/12 + 1/6 of a pixel's area)
/// A blur reads this many sigmas to each side.
const GAUSSIAN_IS: f32 = 3.0; // lint-tokens: allow(how much of a Gaussian is read)
/// How many reduced pixels there are around a pane's own.
const AROUND: f32 = 1.0;
/// The steps that a blur's textures grow in, in pixels.
const STEP: u32 = 32;

fn floats(all: &[Four]) -> impl Iterator<Item = u8> + '_ {
    all.iter().flatten().flat_map(|n| n.to_le_bytes())
}

/// The pixels that a rectangle covers, or nothing where it covers none.
pub(crate) fn cut(rect: Rect, scale: f32, (w, h): (u32, u32)) -> Option<(u32, u32, u32, u32)> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let from = |at: f32, most: u32| {
        pixels((at * scale).floor() + 1.0)
            .saturating_sub(1)
            .min(most)
    };
    let to = |at: f32, most: u32| pixels((at * scale).ceil()).min(most);
    let (x, y) = (from(rect.x, w), from(rect.y, h));
    let (right, foot) = (to(rect.x + rect.width, w), to(rect.y + rect.height, h));
    let (width, height) = (right.checked_sub(x)?, foot.checked_sub(y)?);
    (width > 0 && height > 0).then_some((x, y, width, height))
}

fn begin(
    encoder: &mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<wgpu::Color>,
) -> RenderPass<'static> {
    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.forget_lifetime()
}
