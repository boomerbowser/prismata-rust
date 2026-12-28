//! A screen written with views, drawn as a window would be, with no window.
//! `PRISMATA_DRAWN` names a folder to write the pictures into.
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
    clippy::too_many_lines,
    clippy::default_trait_access,
    clippy::float_cmp,
    clippy::similar_names,
    reason = "a test: it may panic, and says what it saw"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use prismata_core::fidelity::Tier;
use prismata_core::preferences::{Mode, Overlay, PaletteChoice, Preferences};
use prismata_platform::SystemSettings;
use prismata_platform::settings::{Accent, Contrast};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::look::Look;
use prismata_render::picture::{Drawing, draw, draw_plain};
use prismata_render::plate::Paint;
use prismata_render::wgpu;
use prismata_shell::pane::{Extent, Kind};
use prismata_shell::renderer::look_of;
use prismata_shell::{Pane, Picture, Proxy};
use prismata_text::FaceId;
use prismata_ui::act::on_press;
use prismata_ui::basic::{Group, column, icon, row, text};
use prismata_ui::field::field;
use prismata_ui::layer::{Float, Place, Why, floating};
use prismata_ui::layout::{Align, Justify, Surface};
use prismata_ui::theme::themed;
use prismata_ui::{
    AnyView, DeviceClass, Feel, Fonts, Guard, Local, Material, OnPanic, Space, Staged, Step, View,
    Weight,
};

struct State {
    name: String,
    asks: bool,
    fidelity: Option<Tier>,
}

fn made<V>(of: Group<V>, material: Material, corner: f64) -> Group<V> {
    of.surface(Surface {
        corner,
        material: Some(material),
        ..Surface::default()
    })
}

fn button(words: &str) -> impl View<State> + use<> {
    let label = row((text(words).step(Step::Label),)).justify(Justify::Center);
    let pad = made(label, Material::Resin, 22.0)
        .height(44.0)
        .padding(Space::Lg, Space::Sm);
    on_press(pad, |s: &mut State| s.asks = true)
}

fn entry(id: &str, words: &str) -> impl View<State> + use<> {
    let of = prismata_core::icons::icon(id).unwrap();
    row((icon(of), text(words).weight(Weight::Label))).align(Align::Center)
}

fn screen(s: &mut State) -> AnyView<State> {
    let side = made(
        column((
            entry("home", "Overview"),
            entry("folder", "Projects"),
            entry("settings", "Settings"),
        ))
        .gap(Space::Lg),
        Material::Frost,
        24.0,
    )
    .padding(Space::Lg, Space::Lg);
    let card = made(
        column((
            text("Quarterly report").step(Step::Heading),
            text("Revenue grew across every region. The full breakdown, with charts and notes from each team, follows below."),
            field(&s.name, |s: &mut State, words| words.clone_into(&mut s.name)).first(true),
        ))
        .gap(Space::Md),
        Material::Haze,
        20.0,
    )
    .padding(Space::Lg, Space::Lg);
    let other = themed(
        Local {
            palette: Some(PaletteChoice::Named("ember".to_owned())),
            ..Local::default()
        },
        button("Another palette"),
    );
    let main = made(
        column((card, row((button("Publish"), other)).gap(Space::Md))).gap(Space::Md),
        Material::Frost,
        28.0,
    )
    .padding(Space::Lg, Space::Lg)
    .grow();
    let page = row((side, main))
        .gap(Space::Lg)
        .padding(Space::Lg, Space::Lg);
    let asks = s.asks.then(|| {
        made(
            column((
                text("Discard changes?").step(Step::Heading),
                text("Your edits to this report will be lost."),
                button("Discard"),
            ))
            .gap(Space::Md),
            Material::Resin,
            28.0,
        )
        .padding(Space::Lg, Space::Lg)
    });
    let float = Float {
        place: Place::Center,
        modal: true,
        dismissible: true,
    };
    let all = floating(page, float, asks, |s: &mut State, _: Why| s.asks = false);
    if s.fidelity.is_none() {
        return all.any();
    }
    let part = Local {
        fidelity: s.fidelity,
        ..Local::default()
    };
    themed(part, all).any()
}

/// What was last written for a screen, and what it is painted with.
type Seen = Rc<RefCell<Option<Shown>>>;
/// The last is what whoever cannot blur paints it with.
type Shown = (Staged, Drawing, Vec<Look>, Drawing);

const EXTENT: Extent = Extent {
    width: 640.0,
    height: 420.0,
    scale: 2.0,
};

fn shown(product: Preferences, asks: bool, extent: Extent) -> (Staged, Drawing, Vec<Look>) {
    let (staged, drawing, looks, _) =
        shown_to(product, asks, extent, SystemSettings::default(), None);
    (staged, drawing, looks)
}

