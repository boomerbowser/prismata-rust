//! The test platform: silent with nothing written, and as told otherwise.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use prismata_platform::service::{Item, Outcome};
use prismata_platform::{Capabilities, NullPlatform, Panel, Platform, Refusal, System};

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
    assert_eq!(platform.haptics().play("tap"), Err(Refusal::Unsupported));
    assert_eq!(platform.played(), Vec::<String>::new());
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
    let chosen = Outcome::Files(vec![PathBuf::from("/list.txt")]);
    platform.will_answer(Ok(chosen.clone()));
    assert_eq!(*ask(&platform, open()).borrow(), [Ok(chosen)]);
    assert_eq!(*ask(&platform, open()).borrow(), [Err(Refusal::Cancelled)]);
    assert_eq!(platform.opened(), [open(), open()]);
    assert_eq!(platform.haptics().play("tap"), Ok(()));
    assert_eq!(platform.played(), ["tap"]);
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
