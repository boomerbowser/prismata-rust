//! What the compositor keeps from one picture for the next: that a picture is what it
//! would be with nothing kept, and that what is kept is used.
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
use prismata_core::preferences::{PaletteChoice, Preferences};
use prismata_render::compositor::{Compositor, Made, Size};
use prismata_render::content::Content;
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Clip, Paint, Rect};
use prismata_render::wgpu;
use prismata_text::{Fonts, Room, Setting, Step, Style, Type};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: Size = Size {
    width: 320.0,
    height: 240.0,
    scale: 2.0,
};

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    fonts: Fonts,
    /// Light and dark, in two palettes.
    looks: Vec<Look>,
}

/// The same numbers on every run (xorshift).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}

impl Bench {
    fn new() -> Option<Self> {
        let Some((device, queue, name)) = device() else {
            println!("kept: no graphics processor here, so nothing is drawn");
            return None;
        };
        println!("kept: on {name}");
        let looks = [("prism", false), ("prism", true), ("ember", false)];
        let looks = looks.map(|(palette, dark)| {
            let preferences = Preferences {
                palette: PaletteChoice::Named(palette.to_owned()),
                ..Preferences::defaults()
            };
            Look::new(&preferences, dark).unwrap()
        });
        Some(Self {
            device,
            queue,
            fonts: Fonts::bundled(),
            looks: looks.into(),
        })
    }

    fn compositor(&self) -> Compositor {
        Compositor::new(&self.device, &self.queue, FORMAT)
    }

    fn draw(&self, with: &mut Compositor, size: Size, paints: &[Paint]) -> Picture {
        let drawn = with.draw(size, paints).clone();
        assert_eq!(with.trouble(), None);
        read(&self.device, &self.queue, &drawn)
    }

    fn words(&self, text: &str, at: (f64, f64), scale: f32, ink: [f32; 4]) -> Content {
        let style = Style::new(Type::of(Step::Body), &Setting::default());
        let block = self.fonts.block(text, &style, Room::Widest);
        let runs = self.fonts.runs(&block, at, scale.into());
        let mut content = Content::default();
        content.write(&self.fonts, runs, ink);
        content
    }

    fn ground(&self, look: usize, size: Size) -> Paint {
        let all = Rect::new(0.0, 0.0, size.width, size.height);
        self.looks[look].plate(Material::Plastic, all, 0.0).into()
    }
}

/// The furthest that two pictures are apart anywhere, and how far on average.
fn apart(a: &Picture, b: &Picture) -> (f32, f32) {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let all = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    let (most, sum) = all.fold((0.0f32, 0.0), |(most, sum), (a, b)| {
        let far = (a - b).abs();
        (most.max(far), sum + far)
    });
    (most, sum / (a.rgb.len() * 3) as f32)
}

/// One thing of a screen that changes.
#[derive(Clone, Copy, Debug)]
struct Thing {
    material: Material,
    rect: Rect,
    radius: f32,
    clip: Option<Clip>,
    opacity: f32,
    word: Option<&'static str>,
}

const WORDS: [&str; 3] = ["Tea", "Another word", "Quarterly"];
/// Whole points, whole pixels, and neither, as in the middle of a scroll.
const STEPS: [f32; 4] = [0.0, 0.5, 0.25, 0.37];

fn thing(dice: &mut Dice) -> Thing {
    let place = |dice: &mut Dice, most| dice.roll(most) as f32 + dice.of(&STEPS);
    let (x, y) = (place(dice, 240) - 20.0, place(dice, 180) - 20.0);
    let (width, height) = (
        dice.of(&[44.0, 90.0, 171.3, 240.0]),
        dice.of(&[44.0, 80.5, 150.0]),
    );
    let cut = dice.roll(4) == 0;
    Thing {
        material: dice.of(&[
            Material::Frost,
            Material::Resin,
            Material::Haze,
            Material::Stone,
        ]),
        rect: Rect::new(x, y, width, height),
        radius: dice.of(&[0.0, 12.0, 24.0, 999.0]),
        clip: cut.then_some(Clip {
            rect: Rect::new(30.0, 20.0, 200.0, 160.0),
            radius: 16.0,
        }),
        opacity: dice.of(&[1.0, 1.0, 1.0, 0.45]),
        word: (dice.roll(3) > 0).then(|| dice.of(&WORDS)),
    }
}

