//! The Mac's menu bar.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEventModifierFlags, NSMenu,
    NSMenuItem,
};
use objc2_foundation::{NSInteger, NSString};

use crate::menus::{
    Action, Chosen, Key, Menu, MenuItem, MenuRole, Shortcut, SystemAction, SystemMenus,
};
use crate::service::Refusal;

struct Told {
    chosen: Chosen,
    ids: RefCell<Vec<u64>>,
}

define_class!(
    // SAFETY: `NSObject` asks nothing of a subclass, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Told]
    struct Target;

    impl Target {
        // A menu item's action takes the item and gives nothing back.
        #[unsafe(method(prismataChose:))]
        fn chose(&self, item: &NSMenuItem) {
            let told = self.ivars();
            let id = usize::try_from(item.tag())
                .ok()
                .and_then(|i| told.ids.borrow().get(i).copied());
            if let Some(id) = id {
                (told.chosen)(id);
            }
        }
    }
);

impl Target {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(chosen: Chosen, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Told {
            chosen,
            ids: RefCell::default(),
        });
        // SAFETY: `NSObject`'s own initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

/// The Mac's menu bar.
pub struct MacMenus {
    main: MainThreadMarker,
    // A menu item does not keep its target.
    target: RefCell<Option<Retained<Target>>>,
}

impl core::fmt::Debug for MacMenus {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MacMenus").finish_non_exhaustive()
    }
}

impl MacMenus {
    /// On the main thread, the menu bar; elsewhere, nothing.
    #[must_use]
    pub fn new() -> Option<Self> {
        MainThreadMarker::new().map(|main| Self {
            main,
            target: RefCell::default(),
        })
    }

    fn menu(&self, menu: &Menu, target: &Target) -> Retained<NSMenu> {
        let built = NSMenu::initWithTitle(self.main.alloc(), &NSString::from_str(&menu.label));
        // Whether an action can be chosen is the application's to say.
        built.setAutoenablesItems(false);
        for item in &menu.items {
            built.addItem(&self.item(item, target));
        }
        let app = NSApplication::sharedApplication(self.main);
        match menu.role {
            Some(MenuRole::Windows) => app.setWindowsMenu(Some(&built)),
            Some(MenuRole::Help) => app.setHelpMenu(Some(&built)),
            Some(MenuRole::Services) => app.setServicesMenu(Some(&built)),
            None => {}
        }
        built
    }

    fn item(&self, item: &MenuItem, target: &Target) -> Retained<NSMenuItem> {
        match item {
            MenuItem::Separator => NSMenuItem::separatorItem(self.main),
            MenuItem::Menu(menu) => {
                let holder = self.row(&menu.label, None, None);
                holder.setSubmenu(Some(&self.menu(menu, target)));
                holder
            }
            MenuItem::System(what, label) => {
                let (action, shortcut) = system(*what);
                // No target: the system finds the one that answers.
                self.row(label, Some(action), shortcut)
            }
            MenuItem::Action(action) => self.action(action, target),
        }
    }

    fn action(&self, action: &Action, target: &Target) -> Retained<NSMenuItem> {
        let row = self.row(&action.label, Some(sel!(prismataChose:)), action.shortcut);
        let mut ids = target.ivars().ids.borrow_mut();
        row.setTag(NSInteger::try_from(ids.len()).unwrap_or(NSInteger::MAX));
        ids.push(action.id);
        row.setEnabled(action.enabled);
        row.setState(if action.checked {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        let to: &AnyObject = target;
        // SAFETY: the target answers `prismataChose:`, and `MacMenus` keeps it
        // for as long as the menu is in the bar.
        #[allow(unsafe_code, reason = "naming the item's own target")]
        unsafe {
            row.setTarget(Some(to));
        }
        row
    }

    fn row(
        &self,
        label: &str,
        action: Option<Sel>,
        shortcut: Option<Shortcut>,
    ) -> Retained<NSMenuItem> {
        let key = shortcut.map_or_else(String::new, |s| key(s.key));
        // SAFETY: each action passed here takes one object, the item.
        #[allow(unsafe_code, reason = "making a menu item with an action")]
        let row = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                self.main.alloc(),
                &NSString::from_str(label),
                action,
                &NSString::from_str(&key),
            )
        };
        if let Some(s) = shortcut {
            let mut held = NSEventModifierFlags::empty();
            held.set(NSEventModifierFlags::Command, s.primary);
            held.set(NSEventModifierFlags::Shift, s.shift);
            held.set(NSEventModifierFlags::Option, s.alt);
            held.set(NSEventModifierFlags::Control, s.control);
            row.setKeyEquivalentModifierMask(held);
        }
        row
    }
}

impl SystemMenus for MacMenus {
    fn set(&self, menus: &[Menu], chosen: Chosen) -> Result<(), Refusal> {
        let target = Target::new(chosen, self.main);
        let bar = NSMenu::initWithTitle(self.main.alloc(), &NSString::new());
        for menu in menus {
            bar.addItem(&self.item(&MenuItem::Menu(menu.clone()), &target));
        }
        NSApplication::sharedApplication(self.main).setMainMenu(Some(&bar));
        // The old target goes only once nothing in the bar names it.
        self.target.replace(Some(target));
        Ok(())
    }
}

/// The system's own action, and the shortcut every Mac application gives it.
fn system(what: SystemAction) -> (Sel, Option<Shortcut>) {
    let command = |c| Some(Shortcut::primary(Key::Character(c)));
    match what {
        SystemAction::About => (sel!(orderFrontStandardAboutPanel:), None),
        SystemAction::Hide => (sel!(hide:), command('h')),
        SystemAction::HideOthers => (
            sel!(hideOtherApplications:),
            command('h').map(|s| Shortcut { alt: true, ..s }),
        ),
        SystemAction::ShowAll => (sel!(unhideAllApplications:), None),
        SystemAction::Minimise => (sel!(performMiniaturize:), command('m')),
        SystemAction::Zoom => (sel!(performZoom:), None),
        SystemAction::BringAllToFront => (sel!(arrangeInFront:), None),
    }
}

/// The character `AppKit` knows a key by.
fn key(key: Key) -> String {
    // `AppKit`'s names for keys that give no character (`NSEvent.h`).
    const UP: u32 = 0xF700;
    const FUNCTION: u32 = 0xF704;
    const DELETE: u32 = 0xF728;
    let code = match key {
        // A capital would ask for Shift a second time.
        Key::Character(c) => return c.to_lowercase().collect(),
        Key::Enter => u32::from('\r'),
        Key::Escape => 0x1B,
        Key::Backspace => 0x08,
        Key::Delete => DELETE,
        Key::Up => UP,
        Key::Down => UP.saturating_add(1),
        Key::Left => UP.saturating_add(2),
        Key::Right => UP.saturating_add(3),
        Key::Function(n) => FUNCTION.saturating_add(u32::from(n.saturating_sub(1))),
    };
    char::from_u32(code).map_or_else(String::new, String::from)
}
