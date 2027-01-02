//! The catalogue's entries, search, theme controls and simulated host.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use std::collections::BTreeSet;

use prismata_catalogue::{Catalogue, entries, search, view};
use prismata_core::preferences::Mode;
use prismata_testkit::{Host, Setup};
use prismata_text::Change;
use prismata_ui::tree::Kind;
use prismata_ui::{AnyView, ElementId, Key, Viewport};

type Screen = Host<Catalogue, AnyView<Catalogue>, fn(&mut Catalogue) -> AnyView<Catalogue>>;

const WINDOW: Viewport = Viewport {
    width: 960.0,
    height: Some(1600.0),
};

fn open() -> Screen {
    Host::new(
        Catalogue::new(),
        view as fn(&mut Catalogue) -> AnyView<Catalogue>,
        Setup::new().viewport(WINDOW),
    )
}

fn locate(host: &Screen, words: &str) -> Option<(ElementId, (f64, f64))> {
    let tree = host.root().tree();
    let mut waiting: Vec<ElementId> = host.root().element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let element = tree.get(id).expect("it lives");
        if let Kind::Text(text, _) = element.kind()
            && text == words
        {
            let frame = tree.in_window(id);
            return Some((
                id,
                (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0),
            ));
        }
        waiting.extend(element.children().iter().rev());
    }
    None
}

#[test]
fn every_entry_of_cores_model_is_listed() {
    let all = entries();
    assert_eq!(all.len(), prismata_core::model::components().count());
    assert!(all.len() >= 284, "{}", all.len());
    let ids: BTreeSet<&str> = all.iter().map(|entry| entry.id).collect();
    assert_eq!(ids.len(), all.len(), "an entry is listed twice");
    for wanted in ["button", "text-input", "select", "dialog", "list"] {
        assert!(ids.contains(wanted), "{wanted}");
    }
    for entry in &all {
        assert!(!entry.name.is_empty(), "{}", entry.id);
        assert!(!entry.category.is_empty(), "{}", entry.id);
        assert!(!entry.availability.is_empty(), "{}", entry.id);
    }
}

#[test]
fn search_finds_words_case_insensitively() {
    let all = entries();
    assert_eq!(search(&all, "").len(), all.len());
    let dialogs = search(&all, "dialog");
    assert_eq!(dialogs.len(), 1);
    assert_eq!(all[dialogs[0]].id, "dialog");
    assert_eq!(search(&all, "DIALOG"), dialogs);
    let words = search(&all, "text input");
    assert!(words.iter().any(|&at| all[at].id == "text-input"));
    assert!(words.len() < all.len());
    let none: Vec<usize> = Vec::new();
    assert_eq!(search(&all, "zzzzzz"), none);
}

#[test]
fn the_catalogue_lists_entries_and_searches_them() {
    let mut host = open();
    let outline = host.outline();
    assert!(outline.contains("Prismata catalogue"), "{outline}");
    assert!(outline.contains("Search entries"), "{outline}");
    assert!(outline.contains("Entries: 284"), "{outline}");
    assert!(outline.contains("App shell"), "{outline}");

    let _ = host.key(Key::Tab);
    assert!(host.root_mut().change(Change::Insert {
        words: "dialog".to_owned(),
        over: None,
    }));
    host.draw();
    let outline = host.outline();
    assert!(outline.contains("Entries: 1"), "{outline}");
    assert!(outline.contains("Dialog (dialog)"), "{outline}");
    assert!(outline.contains("dialog · overlays"), "{outline}");
    assert!(!outline.contains("App shell"), "{outline}");

    let (_, at) = locate(&host, "Dialog (dialog)").expect("the dialog row");
    let _ = host.click(at);
    assert!(host.outline().contains("Dialog"), "{}", host.outline());
}

#[test]
fn theme_controls_apply_to_the_page() {
    let mut host = open();
    let (_, at) = locate(&host, "Mode: light").expect("the mode control");
    let _ = host.click(at);
    let (id, _) = locate(&host, "Mode: dark").expect("the mode label changed");
    let theme = host.root().tree().theme(id);
    assert_eq!(theme.used().mode, Mode::Dark);
    assert!(host.outline().contains("Effects reduced: false"));

    let (_, at) = locate(&host, "Direction: ltr").expect("the direction control");
    let _ = host.click(at);
    let (id, _) = locate(&host, "Direction: rtl").expect("the direction label changed");
    assert!(host.root().tree().theme(id).reads_right_to_left());

    let (_, at) = locate(&host, "Text size: 1.00").expect("the text-size control");
    let _ = host.click(at);
    let (id, _) = locate(&host, "Text size: 1.50").expect("the text-size label changed");
    assert_eq!(host.root().tree().theme(id).text_scale(), 1.5);

    let (_, at) = locate(&host, "Reset theme").expect("the reset control");
    let _ = host.click(at);
    assert!(locate(&host, "Mode: light").is_some());
    assert!(locate(&host, "Direction: ltr").is_some());
    assert!(locate(&host, "Text size: 1.00").is_some());
    assert_eq!(host.rest().expect("it rests"), 0);
}