impl Bench {
    fn paints(&self, things: &[Thing], look: usize, size: Size) -> Vec<Paint> {
        let colours = &self.looks[look];
        let mut paints = vec![self.ground(look, size)];
        for thing in things {
            let mut plate = colours.plate(thing.material, thing.rect, thing.radius);
            plate.clip = thing.clip;
            let mut of = vec![plate.into()];
            if let Some(word) = thing.word {
                let at = (
                    f64::from(thing.rect.x) + 12.0,
                    f64::from(thing.rect.y) + 12.0,
                );
                let mut words = self.words(word, at, size.scale, colours.text());
                words.clip = thing.clip;
                of.push(words.into());
            }
            if thing.opacity < 1.0 {
                paints.push(Paint::Group {
                    opacity: thing.opacity,
                    of,
                });
            } else {
                paints.extend(of);
            }
        }
        paints
    }
}

/// How far a picture with things kept may be from one with nothing kept, in levels of 255:
/// at any pixel, and on average. A shadow that is kept rounds to another level at some
/// pixels, and glass over glass makes the most of it.
const NEAR: (f32, f32) = (4.0, 0.05);

/// A screen changes in every way there is: something moves by a part of a pixel, grows,
/// comes, goes, is cut off or fades, and the theme, the size and the scale change.
#[test]
fn a_picture_is_what_it_is_with_nothing_kept() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let mut worst = (0.0f32, 0.0f32);
    // Emptied each time, which is as good as a new one and much sooner there.
    let mut empty = bench.compositor();
    for seed in 1..=4u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut compositor = bench.compositor();
        let mut things: Vec<Thing> = (0..4).map(|_| thing(&mut dice)).collect();
        let (mut look, mut size) = (0, SIZE);
        for step in 0..24 {
            let what = dice.roll(9);
            let at = dice.roll(things.len() as u64) as usize;
            match what {
                // Nothing changes, so all of it is what was kept.
                0 => {}
                1 | 2 => {
                    things[at].rect.y += dice.of(&[1.0, -12.0, 0.5, 0.3]);
                }
                3 => things[at].rect.width += dice.of(&[1.0, 30.0, 0.5]),
                4 => things[at] = thing(&mut dice),
                5 => things[at].radius = dice.of(&[0.0, 12.0, 24.0, 999.0]),
                6 => things[at].opacity = dice.of(&[1.0, 0.45, 0.8]),
                7 => look = dice.roll(3) as usize,
                _ => {
                    size.scale = dice.of(&[1.0, 1.5, 2.0]);
                    size.width = dice.of(&[320.0, 300.0]);
                }
            }
            let paints = bench.paints(&things, look, size);
            let kept = bench.draw(&mut compositor, size, &paints);
            let fresh = {
                empty.empty();
                bench.draw(&mut empty, size, &paints)
            };
            let far = apart(&kept, &fresh);
            let near = far.0 <= NEAR.0 && far.1 <= NEAR.1;
            assert!(
                near,
                "seed {seed}, step {step} ({what}): {far:?}\n{things:?}"
            );
            worst = (worst.0.max(far.0), worst.1.max(far.1));
        }
    }
    println!("kept: the furthest is {worst:?}");
}

/// Nine cards that scroll: their shadows are drawn in the first two pictures and then
/// never again.
#[test]
fn a_list_that_scrolls_draws_no_shadow() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let mut compositor = bench.compositor();
    for (frame, by) in [0.0, 0.0, 3.0, 7.37, 12.5, 40.25].into_iter().enumerate() {
        let card = |n: u16| Thing {
            material: Material::Resin,
            rect: Rect::new(20.0, f32::from(n) * 70.0 - by, 280.0, 56.0),
            radius: 20.0,
            clip: None,
            opacity: 1.0,
            word: Some("Tea"),
        };
        let cards: Vec<Thing> = (0..9).map(card).collect();
        bench.draw(&mut compositor, SIZE, &bench.paints(&cards, 0, SIZE));
        let made = compositor.made();
        assert_eq!(made.shadows == 0, frame > 0, "{frame}: {made:?}");
    }
    assert!(compositor.keeps() > 0);
    compositor.empty();
    assert_eq!(compositor.keeps(), 0);
}

