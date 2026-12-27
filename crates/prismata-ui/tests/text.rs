//! Screens with real letters on them (F-10): what the fonts say is what layout
//! gives, and core's floors hold around it.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "a test may fail loudly"
)]

use std::num::NonZeroU32;

use prismata_core::model::component;
use prismata_core::preferences::{Density, Font, Preferences};
use prismata_platform::SystemSettings;
use prismata_ui::audit::audit;
use prismata_ui::basic::{column, row, text};
use prismata_ui::layout::Frame;
use prismata_ui::layout::Surface;
use prismata_ui::theme::themed;
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Axes, Fonts, Guard, Local, OnPanic, Room, Root, Space, Step, Theme, View, Viewport,
    Weight,
};

type Stepped = Root<Step, AnyView<Step>, fn(&mut Step) -> AnyView<Step>>;
type Screen = Root<(), AnyView<()>, fn(&mut ()) -> AnyView<()>>;

const PHONE: Viewport = Viewport {
    width: 360.0,
    height: None,
};

fn screen(view: fn(&mut ()) -> AnyView<()>, theme: Theme) -> Screen {
    Root::with_theme((), view, Guard::new(OnPanic::Propagate), theme)
}

fn plain() -> Theme {
    Theme::new(Preferences::defaults())
}

/// Each text of a screen, from the top, with where it stands.
fn texts(s: &Screen) -> Vec<(String, Frame)> {
    let mut all = Vec::new();
    let mut waiting: Vec<_> = s.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let element = s.tree().get(id).unwrap();
        if let Kind::Text(words, _) = element.kind() {
            all.push((words.clone(), element.frame()));
        }
        waiting.extend(element.children().iter().rev());
    }
    all
}

fn card(_: &mut ()) -> AnyView<()> {
    let button = component("button").unwrap().sizing();
    column((
        text("Settings and Bluetooth").step(Step::Heading),
        text("Your changes are kept on this device until you are back online."),
        text("Updated 12 seconds ago").step(Step::Caption),
        row((
            row((text("Save changes").step(Step::Label),))
                .padding(Space::Lg, Space::Sm)
                .sizing(button)
                .surface(Surface {
                    corner: 999.0,
                    small: false,
                    ..Surface::default()
                }),
            text("Undo").weight(Weight::Label),
        ))
        .gap(Space::Sm)
        .wrap(),
    ))
    .gap(Space::Sm)
    .padding(Space::Lg, Space::Lg)
    .surface(Surface {
        corner: 28.0,
        small: false,
        ..Surface::default()
    })
    .any()
}

#[test]
fn layout_gives_text_what_the_fonts_say() {
    let fonts = Fonts::bundled();
    for scale in [1.0, 1.3, 2.0] {
        let theme = plain().system(SystemSettings {
            text_scale: Some(scale),
            ..SystemSettings::default()
        });
        let mut s = screen(card, theme.clone());
        s.lay_out(&PHONE, &fonts);
        assert_eq!(audit(s.tree(), s.element().unwrap()), []);
        let texts = texts(&s);
        assert_eq!(texts.len(), 5);
        let steps = [Step::Heading, Step::Body, Step::Caption, Step::Label];
        for ((words, frame), step) in texts.iter().zip(steps) {
            let style = theme.style(prismata_ui::Type::of(step));
            let block = fonts.block(words, &style, Room::Within(frame.width));
            assert!(
                (block.height() - frame.height).abs() < 0.1,
                "{words} {frame:?}"
            );
            assert!(block.width() <= frame.width + 0.1, "{words}");
        }
        // The same words are larger in a heading than in a caption.
        assert!(texts[0].1.height > texts[2].1.height);
    }
}

