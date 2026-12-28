//! The library's own painter: a window's screen, drawn by `prismata-render` on the
//! graphics processor, or without one.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use prismata_core::preferences::{Mode, Preferences};
use prismata_platform::settings::{Accent, Contrast};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::look::{Look, Missing};
use prismata_render::picture::{Drawing, draw, draw_plain};
use prismata_render::wgpu;
use prismata_text::FaceId;
use prismata_ui::Theme;
use wgpu::{CurrentSurfaceTexture, TextureFormat};

use crate::host::Surface;
use crate::paint::{Painter, Picture};
#[cfg(all(
    feature = "software",
    any(target_os = "macos", target_os = "linux", windows)
))]
use crate::plain::Plain;

/// The graphics processor, which an application's windows share.
#[derive(Clone)]
struct Graphics {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    health: Arc<Health>,
}

/// What a graphics processor said of itself, from whatever thread it said it on.
#[derive(Debug, Default)]
struct Health {
    /// It is gone, and everything on it.
    lost: AtomicBool,
    /// It has no memory left.
    full: AtomicBool,
    /// What went wrong last.
    said: Mutex<Option<String>>,
}

impl Health {
    fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    fn says(&self, what: String) {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner) = Some(what);
    }

    fn said(&self) -> Option<String> {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.take()
    }
}

/// Listens to a graphics processor. Without this `wgpu` ends the application at the first
/// error that nobody asked about.
fn listen(device: &wgpu::Device) -> Arc<Health> {
    let health = Arc::new(Health::default());
    let hears = Arc::clone(&health);
    device.set_device_lost_callback(move |_, why| {
        hears.says(format!("The graphics processor was lost. {why}"));
        hears.lost.store(true, Ordering::Release);
    });
    let hears = Arc::clone(&health);
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        if matches!(error, wgpu::Error::OutOfMemory { .. }) {
            hears.full.store(true, Ordering::Release);
        }
        // What is asked of one that is gone fails, too, and says less.
        if !hears.is_lost() {
            hears.says(error.to_string());
        }
    }));
    health
}

/// It is there for as long as the application is. Kept by the thread, it would be let go
/// of while that ends, which `wgpu` does not survive.
static SHARED: Mutex<Option<Graphics>> = Mutex::new(None);

fn shared() -> MutexGuard<'static, Option<Graphics>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window that is drawn on.
struct On {
    graphics: Graphics,
    surface: wgpu::Surface<'static>,
    format: TextureFormat,
    compositor: Compositor,
    /// How large its pictures are, in pixels.
    size: Option<(u32, u32)>,
    /// The window could not be made ready, and is not to be asked for a picture.
    refused: bool,
}

/// A window that is drawn without a graphics processor, on a system that has no way for it.
#[cfg(not(all(
    feature = "software",
    any(target_os = "macos", target_os = "linux", windows)
)))]
enum Plain {}

#[cfg(not(all(
    feature = "software",
    any(target_os = "macos", target_os = "linux", windows)
)))]
impl Plain {
    fn new(_: &Surface) -> Result<Self, String> {
        Err("This system has no other way to draw a window.".to_owned())
    }

    fn draw(&mut self, _: Size, _: &Drawing) -> Option<String> {
        match *self {}
    }

    fn empty(&mut self) {
        match *self {}
    }
}

/// Whether a window can be drawn without a graphics processor here.
const PLAIN: bool = cfg!(all(
    feature = "software",
    any(target_os = "macos", target_os = "linux", windows)
));

/// What a window is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The graphics processor.
    Graphics,
    /// The processor: nothing is blurred, and glass is a solid surface. A desktop has this
    /// where there is no graphics processor, or one that the processor only imitates, or
    /// where it was lost and none was found again.
    Processor,
}

