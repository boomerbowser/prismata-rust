//! S-05's runner: draws the scenes through one candidate on one backend and
//! appends what it measured to `results.tsv`.
//!
//! ```text
//! s05-run <task> <candidate> <backend> [<out dir>]
//!   task       smoke | blend | glyphs | frame
//!   candidate  vello | gpu | cpu | cpu-mt | skia
//!   backend    metal | vulkan | gl | dx12 | warp | none
//! ```
//!
//! `gpu` is Vello GPU (0.4, the renamed `vello_hybrid`); `cpu` is Vello CPU
//! on one thread and `cpu-mt` on several. The CPU candidates and Skia take a
//! GPU backend only to time the upload of their pixels into a wgpu texture,
//! which is what reaching the compositor costs them. Fonts come from
//! `$S05_FONTS` (default `target/s05/fonts`).

mod gpu;
#[cfg(feature = "skia")]
mod skia_adapter;
/// Skia has no part in a build without it, as on Android: every answer is "no".
#[cfg(not(feature = "skia"))]
mod skia_adapter {
    use s05_scene::{Built, Fonts, Rgba};
    pub struct Assets;
    impl Assets {
        pub fn new(_: &Fonts, _: &Built) -> Self {
            Self
        }
    }
    pub fn surface(_: u32, _: u32) -> Option<()> {
        None
    }
    pub fn draw(_: &Built, _: &Assets, (): &mut ()) {}
    pub fn pixels((): &mut ()) -> Rgba {
        unreachable!("no surface was made")
    }
}
mod sparse;
mod vello_adapter;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpu::{Backend, Gpu};
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{Node, Outline, Shape};
use prismata_scene::paint::{Color, LinearGradient, Paint, Stop};
use s05_scene::{
    Built, Fonts, Rgba, SCALES, Script, Shaper, compare, glyph_sheet, reference, reference_scene,
    walk,
};

/// Times of one frame.
#[derive(Debug, Clone, Copy, Default)]
struct Timing {
    /// Building the renderer's scene from ours (CPU).
    encode: Duration,
    /// Rasterising: for a GPU candidate, from submission until the queue is
    /// idle; for a CPU candidate, the raster itself.
    render: Duration,
    /// Copying a CPU candidate's pixels into a wgpu texture, until idle.
    upload: Duration,
}

enum Runner {
    Vello {
        gpu: Gpu,
        renderer: vello::Renderer,
        scene: vello::Scene,
        target: Option<(u32, u32, wgpu::Texture)>,
    },
    Gpu {
        gpu: Gpu,
        renderer: Option<(
            u32,
            u32,
            vello_gpu::Renderer,
            vello_gpu::Resources,
            wgpu::Texture,
            wgpu::TextureView,
        )>,
        /// The scene's images as textures, uploaded once, bound by index.
        bindings: Option<vello_gpu::TextureBindings>,
    },
    Cpu {
        threads: u16,
        resources: vello_cpu::Resources,
        upload: Option<(Gpu, Option<(u32, u32, wgpu::Texture)>)>,
    },
    Skia {
        upload: Option<(Gpu, Option<(u32, u32, wgpu::Texture)>)>,
    },
}

impl Runner {
    fn open(candidate: &str, backend: Option<Backend>) -> Result<Self, String> {
        let gpu = backend.map(Gpu::open).transpose()?;
        Ok(match candidate {
            "vello" => {
                let gpu = gpu.ok_or("vello needs a GPU backend")?;
                if !gpu.compute {
                    return Err("no compute shaders on this adapter".to_owned());
                }
                let renderer = vello_adapter::renderer(&gpu.device)?;
                if let Some(e) = gpu.take_error() {
                    return Err(format!("creating the renderer: {e}"));
                }
                Self::Vello {
                    gpu,
                    renderer,
                    scene: vello::Scene::new(),
                    target: None,
                }
            }
            "gpu" => Self::Gpu {
                gpu: gpu.ok_or("vello_gpu needs a GPU backend")?,
                renderer: None,
                bindings: None,
            },
            "cpu" | "cpu-mt" => Self::Cpu {
                threads: if candidate == "cpu" {
                    0
                } else {
                    std::thread::available_parallelism().map_or(1, |n| {
                        u16::try_from(n.get().saturating_sub(1).min(8)).unwrap_or(1)
                    })
                },
                resources: vello_cpu::Resources::new(),
                upload: gpu.map(|g| (g, None)),
            },
            "skia" => Self::Skia {
                upload: gpu.map(|g| (g, None)),
            },
            other => return Err(format!("unknown candidate {other}")),
        })
    }