#[test]
fn a_change_of_step_or_language_or_typeface_is_laid_out_again() {
    let fonts = Fonts::bundled();
    let mut s: Stepped = Root::new(
        Step::Body,
        |step| column((text("Settings").step(*step),)).any(),
        Guard::new(OnPanic::Propagate),
    );
    let tall = |s: &Root<Step, AnyView<Step>, _>| {
        s.tree().get(s.element().unwrap()).unwrap().frame().height
    };
    s.lay_out(&PHONE, &fonts);
    let body = tall(&s);
    s.update(|step| *step = Step::Display);
    s.lay_out(&PHONE, &fonts);
    assert!(tall(&s) > body + 5.0, "{} {body}", tall(&s));

    let theme = plain();
    let japanese = theme.clone().language("ja");
    assert_eq!(theme.differs(&japanese), Axes::LANGUAGE);
    let local = Local {
        language: Some("zh-Hant".into()),
        ..Local::default()
    };
    assert_eq!(japanese.with(&local).differs(&japanese), Axes::LANGUAGE);
    assert_eq!(
        japanese.with(&Local::default()).differs(&japanese),
        Axes::NONE
    );
    let style = |theme: &Theme| theme.style(prismata_ui::Type::default());
    assert_ne!(style(&theme), style(&japanese));
    // The person's own language chooses the letters where nothing says what the
    // words are in, and is never said to be that.
    let read = theme.clone().reader(Some("ja"));
    assert_eq!(theme.differs(&read), Axes::LANGUAGE);
    assert_eq!(style(&read), style(&japanese));
    assert_eq!(
        (read.reader_name(), read.language_name()),
        (Some("ja"), None)
    );
    let arabic = read.clone().language("ar");
    assert_eq!(style(&arabic), style(&theme.clone().language("ar")));
    assert_eq!(style(&read.with(&local)), style(&japanese.with(&local)));
    let system = Theme::new(Preferences {
        font: Font::System,
        ..Preferences::defaults()
    });
    assert_ne!(style(&theme), style(&system));
}

#[test]
fn a_part_with_tighter_spacing_has_its_lines_nearer_and_its_letters_as_large() {
    let fonts = Fonts::bundled();
    let view = |(): &mut ()| {
        let compact = Local {
            density: Some(Density::Compact),
            ..Local::default()
        };
        column((text("One\ntwo"), themed(compact, text("One\ntwo")))).any()
    };
    let mut s = screen(view, plain());
    s.lay_out(&PHONE, &fonts);
    let texts = texts(&s);
    assert!(texts[1].1.height < texts[0].1.height - 3.0);
    let style = |density| {
        Theme::new(Preferences {
            density,
            ..Preferences::defaults()
        })
        .style(prismata_ui::Type::default())
        .size()
    };
    assert!((style(Density::Compact) - style(Density::Comfortable)).abs() < 1e-9);
}

#[test]
fn a_cut_text_gives_way_and_keeps_its_words() {
    let fonts = Fonts::bundled();
    let view = |(): &mut ()| {
        let one = NonZeroU32::new(1).unwrap();
        row((
            text("A name that is a great deal longer than its place").lines(one),
            text("Open").step(Step::Label),
        ))
        .gap(Space::Sm)
        .any()
    };
    let mut s = screen(view, plain());
    let narrow = Viewport {
        width: 160.0,
        height: None,
    };
    s.lay_out(&narrow, &fonts);
    let texts = texts(&s);
    let (name, open) = (texts[0].1, texts[1].1);
    assert!((name.height - 25.6).abs() < 0.1, "{name:?}");
    assert!(open.x + open.width <= 160.1, "{open:?}");
    // Assistive technology has all of it.
    assert_eq!(
        texts[0].0,
        "A name that is a great deal longer than its place"
    );
}

#[test]
fn a_right_to_left_part_sets_its_lines_from_the_right() {
    let style = plain()
        .right_to_left(true)
        .style(prismata_ui::Type::default());
    let fonts = Fonts::bundled();
    let line = fonts
        .block("Save", &style, Room::Within(300.0))
        .lines()
        .next()
        .unwrap();
    assert!((line.area.x + line.area.width - 300.0).abs() < 0.1);
}