/// The same for a person with these settings, in a product that asks for this fidelity.
fn shown_to(
    product: Preferences,
    asks: bool,
    extent: Extent,
    settings: SystemSettings,
    fidelity: Option<Tier>,
) -> Shown {
    let state = State {
        name: "Tea for two".to_owned(),
        asks,
        fidelity,
    };
    let fonts = Rc::new(Fonts::bundled());
    let kind = Kind {
        device: DeviceClass::Desktop,
        feel: Feel::Mac,
    };
    let guard = Guard::new(OnPanic::default());
    let proxy = Proxy::new(Arc::new(|| {}));
    let mut pane = Pane::new(state, screen, product, kind, fonts, proxy, guard);
    pane.set_settings(settings);
    pane.resize(extent);
    let seen: Seen = Rc::default();
    let sees = Rc::clone(&seen);
    let mut painter = move |picture: &Picture<'_>| {
        let staged = picture.write();
        let looks: Vec<Look> = staged.looks.iter().map(|t| look_of(t).unwrap()).collect();
        let face = |font: prismata_scene::node::FontId| picture.fonts.face(FaceId(font.0));
        let drawing = draw(&staged.scene, &looks, &face, extent.scale as f32);
        let plain = draw_plain(&staged.scene, &looks, &face, extent.scale as f32);
        *sees.borrow_mut() = Some((staged, drawing, looks, plain));
    };
    assert!(pane.frame(Duration::ZERO, &mut painter));
    seen.take().unwrap()
}

/// Writes a picture where `PRISMATA_DRAWN` says, if it does.
fn save(name: &str, size: Size, pixels: &[u8]) {
    let Some(into) = std::env::var_os("PRISMATA_DRAWN") else {
        return;
    };
    let path = std::path::Path::new(&into).join(format!("{name}.png"));
    let (width, height) = size.in_pixels();
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

fn product(mode: Mode, overlay: Overlay) -> Preferences {
    Preferences {
        mode,
        overlay,
        ..Preferences::defaults()
    }
}

#[test]
fn a_screen_is_drawn() {
    let how = wgpu::InstanceDescriptor::new_without_display_handle();
    let instance = wgpu::Instance::new(how);
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        println!("picture: no graphics processor here, so nothing is drawn");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut compositor = Compositor::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
    let usual = SystemSettings::default();
    let clear = SystemSettings {
        reduced_transparency: Some(true),
        ..usual
    };
    let grey = |much| Accent {
        red: much,
        green: much,
        blue: much,
    };
    let contrast = SystemSettings {
        forced_colours: Some(true),
        contrast: Some(Contrast {
            canvas: grey(0.0),
            text: grey(1.0),
        }),
        ..usual
    };
    for (name, mode, asks, settings, tier) in [
        ("screen-light", Mode::Light, false, usual, None),
        ("screen-dark", Mode::Dark, false, usual, None),
        ("dialog-light", Mode::Light, true, usual, None),
        ("dialog-dark", Mode::Dark, true, usual, None),
        ("lite-light", Mode::Light, false, usual, Some(Tier::Lite)),
        ("lite-dark", Mode::Dark, false, usual, Some(Tier::Lite)),
        ("lite-dialog", Mode::Light, true, usual, Some(Tier::Lite)),
        ("opaque-light", Mode::Light, false, clear, None),
        ("opaque-dark", Mode::Dark, false, clear, Some(Tier::Lite)),
        ("opaque-dialog", Mode::Light, true, clear, None),
        ("contrast", Mode::Dark, false, contrast, None),
        ("contrast-dialog", Mode::Dark, true, contrast, None),
    ] {
        let product = product(mode, Overlay::Glimmer);
        let (staged, drawing, _, without) = shown_to(product, asks, EXTENT, settings, tier);
        let blurs = |paint: &Paint| match paint {
            Paint::Plate(plate) => plate.glass.is_some(),
            Paint::Group { of, .. } => of
                .iter()
                .any(|p| matches!(p, Paint::Plate(p) if p.glass.is_some())),
            Paint::Content(_) => false,
        };
        let plain = settings != usual || tier.is_some();
        assert_eq!(drawing.paints.iter().any(blurs), !plain, "{name}");
        assert_eq!(drawing.left_out, 0, "{}", staged.scene);
        let size = Size {
            width: EXTENT.width as f32,
            height: EXTENT.height as f32,
            scale: EXTENT.scale as f32,
        };
        let drawn = compositor.draw(size, &drawing.paints).clone();
        assert_eq!(compositor.trouble(), None);
        let bytes = read(&device, &queue, &drawn);
        // Every part of a window is painted, with nothing of what is behind it.
        assert!(bytes.iter().skip(3).step_by(4).all(|a| *a == 255), "{name}");
        // The same screen for whoever has no graphics processor, beside the graphics' own
        // picture of it.
        #[cfg(feature = "software")]
        {
            let mut software = prismata_render::software::Software::default();
            let ours = software.draw(size, &without.paints).to_vec();
            assert_eq!(software.trouble(), None);
            let theirs = compositor.draw(size, &without.paints).clone();
            let theirs = read(&device, &queue, &theirs);
            let apart = ours.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b));
            let far = apart.clone().max().unwrap();
            let mean = apart.map(f64::from).sum::<f64>() / ours.len() as f64;
            println!("{name}: without graphics {far} at the most, {mean:.2} on average");
            assert!(far <= 6 && mean < 0.5, "{name}: {far}, {mean}");
            save(&format!("processor-{name}"), size, &ours);
        }
        save(name, size, &bytes);
        if std::env::var_os("PRISMATA_DRAWN").is_some() {
            println!("{}", staged.scene);
            let kinds = drawing.paints.iter().map(|p| match p {
                Paint::Plate(_) => 'p',
                Paint::Content(_) => 'w',
                Paint::Group { .. } => 'g',
            });
            println!("{name}: {}", kinds.collect::<String>());
        }
    }
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, of: &wgpu::Texture) -> Vec<u8> {
    let row = (of.width() * 4).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * of.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        of.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        of.size(),
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    let rows = bytes.chunks_exact(row as usize);
    rows.flat_map(|r| r[..(of.width() * 4) as usize].to_vec())
        .collect()
}