/// Draws a window with the library's own renderer.
///
/// Where the graphics processor is lost, as when its driver is updated, everything is made
/// again and the same picture is drawn, in the same call.
pub struct Renderer {
    window: Surface,
    on: Option<On>,
    plain: Option<Plain>,
    again: usize,
    /// The colours of each theme that was drawn lately.
    looks: Vec<(Preferences, Option<Contrast>, Look)>,
    trouble: Option<String>,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("by", &self.by())
            .field("trouble", &self.trouble)
            .finish_non_exhaustive()
    }
}

/// The formats a window may have, the usual one first. They are not those that would turn
/// each colour into linear light: the baseline is blended as it is written (B-6).
const FORMATS: [TextureFormat; 2] = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];

/// How many themes' colours are kept.
const LOOKS: usize = 16;

fn begun(surface: Surface) -> Result<On, String> {
    // Another window may have found a new one already.
    let had = shared().clone().filter(|had| !had.health.is_lost());
    let instance = had.as_ref().map_or_else(
        || {
            let display = Box::new(surface.clone());
            let mut how = wgpu::InstanceDescriptor::new_with_display_handle(display);
            // A driver of Android's television emulator crashes on names (N-7), and a
            // person's application has no use for them.
            how.flags = wgpu::InstanceFlags::DISCARD_HAL_LABELS;
            wgpu::Instance::new(how.with_env())
        },
        |had| had.instance.clone(),
    );
    let surface = instance.create_surface(surface);
    let surface = surface.map_err(|e| e.to_string())?;
    let graphics = match had {
        Some(had) if had.adapter.is_surface_supported(&surface) => had,
        _ => {
            let graphics = found(instance, &surface)?;
            *shared() = Some(graphics.clone());
            graphics
        }
    };
    // The library does the processor's work much sooner than an imitated graphics processor.
    if PLAIN && graphics.adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return Err("The graphics are only imitated.".to_owned());
    }
    let can = surface.get_capabilities(&graphics.adapter);
    let format = FORMATS.into_iter().find(|f| can.formats.contains(f));
    let format = format.ok_or("The window has no format that can be drawn in.")?;
    Ok(On {
        compositor: Compositor::new(&graphics.device, &graphics.queue, format),
        graphics,
        surface,
        format,
        size: None,
        refused: false,
    })
}

fn found(instance: wgpu::Instance, surface: &wgpu::Surface<'_>) -> Result<Graphics, String> {
    let wants = wgpu::RequestAdapterOptions {
        compatible_surface: Some(surface),
        ..Default::default()
    };
    let adapter = pollster::block_on(instance.request_adapter(&wants));
    let adapter = adapter.map_err(|e| e.to_string())?;
    // No more than OpenGL ES 3.0 has, but for how large a picture may be.
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let wants = wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wants)).map_err(|e| e.to_string())?;
    let health = listen(&device);
    Ok(Graphics {
        instance,
        adapter,
        device,
        queue,
        health,
    })
}

impl On {
    /// Makes the window ready for pictures of a size, and says whether it is. `wgpu` ends
    /// the application where one that is not is asked for a picture.
    fn configure(&mut self, (width, height): (u32, u32)) -> bool {
        let how = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.format,
            color_space: wgpu::SurfaceColorSpace::default(),
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
        };
        let device = &self.graphics.device;
        let listens = device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(device, &how);
        let refused = pollster::block_on(listens.pop());
        if let Some(why) = &refused {
            self.graphics.health.says(why.to_string());
        }
        self.refused = refused.is_some() || self.graphics.health.is_lost();
        self.size = (!self.refused).then_some((width, height));
        !self.refused
    }

    /// It can draw nothing more on this window, and another may.
    fn is_gone(&self) -> bool {
        self.refused || self.graphics.health.is_lost()
    }

    /// Lets go of the window. What a graphics processor has begun holds on to the window
    /// even when it is lost, and on Windows no other can have it meanwhile.
    fn leave(self) {
        const LONG: std::time::Duration = std::time::Duration::from_secs(1);
        let Self {
            graphics,
            surface,
            compositor,
            ..
        } = self;
        drop(compositor);
        let _ = graphics.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(LONG),
        });
        drop(surface);
        let _ = graphics.device.poll(wgpu::PollType::Poll);
    }

    /// The window's next picture. Nothing where it cannot be seen, or has no more to
    /// give: a window that is seen again is drawn again.
    fn next(&mut self, size: (u32, u32)) -> Option<wgpu::SurfaceTexture> {
        if self.size != Some(size) && !self.configure(size) {
            return None;
        }
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(next) | CurrentSurfaceTexture::Suboptimal(next) => {
                Some(next)
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                if !self.configure(size) {
                    return None;
                }
                match self.surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(next)
                    | CurrentSurfaceTexture::Suboptimal(next) => Some(next),
                    _ => None,
                }
            }
            // Refused. The window is ready and has no picture out, so the graphics processor is
            // gone. It says so itself only once all that it had to do is done.
            CurrentSurfaceTexture::Validation => {
                let health = &self.graphics.health;
                health.says("The graphics processor was lost.".to_owned());
                health.lost.store(true, Ordering::Release);
                None
            }
            _ => None,
        }
    }
}