    fn adapter(&self) -> String {
        match self {
            Self::Vello { gpu, .. } | Self::Gpu { gpu, .. } => gpu.adapter.clone(),
            Self::Cpu {
                upload, threads, ..
            } => format!(
                "CPU, {threads} worker threads{}",
                upload
                    .as_ref()
                    .map_or(String::new(), |(g, _)| format!("; upload to {}", g.adapter))
            ),
            Self::Skia { upload } => format!(
                "CPU raster{}",
                upload
                    .as_ref()
                    .map_or(String::new(), |(g, _)| format!("; upload to {}", g.adapter))
            ),
        }
    }

    /// Draws `built`, returning its pixels (read back, not timed) and times.
    fn render(
        &mut self,
        built: &Built,
        fonts: &Fonts,
        read: bool,
    ) -> Result<(Option<Rgba>, Timing), String> {
        let (w, h) = (built.width, built.height);
        let mut timing = Timing::default();
        match self {
            Self::Vello {
                gpu,
                renderer,
                scene,
                target,
            } => {
                let assets = vello_adapter::Assets::new(fonts, built);
                let start = Instant::now();
                vello_adapter::encode(built, &assets, scene);
                timing.encode = start.elapsed();
                if target
                    .as_ref()
                    .is_none_or(|(tw, th, _)| (*tw, *th) != (w, h))
                {
                    *target = Some((w, h, gpu.target(w, h, wgpu::TextureUsages::STORAGE_BINDING)));
                }
                let Some((_, _, texture)) = target.as_ref() else {
                    return Err("no target".to_owned());
                };
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let start = Instant::now();
                vello_adapter::render(renderer, &gpu.device, &gpu.queue, scene, &view, w, h)?;
                gpu.wait();
                timing.render = start.elapsed();
                if let Some(e) = gpu.take_error() {
                    return Err(e);
                }
                Ok((read.then(|| gpu.read(texture)).transpose()?, timing))
            }
            Self::Gpu {
                gpu,
                renderer,
                bindings,
            } => {
                let (w16, h16) = (
                    u16::try_from(w).map_err(|e| e.to_string())?,
                    u16::try_from(h).map_err(|e| e.to_string())?,
                );
                if renderer.as_ref().is_none_or(|r| (r.0, r.1) != (w, h)) {
                    let (r, res) = vello_gpu::Renderer::new(
                        &gpu.device,
                        &gpu.queue,
                        &vello_gpu::RenderTargetConfig {
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            width: w16,
                            height: h16,
                        },
                    );
                    let depth = r.create_depth_texture_view(&vello_gpu::RenderSize {
                        width: w16,
                        height: h16,
                    });
                    let texture = gpu.target(w, h, wgpu::TextureUsages::RENDER_ATTACHMENT);
                    *renderer = Some((w, h, r, res, texture, depth));
                    if let Some(e) = gpu.take_error() {
                        return Err(format!("creating the renderer: {e}"));
                    }
                }
                let Some((_, _, r, res, texture, depth)) = renderer.as_mut() else {
                    return Err("no renderer".to_owned());
                };
                if bindings.is_none() {
                    let mut b = vello_gpu::TextureBindings::new();
                    for (i, image) in built.images.iter().enumerate() {
                        let texture = gpu.target(
                            image.width,
                            image.height,
                            wgpu::TextureUsages::TEXTURE_BINDING,
                        );
                        gpu.upload(&texture, image);
                        b.insert(
                            vello_gpu::TextureId(i as u64),
                            texture.create_view(&wgpu::TextureViewDescriptor::default()),
                        );
                    }
                    *bindings = Some(b);
                }
                let assets = sparse::Assets::new(fonts, built, true);
                let start = Instant::now();
                let mut scene = vello_gpu::Scene::new(w16, h16);
                walk(
                    &built.nodes,
                    Affine::IDENTITY,
                    &mut sparse::GpuCanvas {
                        ctx: &mut scene,
                        res,
                        assets: &assets,
                    },
                );
                timing.encode = start.elapsed();
                let start = Instant::now();
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let mut encoder = gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                r.render(
                    &scene,
                    res,
                    &mut encoder,
                    vello_gpu::RenderTarget {
                        view: &view,
                        depth_view: Some(depth),
                    },
                    bindings.as_ref().ok_or("no bindings")?,
                    vello_gpu::RenderOptions::default(),
                )
                .map_err(|e| format!("{e:?}"))?;
                gpu.queue.submit([encoder.finish()]);
                gpu.wait();
                timing.render = start.elapsed();
                if let Some(e) = gpu.take_error() {
                    return Err(e);
                }
                Ok((read.then(|| gpu.read(texture)).transpose()?, timing))
            }
            Self::Cpu {
                threads,
                resources,
                upload,
            } => {
                let (w16, h16) = (
                    u16::try_from(w).map_err(|e| e.to_string())?,
                    u16::try_from(h).map_err(|e| e.to_string())?,
                );
                let assets = sparse::Assets::new(fonts, built, false);
                let start = Instant::now();
                let mut ctx = vello_cpu::RenderContext::new_with(
                    w16,
                    h16,
                    vello_cpu::RenderSettings {
                        num_threads: *threads,
                        ..vello_cpu::RenderSettings::default()
                    },
                );
                walk(
                    &built.nodes,
                    Affine::IDENTITY,
                    &mut sparse::CpuCanvas {
                        ctx: &mut ctx,
                        res: resources,
                        assets: &assets,
                    },
                );
                ctx.flush();
                timing.encode = start.elapsed();
                let start = Instant::now();
                let mut pixmap = vello_cpu::Pixmap::new(w16, h16);
                ctx.render(&mut pixmap, resources);
                timing.render = start.elapsed();
                let image = Rgba {
                    width: w,
                    height: h,
                    data: pixmap.data_as_u8_slice().to_vec(),
                };
                if let Some((gpu, target)) = upload {
                    timing.upload = upload_time(gpu, target, &image);
                }
                Ok((Some(image), timing))
            }
            Self::Skia { upload } => {
                let assets = skia_adapter::Assets::new(fonts, built);
                let mut surface = skia_adapter::surface(w, h).ok_or("no Skia surface")?;
                let start = Instant::now();
                skia_adapter::draw(built, &assets, &mut surface);
                let image = skia_adapter::pixels(&mut surface);
                // Skia records and rasterises in one pass; both count as render.
                timing.render = start.elapsed();
                if let Some((gpu, target)) = upload {
                    timing.upload = upload_time(gpu, target, &image);
                }
                Ok((Some(image), timing))
            }
        }
    }
}