/// Every width of a button that grows has another shadow. None of them is kept.
#[test]
fn what_changes_in_every_picture_is_not_kept() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let mut compositor = bench.compositor();
    for wider in 0..20u16 {
        let button = Rect::new(20.0, 20.0, 60.0 + f32::from(wider), 44.0);
        let plate = bench.looks[0].plate(Material::Resin, button, 22.0);
        bench.draw(
            &mut compositor,
            SIZE,
            &[bench.ground(0, SIZE), plate.into()],
        );
        assert_eq!((compositor.made().shadows, compositor.keeps()), (1, 0));
    }
}

/// One plate by itself, at every kind of place: where its shadows are read from their
/// picture it is the plate that works them out.
#[test]
fn a_kept_shadow_is_the_shadow() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let mut worst = 0.0f32;
    for (look, colours) in bench.looks.iter().enumerate() {
        for material in [Material::Frost, Material::Resin, Material::Haze] {
            for scale in [1.0, 1.5, 2.0] {
                let size = Size { scale, ..SIZE };
                for by in STEPS {
                    let mut compositor = bench.compositor();
                    for (width, height, radius) in
                        [(44.0, 44.0, 22.0), (240.0, 150.0, 24.0), (171.3, 80.5, 0.0)]
                    {
                        let rect = Rect::new(40.0 + by, 40.0 + by, width, height);
                        let plate = colours.plate(material, rect, radius);
                        let paints = [bench.ground(look, size), plate.into()];
                        let fresh = bench.draw(&mut compositor, size, &paints);
                        bench.draw(&mut compositor, size, &paints);
                        let kept = bench.draw(&mut compositor, size, &paints);
                        assert_eq!(compositor.made(), Made::default());
                        let far = apart(&kept, &fresh);
                        assert!(
                            far.0 <= 1.0,
                            "{material:?} at {scale} by {by}, {width}: {far:?}"
                        );
                        worst = worst.max(far.1);
                    }
                }
            }
        }
    }
    println!("kept: a shadow is {worst:.3} of a level off on average, at the most");
}

/// A screen of everything there is: the third picture of it is made of what was kept, and
/// what changes on it is all that is drawn again.
#[test]
fn only_what_changed_is_drawn_again() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let at = |material, x: f32, word| Thing {
        material,
        rect: Rect::new(x, 30.0, 80.0, 60.0),
        radius: 16.0,
        clip: None,
        opacity: 1.0,
        word: Some(word),
    };
    // Two that are apart, and glass over the second.
    let mut things = vec![
        at(Material::Frost, 20.0, "Tea"),
        at(Material::Haze, 180.0, "Coffee"),
        Thing {
            rect: Rect::new(200.0, 60.0, 100.0, 90.0),
            ..at(Material::Resin, 0.0, "Milk")
        },
        Thing {
            opacity: 0.8,
            rect: Rect::new(210.0, 70.0, 60.0, 50.0),
            ..at(Material::Frost, 0.0, "Oat")
        },
    ];
    let mut compositor = bench.compositor();
    let mut made = |things: &[Thing]| {
        bench.draw(&mut compositor, SIZE, &bench.paints(things, 0, SIZE));
        let kept = compositor.keeps();
        (compositor.made(), kept)
    };
    let (first, _) = made(&things);
    let all = Made {
        shadows: 4,
        blurs: 3,
        words: 4,
    };
    assert_eq!(first, all);
    // Blurs and shadows are kept once they were met twice, and words at once.
    assert_eq!(made(&things).0, Made { words: 0, ..all });
    assert_eq!(made(&things).0, Made::default());
    // Another word on the first pane is beneath nothing.
    things[0].word = Some("Mint");
    assert_eq!(
        made(&things).0,
        Made {
            words: 1,
            ..Made::default()
        }
    );
    // One on the second is seen through the glass over it, and through the glass on that.
    things[1].word = Some("Cocoa and much more");
    assert_eq!(
        made(&things).0,
        Made {
            words: 1,
            blurs: 2,
            ..Made::default()
        }
    );
    // What moves by a whole pixel keeps its words and its shadow.
    made(&things);
    let (last, before) = made(&things);
    assert_eq!(last, Made::default());
    things[0].rect.x += 0.5;
    assert_eq!(
        made(&things).0,
        Made {
            blurs: 1,
            ..Made::default()
        }
    );
    // What is gone is let go of.
    things.truncate(1);
    made(&things);
    assert!(made(&things).1 < before);
}