impl Renderer {
    /// One for a window. Where there is nothing to draw it with, it draws nothing, and
    /// [`trouble`](Self::trouble) says why.
    #[must_use]
    pub fn new(surface: Surface) -> Self {
        let mut this = Self {
            window: surface,
            on: None,
            plain: None,
            again: 0,
            looks: Vec::new(),
            trouble: None,
        };
        match begun(this.window.clone()) {
            Ok(on) => this.on = Some(on),
            Err(why) => this.do_without(&why),
        }
        this
    }

    /// One that has no use for a graphics processor.
    #[must_use]
    pub fn without_graphics(surface: Surface) -> Self {
        let mut this = Self {
            window: surface,
            on: None,
            plain: None,
            again: 0,
            looks: Vec::new(),
            trouble: None,
        };
        this.do_without("");
        this
    }

    /// Draws on the processor from now on. `why` is said where there is no way for that.
    fn do_without(&mut self, why: &str) {
        match Plain::new(&self.window) {
            Ok(plain) => self.plain = Some(plain),
            Err(also) => self.trouble = Some(format!("{why} {also}").trim().to_owned()),
        }
    }

    /// What the window is drawn with. Nothing where there is no way to draw it.
    #[must_use]
    pub fn by(&self) -> Option<By> {
        let graphics = self.on.as_ref().map(|_| By::Graphics);
        graphics.or(self.plain.as_ref().map(|_| By::Processor))
    }

    /// Whether there is something to draw the window with.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.by().is_some()
    }

    /// What the last picture lacks, in words. Nothing where all of it is there.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    /// How often it had to find a graphics processor anew.
    #[must_use]
    pub fn found_again(&self) -> usize {
        self.again
    }

    /// Takes the graphics processor away from every window, as a system does when its driver
    /// is updated. Nothing is told of it before the next picture is drawn. A test does this,
    /// to see that nothing comes of it.
    pub fn lose(&self) {
        if let Some(on) = &self.on {
            on.graphics.device.destroy();
        }
    }
}

/// The colours of a theme, for a painter of an application's own that draws with
/// `prismata-render`. They are worth keeping: core works them all out again.
///
/// # Errors
///
/// [`Missing`] names what core does not have, which is nothing with the core that this is
/// built with.
pub fn look_of(theme: &Theme) -> Result<Look, Missing> {
    let used = theme.used();
    // Where the system gave no answer it is light.
    let look = Look::new(used, used.mode == Mode::Dark)?;
    Ok(match theme.contrast() {
        Some(contrast) => look.in_contrast(ink(contrast.canvas), ink(contrast.text)),
        None => look,
    })
}