fn upload_time(
    gpu: &Gpu,
    target: &mut Option<(u32, u32, wgpu::Texture)>,
    image: &Rgba,
) -> Duration {
    if target
        .as_ref()
        .is_none_or(|(w, h, _)| (*w, *h) != (image.width, image.height))
    {
        *target = Some((
            image.width,
            image.height,
            gpu.target(
                image.width,
                image.height,
                wgpu::TextureUsages::TEXTURE_BINDING,
            ),
        ));
    }
    let Some((_, _, texture)) = target.as_ref() else {
        return Duration::ZERO;
    };
    let start = Instant::now();
    gpu.upload(texture, image);
    gpu.queue.submit([]);
    gpu.wait();
    start.elapsed()
}

/// The blend probe: 50% white over black, and a black-to-white gradient. In
/// encoded sRGB (browsers, ADR 004) the first is 128 and the gradient's
/// middle is 128; blended in linear light both are about 188.
fn blend_scene() -> Built {
    let rect = |x: f32, paint: Paint| -> Node {
        Shape::new(
            Outline::Rect(RoundedRect::uniform(Rect::new(x, 0.0, 64.0, 64.0), 0.0)),
            Some(paint),
            None,
        )
        .into()
    };
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    Built {
        width: 128,
        height: 64,
        nodes: vec![
            rect(0.0, Paint::Solid(black)),
            rect(0.0, Paint::Solid(Color::new(1.0, 1.0, 1.0, 0.5))),
            rect(
                64.0,
                Paint::Linear(LinearGradient::new(
                    Point::new(64.0, 0.0),
                    Point::new(128.0, 0.0),
                    vec![Stop::new(0.0, black), Stop::new(1.0, white)],
                )),
            ),
        ],
        images: Vec::new(),
    }
}

fn record(out: &Path, line: &str) {
    println!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out.join("results.tsv"))
    {
        let _ = writeln!(f, "{line}");
    }
}