fn nodes(scene: &prismata_scene::Scene) -> Vec<String> {
    let text = scene.to_string();
    text.lines().skip(2).map(str::to_owned).collect()
}

fn count(staged: &Staged, what: &str) -> usize {
    let has = |line: &&String| line.trim_start().starts_with(what);
    nodes(&staged.scene).iter().filter(has).count()
}

/// Every overlay is there under its dialog, in the dialog's own theme, and there is none
/// without one.
#[test]
fn a_dialog_arrives_over_its_overlay() {
    let (staged, ..) = shown(product(Mode::Light, Overlay::Glimmer), false, EXTENT);
    assert_eq!(
        (
            count(&staged, "cover"),
            count(&staged, "surface \"dialog\"")
        ),
        (0, 0)
    );
    for overlay in [
        Overlay::Glimmer,
        Overlay::Reverie,
        Overlay::Oasis,
        Overlay::Aura,
        Overlay::Sky,
    ] {
        let (staged, ..) = shown(product(Mode::Light, overlay), true, EXTENT);
        let lines = nodes(&staged.scene);
        let at = lines.iter().position(|l| l.starts_with("cover")).unwrap();
        assert!(
            lines[at].starts_with(&format!("cover {} ", overlay.as_str())),
            "{}",
            lines[at]
        );
        assert!(lines[at].ends_with("dest 0 0 640 420"));
        assert!(lines[at + 1].starts_with("surface \"dialog\" opening"));
        // Its button is Resin on Resin, and samples nothing.
        let inside = lines[at + 2..].iter().filter(|l| l.contains("surface"));
        let inside: Vec<_> = inside.collect();
        assert!(
            matches!(&inside[..], [one] if one.contains("\"resin\" nested")),
            "{inside:?}"
        );
    }
}

/// A part with a palette of its own is drawn in it, words and all.
#[test]
fn a_part_has_its_own_theme() {
    let (staged, _, looks) = shown(product(Mode::Light, Overlay::Glimmer), false, EXTENT);
    assert_eq!(staged.looks.len(), 2);
    assert_ne!(looks[0].text(), looks[1].text());
    let lines = nodes(&staged.scene);
    let at = lines.iter().position(|l| l.contains("look 1")).unwrap();
    assert!(lines[at].contains("\"resin\" opening look 1"));
    assert!(lines[at + 1].contains("paint text 1") && lines[at + 1].contains("Another palette"));
    assert_eq!(lines.iter().filter(|l| l.contains("text 1 ")).count(), 1);
}

/// Letters are on the pixels that the typeface's own layout puts them on.
#[test]
fn letters_stay_on_their_pixels() {
    use prismata_render::content::Mark;
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        let extent = Extent { scale, ..EXTENT };
        let (_, drawing, _) = shown(product(Mode::Light, Overlay::Glimmer), true, extent);
        let contents = drawing.paints.iter().filter_map(|p| match p {
            Paint::Content(content) => Some(content),
            _ => None,
        });
        let marks = contents.flat_map(|c| &c.marks);
        let mut seen = 0;
        for mark in marks {
            let Mark::Letters { run, .. } = mark else {
                continue;
            };
            for glyph in &run.glyphs {
                let off = (glyph.y - glyph.y.round()).abs();
                assert!(off < 0.001, "{} at {scale}", glyph.y);
                seen += 1;
            }
        }
        assert!(seen > 150, "{seen}");
    }
}

