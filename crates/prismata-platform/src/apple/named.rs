//! What can be done with something by its name: "Remove", where a finger would
//! swipe (design 08 §2).
//!
//! `AccessKit`'s adapters do not pass these on. Each gives its objects the
//! names that the library gave its nodes, so the object is found by that and
//! given the system's own list of actions, which `VoiceOver` offers.

use std::rc::Rc;

use block2::RcBlock;
#[cfg(target_os = "macos")]
use objc2::AnyThread;
use objc2::MainThreadMarker;
#[cfg(not(target_os = "macos"))]
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::Bool;
#[cfg(not(target_os = "tvos"))]
use objc2::{msg_send, runtime::AnyObject};
use objc2_foundation::{NSArray, NSString};
use prismata_a11y::accesskit::{Action, ActionData, ActionRequest, CustomAction, NodeId, TreeId};
#[cfg(not(target_os = "tvos"))]
use {prismata_a11y::Source, std::collections::HashMap};

#[cfg(target_os = "macos")]
use objc2_app_kit::NSAccessibilityCustomAction as Act;
#[cfg(not(target_os = "macos"))]
use objc2_ui_kit::UIAccessibilityCustomAction as Act;

/// What is asked for when the action of that number is chosen on a node.
pub(super) fn request(target_node: NodeId, which: i32) -> ActionRequest {
    ActionRequest {
        action: Action::CustomAction,
        target_tree: TreeId::ROOT,
        target_node,
        data: Some(ActionData::CustomAction(which)),
    }
}

/// The system's own list of them. `does` is called with the number of the one
/// that is chosen.
pub(super) fn list(
    acts: &[CustomAction],
    does: &Rc<dyn Fn(i32)>,
    main: MainThreadMarker,
) -> Retained<NSArray<Act>> {
    #[cfg(target_os = "macos")]
    let _ = main;
    let acts = acts.iter().map(|act| {
        let (does, which) = (Rc::clone(does), act.id);
        let name = NSString::from_str(&act.description);
        #[cfg(target_os = "macos")]
        {
            let block = RcBlock::new(move || {
                does(which);
                Bool::YES
            });
            Act::initWithName_handler(Act::alloc(), &name, Some(&block))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let block = RcBlock::new(move |_| {
                does(which);
                Bool::YES
            });
            #[allow(unsafe_code, reason = "UIKit takes the block by its pointer")]
            // SAFETY: a live block, which the action copies.
            unsafe {
                Act::initWithName_actionHandler(Act::alloc(main), &name, RcBlock::as_ptr(&block))
            }
        }
    });
    NSArray::from_retained_slice(&acts.collect::<Vec<_>>())
}

/// Gives the adapter's objects on `view` what can be done with them by name.
/// Those that have it already are left as they are: a person may be choosing.
#[cfg(not(target_os = "tvos"))]
pub(super) fn give(
    view: &AnyObject,
    source: &Rc<dyn Source>,
    changed: &Rc<dyn Fn()>,
    main: MainThreadMarker,
) {
    let named = source.named().into_iter();
    let mut wanted: HashMap<String, NodeId> = named.map(|id| (id.0.to_string(), id)).collect();
    let mut waiting = inside(view);
    while let Some(object) = waiting.pop() {
        if wanted.is_empty() {
            break;
        }
        waiting.extend(inside(&object));
        let Some(id) = identifier(&object).and_then(|name| wanted.remove(&name)) else {
            continue;
        };
        let Some(node) = source.node(id) else {
            continue;
        };
        let acts = node.custom_actions();
        let new = acts.iter().map(|act| act.description.clone());
        if names(&object).is_some_and(|now| now.into_iter().eq(new)) {
            continue;
        }
        let (source, changed) = (Rc::clone(source), Rc::clone(changed));
        let does: Rc<dyn Fn(i32)> = Rc::new(move |which| {
            source.act(&request(id, which));
            changed();
        });
        let acts = list(acts, &does, main);
        #[cfg(target_os = "macos")]
        answering::for_actions(&object);
        #[allow(unsafe_code, reason = "a property that every element has")]
        // SAFETY: an object of the adapter's, which is an accessibility element,
        // and a list of the class that the property has.
        unsafe {
            let _: () = msg_send![&*object, setAccessibilityCustomActions: &*acts];
        }
    }
}

/// The names of what an object has already.
#[cfg(not(target_os = "tvos"))]
#[allow(unsafe_code, reason = "a property that every element has")]
fn names(object: &AnyObject) -> Option<Vec<String>> {
    // SAFETY: as where it is set.
    let acts: Option<Retained<NSArray<Act>>> =
        unsafe { msg_send![object, accessibilityCustomActions] };
    let name = |act: Retained<Act>| {
        // SAFETY: every action has a name.
        let name: Retained<NSString> = unsafe { msg_send![&*act, name] };
        name.to_string()
    };
    acts.map(|acts| acts.to_vec().into_iter().map(name).collect())
}

#[cfg(not(target_os = "tvos"))]
#[allow(unsafe_code, reason = "a property that every element has")]
fn identifier(object: &AnyObject) -> Option<String> {
    // SAFETY: an object of the adapter's, which answers it.
    let name: Option<Retained<NSString>> = unsafe { msg_send![object, accessibilityIdentifier] };
    name.map(|name| name.to_string())
}

#[cfg(not(target_os = "tvos"))]
#[allow(unsafe_code, reason = "a property that every element has")]
fn inside(object: &AnyObject) -> Vec<Retained<AnyObject>> {
    #[cfg(target_os = "macos")]
    // SAFETY: the view or an object of the adapter's: both answer it.
    let inside: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![object, accessibilityChildren] };
    #[cfg(not(target_os = "macos"))]
    // SAFETY: the same.
    let inside: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![object, accessibilityElements] };
    inside.map_or_default(|inside| inside.to_vec())
}

/// On a Mac the adapter's objects say which questions they answer, and this is
/// not among them. So an object that has actions is made one of a class that
/// says yes to it, as the adapter does with the view itself.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "a class made while the program runs")]
mod answering {
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{msg_send, sel};

    /// The adapter's class, and the one made of it.
    static CLASSES: OnceLock<Option<(&AnyClass, &AnyClass)>> = OnceLock::new();

    extern "C-unwind" fn allows(this: &AnyObject, _: Sel, asked: Sel) -> Bool {
        let Some(Some((adapter, _))) = CLASSES.get() else {
            return Bool::NO;
        };
        if asked == sel!(accessibilityCustomActions) {
            return Bool::YES;
        }
        // SAFETY: the class above answers it, and is what this one was made of.
        unsafe { msg_send![super(this, adapter), isAccessibilitySelectorAllowed: asked] }
    }

    pub(super) fn for_actions(object: &AnyObject) {
        let class = object.class();
        let classes = CLASSES.get_or_init(|| {
            let mut made = ClassBuilder::new(c"PrismataNamedElement", class)?;
            // SAFETY: the types are those of the method it takes the place of.
            unsafe {
                made.add_method(
                    sel!(isAccessibilitySelectorAllowed:),
                    allows as extern "C-unwind" fn(_, _, _) -> _,
                );
            }
            Some((class, made.register()))
        });
        if let Some((adapter, made)) = classes
            && std::ptr::eq(class, *adapter)
        {
            // SAFETY: the new class adds no storage to the object's own.
            unsafe { AnyObject::set_class(object, made) };
        }
    }
}
