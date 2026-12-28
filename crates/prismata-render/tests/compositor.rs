//! What the baseline's boards do not show of the compositor: groups, sizes, and what
//! it keeps from one frame to the next.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "a test: it may panic, and says what it saw"
)]

mod gpu;

use gpu::{Picture, device, read};
use prismata_core::preferences::{Overlay, Preferences};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Bend, Fill, Glass, Paint, Plate, Rect};
use prismata_render::wgpu;

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    compositor: Compositor,
    look: Look,
}

const SIZE: Size = Size {
    width: 160.0,
    height: 120.0,
    scale: 2.0,
};

impl Bench {
    /// Nothing where there is nothing to draw with, which is said.
    fn new() -> Option<Self> {
        let Some((device, queue, _)) = device() else {
            println!("compositor: no graphics processor here, so nothing is drawn");
            return None;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        Some(Self {
            compositor: Compositor::new(&device, &queue, format),
            look: Look::new(&Preferences::defaults(), false).unwrap(),
            device,
            queue,
        })
    }

    fn draw(&mut self, size: Size, paints: &[Paint]) -> Picture {
        let drawn = self.compositor.draw(size, paints);
        read(&self.device, &self.queue, drawn)
    }

    fn ground(&self) -> Paint {
        let all = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
        self.look.plate(Material::Plastic, all, 0.0).into()
    }

    fn pane(&self, material: Material) -> Paint {
        let rect = Rect::new(30.0, 20.0, 90.0, 70.0);
        self.look.plate(material, rect, 24.0).into()
    }
}

/// The furthest that two pictures are apart anywhere.
fn apart(a: &Picture, b: &Picture) -> f32 {
    let all = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    all.fold(0.0, |most, (a, b)| most.max((a - b).abs()))
}

/// The baseline fades a disabled button as one finished picture (S-04 §2). So at every
/// pixel a group is between what is without it and what is with all of it.
#[test]
fn a_group_is_faded_as_one_picture() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let inside = vec![bench.pane(Material::Resin), bench.pane(Material::Haze)];
    let ground = bench.ground();
    let without = bench.draw(SIZE, std::slice::from_ref(&ground));
    let mut all = vec![ground.clone()];
    all.extend(inside.clone());
    let with = bench.draw(SIZE, &all);
    assert!(apart(&without, &with) > 20.0);
    for opacity in [0.0, 0.25, 0.45, 1.0] {
        let group = Paint::Group {
            opacity,
            of: inside.clone(),
        };
        // Nothing is kept, so that a group is all that is different.
        bench.compositor.empty();
        let faded = bench.draw(SIZE, &[ground.clone(), group]);
        let between = without.rgb.iter().zip(&with.rgb);
        let expected = Picture {
            width: with.width,
            height: with.height,
            rgb: between
                .map(|(a, b)| std::array::from_fn(|c| a[c] + (b[c] - a[c]) * opacity))
                .collect(),
        };
        let far = apart(&faded, &expected);
        // What is expected lies between two whole levels, and a renderer may take the one
        // or the other.
        assert!(far < 1.5, "at {opacity}: {far}");
    }
}

/// A group in a group, and glass in both.
#[test]
fn groups_nest() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let ground = bench.ground();
    let pane = bench.pane(Material::Frost);
    let once = Paint::Group {
        opacity: 0.25,
        of: vec![pane.clone()],
    };
    let twice = Paint::Group {
        opacity: 0.5,
        of: vec![Paint::Group {
            opacity: 0.5,
            of: vec![pane],
        }],
    };
    let once = bench.draw(SIZE, &[ground.clone(), once]);
    let twice = bench.draw(SIZE, &[ground, twice]);
    assert!(apart(&once, &twice) <= 2.01, "{}", apart(&once, &twice));
}

/// The textures of one frame's blurs are the next one's. Nothing of an earlier pane is
/// ever seen in a later one.
#[test]
fn a_frame_is_the_same_whatever_was_drawn_before() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let scene = [bench.ground(), bench.pane(Material::Resin)];
    let first = bench.draw(SIZE, &scene);
    let full = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
    let (glimmer, _) = bench.look.overlay(Overlay::Glimmer, full);
    let busy = [
        bench.ground(),
        bench.pane(Material::Frost),
        glimmer.into(),
        bench.pane(Material::Resin),
    ];
    let other = bench.draw(SIZE, &busy);
    assert!(apart(&first, &other) > 10.0);
    let larger = Size {
        width: 333.0,
        scale: 1.25,
        ..SIZE
    };
    bench.draw(larger, &busy);
    // The shadows are kept by now, which rounds a few pixels to the next level.
    assert!(apart(&first, &bench.draw(SIZE, &scene)) <= 1.0);
    bench.compositor.empty();
    assert_eq!(apart(&first, &bench.draw(SIZE, &scene)), 0.0);
}

