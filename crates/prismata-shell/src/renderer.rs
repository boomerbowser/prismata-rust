//! The library's own painter: a window's screen, drawn by `prismata-render` on the
//! graphics processor.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prismata_core::preferences::{Mode, Preferences};
use prismata_platform::settings::{Accent, Contrast};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::look::{Look, Missing};
use prismata_render::picture::draw;
use prismata_render::wgpu;
use prismata_text::FaceId;
use prismata_ui::Theme;
use wgpu::{CurrentSurfaceTexture, TextureFormat};

use crate::host::Surface;
use crate::paint::{Painter, Picture};

/// The graphics processor, which an application's windows share.
#[derive(Clone)]
struct Graphics {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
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
}

/// Draws a window with the library's own renderer.
pub struct Renderer {
    on: Option<On>,
    /// The colours of each theme that was drawn lately.
    looks: Vec<(Preferences, Option<Contrast>, Look)>,
    trouble: Option<String>,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("draws", &self.on.is_some())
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
    let had = shared().clone();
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
    let can = surface.get_capabilities(&graphics.adapter);
    let format = FORMATS.into_iter().find(|f| can.formats.contains(f));
    let format = format.ok_or("The window has no format that can be drawn in.")?;
    Ok(On {
        compositor: Compositor::new(&graphics.device, &graphics.queue, format),
        graphics,
        surface,
        format,
        size: None,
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
    Ok(Graphics {
        instance,
        adapter,
        device,
        queue,
    })
}

impl On {
    fn configure(&mut self, (width, height): (u32, u32)) {
        self.size = Some((width, height));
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
        self.surface.configure(&self.graphics.device, &how);
    }

    /// The window's next picture. Nothing where it cannot be seen, or has no more to
    /// give: a window that is seen again is drawn again.
    fn next(&mut self, size: (u32, u32)) -> Option<wgpu::SurfaceTexture> {
        if self.size != Some(size) {
            self.configure(size);
        }
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(next) | CurrentSurfaceTexture::Suboptimal(next) => {
                Some(next)
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.configure(size);
                match self.surface.get_current_texture() {
                    CurrentSurfaceTexture::Success(next)
                    | CurrentSurfaceTexture::Suboptimal(next) => Some(next),
                    _ => None,
                }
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
        let (on, trouble) = match begun(surface) {
            Ok(on) => (Some(on), None),
            Err(why) => (None, Some(why)),
        };
        Self {
            on,
            looks: Vec::new(),
            trouble,
        }
    }

    /// Whether there is something to draw the window with.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.on.is_some()
    }

    /// What the last picture lacks, in words. Nothing where all of it is there.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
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

impl Painter for Renderer {
    fn paint(&mut self, picture: &Picture<'_>) {
        let Some(on) = &mut self.on else {
            return;
        };
        self.trouble = None;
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
        let drawing = draw(&staged.scene, &looks, &face, size.scale);
        on.compositor.draw(size, &drawing.paints);
        self.trouble = on.compositor.trouble().map(str::to_owned);
        if drawing.left_out > 0 {
            self.trouble = Some(format!("{} things cannot be drawn yet", drawing.left_out));
        }
        if let Some(next) = on.next(size.in_pixels()) {
            on.compositor.show(&next.texture);
            on.graphics.queue.present(next);
        }
    }
}