/// The same. Those that were made lately are kept.
fn look(
    looks: &mut Vec<(Preferences, Option<Contrast>, Look)>,
    theme: &Theme,
) -> Result<Look, String> {
    let (used, contrast) = (theme.used(), theme.contrast());
    if let Some((.., look)) = looks.iter().find(|(p, c, _)| *c == contrast && p == used) {
        return Ok(look.clone());
    }
    let look = look_of(theme).map_err(|e| e.to_string())?;
    if looks.len() >= LOOKS {
        looks.remove(0);
    }
    looks.push((used.clone(), contrast, look.clone()));
    Ok(look)
}

fn ink(colour: Accent) -> [f32; 4] {
    [
        single(colour.red),
        single(colour.green),
        single(colour.blue),
        1.0,
    ]
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a window's size or a colour, for which single precision is plenty"
)]
fn single(value: f64) -> f32 {
    value as f32
}

/// How often a picture is begun again before it is given up.
const TRIES: usize = 3;

impl On {
    /// Draws a picture and puts it on the window. Gives what it lacks.
    fn draw(&mut self, size: Size, drawing: &Drawing) -> Option<String> {
        if self.graphics.health.full.swap(false, Ordering::AcqRel) {
            self.compositor.empty();
        }
        self.compositor.draw(size, &drawing.paints);
        let lacks = self.compositor.trouble().map(str::to_owned);
        if let Some(next) = self.next(size.in_pixels()) {
            self.compositor.show(&next.texture);
            self.graphics.queue.present(next);
        }
        // It says that it is gone when it is asked, and not by itself. Nothing is waited for.
        let _ = self.graphics.device.poll(wgpu::PollType::Poll);
        self.graphics.health.said().or(lacks)
    }
}

impl Painter for Renderer {
    fn paint(&mut self, picture: &Picture<'_>) {
        if !self.draws() {
            return;
        }
        let staged = picture.write();
        let looks = staged.looks.iter();
        let looks: Result<Vec<_>, _> = looks.map(|t| look(&mut self.looks, t)).collect();
        let looks = match looks {
            Ok(looks) => looks,
            Err(why) => {
                self.trouble = Some(why);
                return;
            }
        };
        let size = Size {
            width: single(picture.width),
            height: single(picture.height),
            scale: single(picture.scale),
        };
        let face = |font: prismata_scene::node::FontId| picture.fonts.face(FaceId(font.0));
        if self.on.is_some() {
            let drawing = draw(&staged.scene, &looks, &face, size.scale);
            self.on_graphics(size, &drawing);
        }
        if let Some(plain) = &mut self.plain {
            let drawing = draw_plain(&staged.scene, &looks, &face, size.scale);
            self.trouble = plain.draw(size, &drawing).or_else(|| left(&drawing));
        }
    }

    fn spare_memory(&mut self) {
        if let Some(on) = &mut self.on {
            on.compositor.empty();
        }
        if let Some(plain) = &mut self.plain {
            plain.empty();
        }
    }
}

/// What of a scene there is no way to draw.
fn left(drawing: &Drawing) -> Option<String> {
    let left = drawing.left_out;
    (left > 0).then(|| format!("{left} things cannot be drawn yet"))
}

impl Renderer {
    /// Draws a picture on the graphics processor, and on another where that is lost. Where
    /// none is found it is given up for good.
    fn on_graphics(&mut self, size: Size, drawing: &Drawing) {
        let mut why = String::new();
        for _ in 0..=TRIES {
            if let Some(on) = &mut self.on {
                if !on.is_gone() {
                    self.trouble = on.draw(size, drawing).or_else(|| left(drawing));
                }
                if !on.is_gone() {
                    return;
                }
            }
            // The window's surface was of the one that is gone, and a window has one at a
            // time.
            if let Some(on) = self.on.take() {
                on.leave();
            }
            match begun(self.window.clone()) {
                Ok(on) => {
                    self.on = Some(on);
                    self.again = self.again.saturating_add(1);
                }
                Err(says) => why = says,
            }
        }
        if let Some(on) = self.on.take() {
            on.leave();
        }
        self.do_without(&why);
    }
}