fn millis(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let i = ((v.len() as f64 - 1.0) * p).round() as usize;
    v.get(i).copied().unwrap_or(f64::NAN)
}

fn run(task: &str, candidate: &str, backend_name: &str, out: &Path) -> Result<(), String> {
    let backend = match backend_name {
        "none" => None,
        name => Some(Backend::parse(name).ok_or(format!("unknown backend {name}"))?),
    };
    let fonts_dir = std::env::var_os("S05_FONTS")
        .map_or_else(|| PathBuf::from("target/s05/fonts"), PathBuf::from);
    let mut shaper =
        Shaper::load(&fonts_dir).map_err(|e| format!("fonts in {}: {e}", fonts_dir.display()))?;
    let start = Instant::now();
    let mut runner = Runner::open(candidate, backend)?;
    let open = start.elapsed();
    let head = format!("{candidate}\t{backend_name}\t{}\t{task}", runner.adapter());
    match task {
        "smoke" => {
            let built = reference_scene(&mut shaper, 1.5);
            let fonts = shaper.table.clone();
            let start = Instant::now();
            let (image, _) = runner.render(&built, &fonts, true)?;
            let first = start.elapsed();
            if let Some(image) = image {
                image
                    .write_png(&out.join(format!("smoke-{candidate}-{backend_name}.png")))
                    .map_err(|e| e.to_string())?;
            }
            record(
                out,
                &format!(
                    "{head}\tok\topen_ms={:.1}\tfirst_frame_ms={:.1}",
                    millis(open),
                    millis(first)
                ),
            );
        }
        "calibrate" => {
            let built = s05_scene::calibration();
            let reference = reference(&built, &Fonts::default());
            reference
                .write_png(&out.join("calibration-reference.png"))
                .map_err(|e| e.to_string())?;
            let (image, _) = runner.render(&built, &Fonts::default(), true)?;
            let image = image.ok_or("no pixels")?;
            image
                .write_png(&out.join(format!("calibration-{candidate}-{backend_name}.png")))
                .map_err(|e| e.to_string())?;
            let a = compare(&image, &reference);
            record(
                out,
                &format!(
                    "{head}	shapes	mean={:.2}	p99={}	far={:.4}	ink={:.3}	soft={:.3}",
                    a.mean, a.p99, a.far, a.ink, a.soft
                ),
            );
        }
        "blend" => {
            let built = blend_scene();
            let (image, _) = runner.render(&built, &Fonts::default(), true)?;
            let image = image.ok_or("no pixels")?;
            record(
                out,
                &format!(
                    "{head}\tok\thalf_white_over_black={}\tgradient_middle={}",
                    image.red(32, 32),
                    image.red(96, 32)
                ),
            );
        }
        "glyphs" => {
            let dir = out.join("glyphs");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut references: HashMap<(&str, u32), Rgba> = HashMap::new();
            for script in Script::ALL {
                for scale in SCALES {
                    let built = glyph_sheet(&mut shaper, script, scale);
                    let fonts = shaper.table.clone();
                    let key = (script.name(), (scale * 100.0) as u32);
                    let reference = references
                        .entry(key)
                        .or_insert_with(|| reference(&built, &fonts));
                    let ref_path = dir.join(format!("reference-{}-{}.png", key.0, key.1));
                    if !ref_path.exists() {
                        reference.write_png(&ref_path).map_err(|e| e.to_string())?;
                    }
                    let (image, _) = runner.render(&built, &fonts, true)?;
                    let image = image.ok_or("no pixels")?;
                    image
                        .write_png(&dir.join(format!(
                            "{candidate}-{backend_name}-{}-{}.png",
                            key.0, key.1
                        )))
                        .map_err(|e| e.to_string())?;
                    let a = compare(&image, reference);
                    record(
                        out,
                        &format!(
                            "{head}\t{}\t{}\tmean={:.2}\tp99={}\tfar={:.4}\tink={:.3}\tsoft={:.3}",
                            script.name(),
                            key.1,
                            a.mean,
                            a.p99,
                            a.far,
                            a.ink,
                            a.soft
                        ),
                    );
                }
            }
        }
        "frame" => {
            let scale = 1.5;
            let built = reference_scene(&mut shaper, scale);
            let fonts = shaper.table.clone();
            let start = Instant::now();
            let (_, first) = runner.render(&built, &fonts, false)?;
            let cold = start.elapsed();
            for _ in 0..10 {
                runner.render(&built, &fonts, false)?;
            }
            let (mut enc, mut ren, mut up, mut total) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for _ in 0..60 {
                let (_, t) = runner.render(&built, &fonts, false)?;
                enc.push(millis(t.encode));
                ren.push(millis(t.render));
                up.push(millis(t.upload));
                total.push(millis(t.encode + t.render + t.upload));
            }
            let mut line = format!("{head}\t{}x{}", built.width, built.height);
            let _ = write!(
                line,
                "\tcold_ms={:.1}\tfirst_encode_ms={:.1}\tencode_ms={:.2}\trender_ms={:.2}\tupload_ms={:.2}\ttotal_ms={:.2}\ttotal_p90_ms={:.2}",
                millis(cold),
                millis(first.encode),
                median(enc),
                median(ren),
                median(up),
                median(total.clone()),
                percentile(total, 0.9)
            );
            record(out, &line);
        }
        other => return Err(format!("unknown task {other}")),
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // s05-run crop <out.png> <x> <y> <w> <h> <zoom> <a.png> [<b.png> ...]
    if let [task, out, x, y, w, h, zoom, inputs @ ..] = args.as_slice()
        && task == "crop"
    {
        let n = |v: &String| v.parse::<u32>().unwrap_or(0);
        let images: Vec<Rgba> = inputs
            .iter()
            .filter_map(|p| Rgba::read_png(Path::new(p)).ok())
            .collect();
        let refs: Vec<&Rgba> = images.iter().collect();
        let strip = s05_scene::crop_strip(&refs, n(x), n(y), n(w), n(h), n(zoom));
        return match strip.write_png(Path::new(out)) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(_) => std::process::ExitCode::FAILURE,
        };
    }
    // s05-run worst <reference.png> <image.png>: the largest differences.
    if let [task, a, b] = args.as_slice()
        && task == "worst"
    {
        let (Ok(a), Ok(b)) = (Rgba::read_png(Path::new(a)), Rgba::read_png(Path::new(b))) else {
            return std::process::ExitCode::FAILURE;
        };
        let mut d: Vec<(u8, u32, u32, u8, u8)> = Vec::new();
        for y in 0..a.height.min(b.height) {
            for x in 0..a.width.min(b.width) {
                let (p, q) = (a.red(x, y), b.red(x, y));
                d.push((p.abs_diff(q), x, y, p, q));
            }
        }
        d.sort_unstable_by(|l, r| r.cmp(l));
        for (diff, x, y, p, q) in d.iter().take(25) {
            println!("({x},{y}) reference {p} image {q} diff {diff}");
        }
        // How many pixels differ by more than 2, 8 and 32 levels, and where
        // the ones above 8 lie.
        let over = |t: u8| d.iter().filter(|e| e.0 > t).count();
        let big: Vec<_> = d.iter().filter(|e| e.0 > 8).collect();
        let bounds = big.iter().fold((u32::MAX, u32::MAX, 0, 0), |b, e| {
            (b.0.min(e.1), b.1.min(e.2), b.2.max(e.1), b.3.max(e.2))
        });
        println!(
            "pixels {} over2 {} over8 {} over32 {} over8_bounds {:?}",
            d.len(),
            over(2),
            over(8),
            over(32),
            bounds
        );
        return std::process::ExitCode::SUCCESS;
    }
    let [task, candidate, backend, rest @ ..] = args.as_slice() else {
        eprintln!(
            "usage: s05-run <smoke|blend|glyphs|frame> <vello|gpu|cpu|cpu-mt|skia> <metal|vulkan|gl|dx12|warp|none> [out]"
        );
        return std::process::ExitCode::from(2);
    };
    let out = rest
        .first()
        .map_or_else(|| PathBuf::from("target/s05/out"), PathBuf::from);
    let _ = std::fs::create_dir_all(&out);
    // A renderer that panics is a finding, not a crash of the run.
    let result = std::panic::catch_unwind(|| run(task, candidate, backend, &out));
    let failure = match result {
        Ok(Ok(())) => return std::process::ExitCode::SUCCESS,
        Ok(Err(e)) => e,
        Err(panic) => format!(
            "panicked: {}",
            panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default()
        ),
    };
    record(
        &out,
        &format!(
            "{candidate}\t{backend}\t-\t{task}\tFAILED\t{}",
            failure.replace(['\t', '\n'], " ")
        ),
    );
    std::process::ExitCode::FAILURE
}