/// The caret is there in the field that has the focus, and in no other.
#[test]
fn a_field_has_its_caret_when_it_has_the_focus() {
    use prismata_ui::{InputEvent, Key, KeyEvent};
    let fonts = Rc::new(Fonts::bundled());
    let kind = Kind {
        device: DeviceClass::Desktop,
        feel: Feel::Mac,
    };
    let state = State {
        name: "Tea".to_owned(),
        asks: false,
        fidelity: None,
    };
    let describe = |s: &mut State| -> AnyView<State> {
        column((
            field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name)),
            field("Milk", |_: &mut State, _| {}),
        ))
        .any()
    };
    let (guard, proxy) = (Guard::new(OnPanic::default()), Proxy::new(Arc::new(|| {})));
    let mut pane = Pane::new(
        state,
        describe,
        Preferences::defaults(),
        kind,
        fonts,
        proxy,
        guard,
    );
    pane.resize(EXTENT);
    let written: Rc<RefCell<Vec<Vec<String>>>> = Rc::default();
    let writes = Rc::clone(&written);
    let mut painter = move |picture: &Picture<'_>| {
        writes.borrow_mut().push(nodes(&picture.write().scene));
    };
    pane.frame(Duration::ZERO, &mut painter);
    for at in 1..3 {
        let key = KeyEvent::down(Key::Tab);
        let _ = pane.input(&InputEvent::Key(key), Duration::from_millis(at));
        pane.lost();
        pane.frame(Duration::from_millis(at), &mut painter);
    }
    let written = written.borrow();
    let carets = |lines: &Vec<String>| {
        let at = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.trim_start().starts_with("shape"));
        at.map(|(at, _)| at).collect::<Vec<_>>()
    };
    let [none, first, second] = &written[..] else {
        panic!("{written:?}");
    };
    assert_eq!(carets(none), [0; 0]);
    assert_eq!((carets(first).len(), carets(second).len()), (1, 1));
    assert_ne!(carets(first), carets(second));
    // It is as wide as the library says, and in the field.
    let caret = &first[carets(first)[0]];
    let numbers: Vec<f32> = caret.split(' ').filter_map(|n| n.parse().ok()).collect();
    assert!(
        numbers[0] > 20.0 && numbers[2] == 2.0 && numbers[3] > 15.0,
        "{caret}"
    );
}

/// What is pulled past its end is drawn where the finger has it, and is still cut off
/// where its place ends.
#[test]
fn what_is_pulled_past_its_end_is_drawn_there() {
    use prismata_ui::InputEvent;
    use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
    use prismata_ui::scroll::scroll;
    let fonts = Rc::new(Fonts::bundled());
    let kind = Kind {
        device: DeviceClass::Phone,
        feel: Feel::Ios,
    };
    let describe = |(): &mut ()| -> AnyView<()> {
        let lines: Vec<_> = (0..60).map(|n| text(format!("Line {n}"))).collect();
        scroll(column(lines)).any()
    };
    let (guard, proxy) = (Guard::new(OnPanic::default()), Proxy::new(Arc::new(|| {})));
    let mut pane = Pane::new(
        (),
        describe,
        Preferences::defaults(),
        kind,
        fonts,
        proxy,
        guard,
    );
    pane.resize(EXTENT);
    let written: Rc<RefCell<Vec<(f32, String)>>> = Rc::default();
    let writes = Rc::clone(&written);
    let mut painter = move |picture: &Picture<'_>| {
        let lines = nodes(&picture.write().scene);
        let first = lines.iter().find(|l| l.ends_with("\"Line 0\"")).unwrap();
        let (_, bounds) = first.split_once(" bounds ").unwrap();
        let down = bounds.split(' ').nth(1).unwrap().parse().unwrap();
        let clip = lines.iter().find(|l| l.contains(" clip ")).unwrap().clone();
        writes.borrow_mut().push((down, clip));
    };
    pane.frame(Duration::ZERO, &mut painter);
    for (at, phase, y) in [
        (10, Phase::Down(Button::Primary), 100.0),
        (20, Phase::Move, 140.0),
        (30, Phase::Move, 200.0),
    ] {
        let event = PointerEvent {
            id: 1,
            kind: PointerKind::Touch,
            phase,
            x: 60.0,
            y,
            pressure: None,
            with: Modifiers::NONE,
        };
        let at = Duration::from_millis(at);
        let _ = pane.input(&InputEvent::Pointer(event), at);
        pane.lost();
        pane.frame(at, &mut painter);
    }
    let written = written.borrow();
    let (first, last) = (&written[0], &written[written.len() - 1]);
    assert!(
        last.0 > first.0 + 20.0 && last.0 < first.0 + 100.0,
        "{written:?}"
    );
    assert_eq!(first.1, last.1);
    assert!(first.1.ends_with("clip 0 0 640 420 0 0 0 0"), "{}", first.1);
}