/// Two screens with one thing between them. The second, drawn where all of the first is
/// kept, has nothing of the first in it.
#[test]
fn one_thing_that_changes_is_seen() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let look = &bench.looks[0];
    let small = Rect::new(40.0, 40.0, 60.0, 60.0);
    let haze = |radius, feather| {
        let mut plate = look.plate(Material::Haze, small, radius);
        plate.feather = feather;
        vec![Paint::Plate(plate)]
    };
    // Glass over a part that is faded.
    let faded = |material| {
        let pane = Rect::new(60.0, 50.0, 90.0, 70.0);
        vec![
            Paint::Group {
                opacity: 0.8,
                of: vec![look.plate(material, small, 12.0).into()],
            },
            look.plate(Material::Resin, pane, 12.0).into(),
        ]
    };
    let letter = |text| vec![bench.words(text, (40.0, 40.0), 2.0, look.text()).into()];
    // Only the round corner reaches the words, so as much of the picture has them.
    let cut = |by: f32| {
        let mut words = bench.words("Quarterly", (40.0, 40.0), 2.0, look.text());
        words.clip = Some(Clip {
            rect: Rect::new(30.0 - by, 20.0 - by, 260.0, 220.0),
            radius: 110.0,
        });
        vec![words.into()]
    };
    let pairs = [
        ("a radius", haze(4.0, 1.0), haze(28.0, 1.0)),
        ("a feather", haze(12.0, 1.0), haze(12.0, 6.0)),
        (
            "what is in a group",
            faded(Material::Haze),
            faded(Material::Stone),
        ),
        ("a letter", letter("a"), letter("c")),
        ("where words are cut", cut(0.0), cut(20.0)),
    ];
    for (what, first, second) in pairs {
        let [first, second] = [first, second].map(|paints| {
            let ground = bench.ground(0, SIZE);
            std::iter::once(ground).chain(paints).collect::<Vec<_>>()
        });
        let mut compositor = bench.compositor();
        let fresh = bench.draw(&mut compositor, SIZE, &second);
        compositor.empty();
        let mut before = bench.draw(&mut compositor, SIZE, &first);
        for _ in 0..3 {
            before = bench.draw(&mut compositor, SIZE, &first);
        }
        assert!(apart(&before, &fresh).0 > 4.0, "{what} is not seen at all");
        for _ in 0..3 {
            let after = bench.draw(&mut compositor, SIZE, &second);
            let far = apart(&after, &fresh);
            assert!(far.0 <= 1.0, "{what}: {far:?}");
        }
    }
}

/// A pane that rests in one place after another leaves nothing behind.
#[test]
fn what_is_gone_is_let_go_of() {
    let Some(bench) = Bench::new() else {
        return;
    };
    let mut compositor = bench.compositor();
    let mut kept = Vec::new();
    for place in 0..6u16 {
        let rect = Rect::new(f32::from(place) * 20.0, 30.0, 100.0, 80.0);
        let pane = bench.looks[0].plate(Material::Frost, rect, 16.0);
        let words = bench.words(
            "Tea",
            (f64::from(rect.x) + 20.0, 50.0),
            2.0,
            [0.0, 0.0, 0.0, 1.0],
        );
        let paints = [bench.ground(0, SIZE), pane.into(), words.into()];
        for _ in 0..4 {
            bench.draw(&mut compositor, SIZE, &paints);
        }
        assert_eq!(compositor.made(), Made::default());
        kept.push(compositor.keeps());
    }
    assert!(kept.iter().all(|k| *k == kept[0] && *k > 0), "{kept:?}");
}