/// Panes that leave the picture, have no size, or are larger than it.
#[test]
fn no_place_or_size_is_too_odd() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let places = [
        Rect::new(-40.0, -30.0, 80.0, 60.0),
        Rect::new(140.0, 100.0, 80.0, 60.0),
        Rect::new(-500.0, 20.0, 80.0, 60.0),
        Rect::new(-50.0, -50.0, 900.0, 900.0),
        Rect::new(20.0, 20.0, 0.0, 0.0),
        Rect::new(20.0, 20.0, 0.4, 300.0),
    ];
    for material in Material::ALL {
        let mut scene = vec![bench.ground()];
        for rect in places {
            let plate = bench.look.plate(material, rect, 12.0);
            scene.push(plate.clone().into());
            scene.push(Paint::Group {
                opacity: 0.5,
                of: vec![plate.into()],
            });
        }
        for scale in [1.0, 1.75, 3.0] {
            let size = Size { scale, ..SIZE };
            let drawn = bench.draw(size, &scene);
            assert_eq!(drawn.width, size.in_pixels().0 as usize);
        }
    }
    let nothing = Size {
        width: 0.0,
        height: 0.0,
        scale: 1.0,
    };
    let ground = bench.ground();
    assert_eq!(bench.draw(nothing, &[ground]).rgb.len(), 1);
}

/// A Gaussian's integral up to `x` sigmas.
fn up_to(x: f32) -> f32 {
    let steps = 4000;
    let width = (x + 8.0).max(0.0) / steps as f32;
    let at = |n: i32| -8.0 + (n as f32 + 0.5) * width;
    let sum: f32 = (0..steps).map(|n| (-at(n) * at(n) / 2.0).exp()).sum();
    sum * width / std::f32::consts::TAU.sqrt()
}

/// Glass over a hard step is the Gaussian's own curve, to the pane's last pixel. The
/// boards alone would not notice a blur that is a third too wide.
#[test]
fn a_blur_is_as_wide_as_it_says() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let plate = |rect, ink| -> Paint {
        Plate {
            rect,
            fills: vec![Fill::Solid(ink)],
            ..Plate::default()
        }
        .into()
    };
    let step = 60.0;
    let (black, white) = ([0.0, 0.0, 0.0, 1.0], [1.0; 4]);
    let dark = plate(Rect::new(0.0, 0.0, SIZE.width, SIZE.height), black);
    let light = plate(Rect::new(step, 0.0, SIZE.width, SIZE.height), white);
    let pane = Rect::new(21.0, 10.0, 121.0, 90.0);
    for scale in [1.0, 1.5, 2.0, 3.0] {
        for sigma in [2.0, 6.0, 40.0] {
            let glass = Plate {
                rect: pane,
                glass: Some(Glass {
                    sigma,
                    saturation: 1.0,
                    brightness: 1.0,
                    bend: Bend::default(),
                }),
                ..Plate::default()
            };
            let scene = [dark.clone(), light.clone(), glass.into()];
            let size = Size { scale, ..SIZE };
            let drawn = bench.draw(size, &scene);
            for row in [12.0, 50.0, 98.0] {
                let mut worst = (0.0f32, 0.0);
                for column in (22..141).map(|c| c as f32) {
                    let (x, y) = ((column * scale) as usize, (row * scale) as usize);
                    let middle = (x as f32 + 0.5) / scale;
                    let expected = up_to((middle - step) / sigma) * 255.0;
                    let far = (drawn.rgb[y * drawn.width + x][0] - expected).abs();
                    if far > worst.0 {
                        worst = (far, column);
                    }
                }
                assert!(
                    worst.0 < 2.0,
                    "sigma {sigma} at {scale}x, row {row}: {} levels off at {}",
                    worst.0,
                    worst.1
                );
            }
        }
    }
}
