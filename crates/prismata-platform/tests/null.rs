//! The test platform: silent with nothing written, and as told otherwise.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use prismata_core::haptics::Cue;
use prismata_platform::menus::{Action, Chosen, Key, Menu, MenuItem, Shortcut};
use prismata_platform::service::{Item, Outcome};
use prismata_platform::{
    Access, Capabilities, Document, NullPlatform, Panel, Platform, Refusal, System,
};

type Told = Rc<RefCell<Vec<Result<Outcome, Refusal>>>>;

fn ask(platform: &NullPlatform, panel: Panel) -> Told {
    let told = Told::default();
    let to = Rc::clone(&told);
    platform.open(panel, Box::new(move |answer| to.borrow_mut().push(answer)));
    told
}

fn every_panel() -> Vec<Panel> {
    let text = || Item::Text("Bread".to_owned());
    vec![
        Panel::OpenFile {
            kinds: vec!["image/png".to_owned()],
            many: true,
        },
        Panel::SaveFile {
            name: "List.txt".to_owned(),
        },
        Panel::ChooseFolder,
        Panel::ChoosePhotos { most: Some(4) },
        Panel::Share {
            items: vec![text()],
            from: None,
        },
        Panel::Print { item: text() },
        Panel::LeaveToNotify,
        Panel::ConfirmPerson {
            reason: "To pay".to_owned(),
        },
    ]
}

#[test]
fn with_nothing_there_every_service_says_so_once() {
    let platform = NullPlatform::default();
    for panel in every_panel() {
        assert!(!platform.capabilities().has(&panel), "{panel:?}");
        assert_eq!(*ask(&platform, panel).borrow(), [Err(Refusal::Unsupported)]);
    }
    assert_eq!(platform.haptics().play(Cue::Tap), Err(Refusal::Unsupported));
    assert_eq!(platform.played(), []);
}

#[test]
fn a_panel_answers_as_written_and_is_cancelled_otherwise() {
    let platform = NullPlatform::new(Capabilities {
        open_file: true,
        haptics: true,
        ..Capabilities::none(System::Ios)
    });
    let open = || Panel::OpenFile {
        kinds: Vec::new(),
        many: false,
    };
    let chosen = Outcome::Files(vec![PathBuf::from("/list.txt").into()]);
    platform.will_answer(Ok(chosen.clone()));
    assert_eq!(*ask(&platform, open()).borrow(), [Ok(chosen)]);
    assert_eq!(*ask(&platform, open()).borrow(), [Err(Refusal::Cancelled)]);
    assert_eq!(platform.opened(), [open(), open()]);
    assert_eq!(platform.haptics().play(Cue::Tap), Ok(()));
    assert_eq!(platform.played(), [Cue::Tap]);
}

/// S-09: the photo picker took more than eleven seconds to appear once.
#[test]
fn a_slow_panel_says_nothing_until_it_closes() {
    let platform = NullPlatform::new(Capabilities {
        choose_photos: true,
        ..Capabilities::none(System::Ios)
    });
    platform.slow_panels();
    let told = ask(&platform, Panel::ChoosePhotos { most: None });
    assert!(told.borrow().is_empty());
    platform.will_answer(Err(Refusal::Denied));
    assert!(platform.close());
    assert_eq!(*told.borrow(), [Err(Refusal::Denied)]);
    assert!(!platform.close(), "nothing is open");
}

#[test]
fn one_cue_is_not_repeated_before_core_s_gap() {
    use std::time::{Duration, Instant};
    let spacing = prismata_platform::service::Spacing::default();
    let start = Instant::now();
    let gap = Duration::from_secs_f64(prismata_core::haptics::repeat_gap() / 1000.0);
    let half = gap / 2;
    assert!(spacing.allows(Cue::Detent, start));
    assert!(!spacing.allows(Cue::Detent, start + half));
    // What was not played does not push the next one back.
    assert!(spacing.allows(Cue::Detent, start + gap));
    assert!(
        spacing.allows(Cue::Limit, start + gap),
        "another cue waits for nothing"
    );
}

#[test]
fn a_menu_bar_tells_what_was_chosen_where_there_is_one() {
    let menus = [Menu {
        label: "File".into(),
        role: None,
        items: vec![MenuItem::Action(Action {
            id: 7,
            label: "Open".into(),
            shortcut: Some(Shortcut::primary(Key::Character('o'))),
            enabled: true,
            checked: false,
        })],
    }];
    let told = Rc::new(RefCell::new(Vec::new()));
    let ear = Rc::clone(&told);
    let chosen: Chosen = Rc::new(move |id| ear.borrow_mut().push(id));

    let without = NullPlatform::default();
    assert_eq!(
        without.menus().set(&menus, chosen.clone()),
        Err(Refusal::Unsupported)
    );
    assert!(!without.choose(7));

    let mut has = Capabilities::none(System::MacOs);
    has.menu_bar = true;
    let with = NullPlatform::new(has);
    assert_eq!(with.menus().set(&menus, chosen), Ok(()));
    assert_eq!(with.menu_bar(), menus);
    assert!(with.choose(7));
    assert_eq!(*told.borrow(), [7]);
}

#[test]
fn a_document_with_a_path_is_written_read_and_listed() -> std::io::Result<()> {
    use std::io::{Read as _, Write as _};
    let platform = NullPlatform::default();
    let dir = std::env::temp_dir().join(format!("prismata-documents-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let file = Document::from(dir.join("List.txt"));
    assert_eq!(file.name(), "List.txt");
    for words in ["Bread and butter", "Bread"] {
        platform
            .open_file(&file, Access::Write)?
            .write_all(words.as_bytes())?;
        let mut said = String::new();
        platform
            .open_file(&file, Access::Read)?
            .read_to_string(&mut said)?;
        assert_eq!(said, words, "nothing is left of what was there");
    }
    assert_eq!(platform.list(&dir.clone().into())?, [file]);
    std::fs::remove_dir_all(&dir)?;

    let elsewhere = Document::at_address("Photo".into(), "content://photos/1".into());
    assert!(elsewhere.path().is_none());
    assert!(platform.open_file(&elsewhere, Access::Read).is_err());
    Ok(())
}
