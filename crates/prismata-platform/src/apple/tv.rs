//! An Apple TV: what the remote moves between, what `VoiceOver` reads, and the
//! system's own screen for typing (design 08 §3 and §4).
//!
//! The system moves the focus here, between objects that say they take it, and
//! `VoiceOver` follows that focus. `AccessKit`'s adapter has objects that do not
//! (S-03), so the library has its own: each thing on the screen is one object,
//! which the focus comes to and which is read. The library's own focus follows
//! the system's, and leads it where a dialog opens or a view asks for it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use accesskit_consumer::{FilterResult, NodeRef, Tree, TreeChangeHandler, common_filter};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObject, NSSet, NSString};
use objc2_ui_kit::{
    NSObjectUIAccessibility, NSObjectUIAccessibilityAction, NSObjectUIAccessibilityContainer,
    UIAccessibilityContainerType, UIAccessibilityConvertFrameToScreenCoordinates,
    UIAccessibilityElement, UIAccessibilityTraitAdjustable, UIAccessibilityTraitButton,
    UIAccessibilityTraitHeader, UIAccessibilityTraitImage, UIAccessibilityTraitNone,
    UIAccessibilityTraitNotEnabled, UIAccessibilityTraitSelected, UIAccessibilityTraitStaticText,
    UIAccessibilityTraitUpdatesFrequently, UIAccessibilityTraits, UIFocusAnimationCoordinator,
    UIFocusEnvironment, UIFocusItem, UIFocusItemContainer, UIFocusUpdateContext, UIPress,
    UIPressType, UIPressesEvent, UITextField, UITextFieldDelegate, UITextFieldDidEndEditingReason,
    UIView,
};
use prismata_a11y::Source;
use prismata_a11y::accesskit::{
    Action, ActionData, ActionRequest, CustomAction, NodeId, Role, TreeId,
};
use prismata_text::{Change, Typing};

/// What a bridge asks of whoever has the window.
pub trait TvKeys {
    /// A button of the remote. Returns whether it meant something: Back with
    /// nothing to go back from is the system's, and leaves the application.
    fn press(&self, button: UIPressType, down: bool) -> bool;

    /// A remote has hold of something, and the arrows are its own.
    fn holds(&self) -> bool;

    /// Something was done, and a frame is to be drawn.
    fn changed(&self);
}

/// One thing on the screen.
struct Thing {
    id: Cell<NodeId>,
    frame: Cell<CGRect>,
    /// The focus comes to it.
    takes: Cell<bool>,
    /// It holds others, and is not read itself.
    holds: Cell<bool>,
    list: Cell<bool>,
    /// What can be done with it by name.
    acts: RefCell<Vec<CustomAction>>,
    view: Weak<TvView>,
}

define_class!(
    // SAFETY: a subclass of an element made to be subclassed, with no `Drop`.
    #[unsafe(super(UIAccessibilityElement))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Thing]
    struct Item;

    // SAFETY: nothing is asked of one but what the class above does already.
    unsafe impl NSObjectProtocol for Item {}

    impl Item {
        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            !self.ivars().holds.get()
        }

        #[unsafe(method(accessibilityContainerType))]
        fn container(&self) -> UIAccessibilityContainerType {
            match (self.ivars().holds.get(), self.ivars().list.get()) {
                (true, true) => UIAccessibilityContainerType::List,
                (true, false) => UIAccessibilityContainerType::SemanticGroup,
                _ => UIAccessibilityContainerType::None,
            }
        }

        #[unsafe(method(accessibilityFrame))]
        fn on_screen(&self) -> CGRect {
            let thing = self.ivars();
            let view = thing.view.load();
            view.map_or(CGRect::ZERO, |view| {
                UIAccessibilityConvertFrameToScreenCoordinates(thing.frame.get(), &view)
            })
        }

        #[unsafe(method(accessibilityActivate))]
        fn activate(&self) -> bool {
            self.asks(Action::Click, None)
        }

        #[unsafe(method(accessibilityIncrement))]
        fn more(&self) {
            self.asks(Action::Increment, None);
        }

        #[unsafe(method(accessibilityDecrement))]
        fn less(&self) {
            self.asks(Action::Decrement, None);
        }
    }

    // SAFETY: each has the type it asks for.
    unsafe impl UIFocusEnvironment for Item {
        #[unsafe(method_id(preferredFocusEnvironments))]
        fn preferred(&self) -> Retained<NSArray<ProtocolObject<dyn UIFocusEnvironment>>> {
            NSArray::new()
        }

        #[unsafe(method_id(parentFocusEnvironment))]
        fn parent(&self) -> Option<Retained<ProtocolObject<dyn UIFocusEnvironment>>> {
            self.ivars().view.load().map(ProtocolObject::from_retained)
        }

        #[unsafe(method_id(focusItemContainer))]
        fn inside(&self) -> Option<Retained<ProtocolObject<dyn UIFocusItemContainer>>> {
            None
        }

        #[unsafe(method(setNeedsFocusUpdate))]
        fn needs_update(&self) {}

        #[unsafe(method(updateFocusIfNeeded))]
        fn update(&self) {}

        #[unsafe(method(shouldUpdateFocusInContext:))]
        fn should_update(&self, _: &UIFocusUpdateContext) -> bool {
            true
        }

        #[unsafe(method(didUpdateFocusInContext:withAnimationCoordinator:))]
        fn updated(&self, _: &UIFocusUpdateContext, _: &UIFocusAnimationCoordinator) {}
    }

    // SAFETY: each has the type it asks for.
    unsafe impl UIFocusItem for Item {
        #[unsafe(method(canBecomeFocused))]
        fn takes_focus(&self) -> bool {
            self.ivars().takes.get()
        }

        #[unsafe(method(frame))]
        fn frame(&self) -> CGRect {
            self.ivars().frame.get()
        }
    }
);

impl Item {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(view: &TvView, id: NodeId) -> Retained<Self> {
        let this = Self::alloc(view.mtm()).set_ivars(Thing {
            id: Cell::new(id),
            frame: Cell::new(CGRect::ZERO),
            takes: Cell::new(false),
            holds: Cell::new(false),
            list: Cell::new(false),
            acts: RefCell::default(),
            view: Weak::new(view),
        });
        // SAFETY: the element's own initialiser, with the view it is on.
        unsafe { msg_send![super(this), initWithAccessibilityContainer: view] }
    }

    fn asks(&self, action: Action, data: Option<ActionData>) -> bool {
        let view = self.ivars().view.load();
        view.is_some_and(|view| view.asks(self.ivars().id.get(), action, data))
    }
}

struct Seen {
    source: Rc<dyn Source>,
    typing: Rc<dyn Typing>,
    keys: Rc<dyn TvKeys>,
    tree: RefCell<Option<Tree>>,
    /// Everything there is, by name, and in the order it is read.
    items: RefCell<Vec<Retained<Item>>>,
    /// What the library has the focus on, and has told the system.
    led: Cell<Option<NodeId>>,
    /// Opens the system's own screen for typing. It is never seen.
    field: RefCell<Option<Retained<UITextField>>>,
    /// The field that is typed in there.
    typed: Cell<Option<u64>>,
    /// The buttons that are down and meant something. Letting go of one is no
    /// more the system's than pressing it was: it would leave the application
    /// after Back closed a dialog.
    down: RefCell<Vec<UIPressType>>,
}

define_class!(
    // SAFETY: `UIView` allows subclasses; this one overrides what is meant to be,
    // and has no `Drop`.
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Seen]
    struct TvView;

    // SAFETY: nothing is asked of one but what `UIView` does already.
    unsafe impl NSObjectProtocol for TvView {}

    impl TvView {
        #[unsafe(method(canBecomeFocused))]
        fn takes_focus(&self) -> bool {
            false
        }

        #[unsafe(method_id(focusItemsInRect:))]
        fn focus_items(&self, room: CGRect) -> Retained<NSArray<ProtocolObject<dyn UIFocusItem>>> {
            let items = self.ivars().items.borrow();
            let near = items.iter().filter(|i| {
                i.ivars().takes.get() && meet(i.ivars().frame.get(), room)
            });
            let near = near.cloned().map(ProtocolObject::from_retained);
            NSArray::from_retained_slice(&near.collect::<Vec<_>>())
        }

        #[unsafe(method_id(preferredFocusEnvironments))]
        fn preferred(&self) -> Retained<NSArray<ProtocolObject<dyn UIFocusEnvironment>>> {
            let to = self.ivars().led.get().and_then(|id| self.item(id));
            let to = to.map(ProtocolObject::from_retained);
            NSArray::from_retained_slice(&to.into_iter().collect::<Vec<_>>())
        }

        #[unsafe(method(shouldUpdateFocusInContext:))]
        fn should_update(&self, _: &UIFocusUpdateContext) -> bool {
            !self.ivars().keys.holds()
        }

        #[unsafe(method(didUpdateFocusInContext:withAnimationCoordinator:))]
        fn updated(&self, context: &UIFocusUpdateContext, _: &UIFocusAnimationCoordinator) {
            self.follow(context);
        }

        // What the middle button does on a field, for a probe with no remote.
        #[unsafe(method(prismataOpenField))]
        fn open(&self) {
            self.open_field();
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.pressed(presses, true) {
                // SAFETY: the class above answers it.
                let _: () =
                    unsafe { msg_send![super(self), pressesBegan: presses, withEvent: event] };
            }
        }

        #[unsafe(method(pressesEnded:withEvent:))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.pressed(presses, false) {
                // SAFETY: the class above answers it.
                let _: () =
                    unsafe { msg_send![super(self), pressesEnded: presses, withEvent: event] };
            }
        }
    }

    // SAFETY: each has the type it asks for.
    unsafe impl UITextFieldDelegate for TvView {
        #[unsafe(method(textFieldDidEndEditing:reason:))]
        fn typed(&self, field: &UITextField, why: UITextFieldDidEndEditingReason) {
            self.came_back(field, why == UITextFieldDidEndEditingReason::Committed);
        }
    }
);

// SAFETY: a `UIView` is one, and what differs is overridden above.
#[allow(unsafe_code, reason = "what every view is")]
unsafe impl UIFocusEnvironment for TvView {}

/// Whether two rectangles have any place in common.
fn meet(a: CGRect, b: CGRect) -> bool {
    let over = |a: f64, long: f64, b: f64, wide: f64| a < b + wide && a + long > b;
    over(a.origin.x, a.size.width, b.origin.x, b.size.width)
        && over(a.origin.y, a.size.height, b.origin.y, b.size.height)
}

struct Quiet;

impl TreeChangeHandler for Quiet {
    fn node_added(&mut self, _: &NodeRef<'_>) {}
    fn node_updated(&mut self, _: &NodeRef<'_>, _: &NodeRef<'_>) {}
    fn focus_moved(&mut self, _: Option<&NodeRef<'_>>, _: Option<&NodeRef<'_>>) {}
    fn node_removed(&mut self, _: &NodeRef<'_>) {}
}

/// Whether a thing only holds others, which are read one by one.
fn only_holds(node: &NodeRef<'_>) -> bool {
    !node.is_text_input()
        && !node.supports_action(Action::Click, &common_filter)
        && node.filtered_children(&common_filter).next().is_some()
}

impl TvView {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(
        source: Rc<dyn Source>,
        typing: Rc<dyn Typing>,
        keys: Rc<dyn TvKeys>,
        frame: CGRect,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Seen {
            source,
            typing,
            keys,
            tree: RefCell::default(),
            items: RefCell::default(),
            led: Cell::new(None),
            field: RefCell::default(),
            typed: Cell::new(None),
            down: RefCell::default(),
        });
        // SAFETY: `UIView`'s own initialiser.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let field = UITextField::new(main);
        field.setAlpha(0.0);
        field.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        view.addSubview(&field);
        *view.ivars().field.borrow_mut() = Some(field);
        view
    }

    fn item(&self, id: NodeId) -> Option<Retained<Item>> {
        let items = self.ivars().items.borrow();
        items.iter().find(|i| i.ivars().id.get() == id).cloned()
    }

    fn asks(&self, target_node: NodeId, action: Action, data: Option<ActionData>) -> bool {
        let seen = self.ivars();
        let can = seen.tree.borrow().as_ref().is_some_and(|tree| {
            let node = tree
                .state()
                .node_by_tree_local_id(target_node, TreeId::ROOT);
            node.is_some_and(|n| n.supports_action(action, &common_filter))
        });
        if can {
            seen.source.act(&ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node,
                data,
            });
            seen.keys.changed();
        }
        can
    }

    /// The system moved the focus.
    fn follow(&self, context: &UIFocusUpdateContext) {
        let next: Option<Retained<ProtocolObject<dyn UIFocusItem>>> = context.nextFocusedItem();
        let next: Option<Retained<AnyObject>> = next.map(Into::into);
        let next = next.and_then(|n| n.downcast::<Item>().ok());
        if let Some(id) = next.map(|n| n.ivars().id.get())
            && self.ivars().led.replace(Some(id)) != Some(id)
        {
            self.asks(id, Action::Focus, None);
        }
    }

    fn pressed(&self, presses: &NSSet<UIPress>, down: bool) -> bool {
        let seen = self.ivars();
        let mut all = true;
        let mut opens = false;
        for press in presses {
            let button = press.r#type();
            let handled = seen.keys.press(button, down);
            let mut meant = handled;
            let mut held = seen.down.borrow_mut();
            if !down && let Some(at) = held.iter().position(|b| *b == button) {
                held.remove(at);
                meant = true;
            }
            // A field is opened by the middle button and not by passing over it.
            if !handled && button == UIPressType::Select && seen.typing.entry().is_some() {
                opens = !down;
                meant = true;
            }
            if down && meant {
                held.push(button);
            }
            all &= meant;
        }
        if opens {
            self.open_field();
        }
        all
    }

    /// Opens the system's screen for typing, with what is in the field.
    fn open_field(&self) {
        let seen = self.ivars();
        let (entry, now) = (seen.typing.entry(), seen.typing.standing());
        let (Some(entry), Some(now)) = (entry, now) else {
            return;
        };
        if entry.read_only {
            return;
        }
        let Some(field) = seen.field.borrow().clone() else {
            return;
        };
        // What there is of a password is not given out, so it is typed anew.
        let words = if entry.secret {
            String::new()
        } else {
            seen.typing.words(0..now.length)
        };
        field.setText(Some(&NSString::from_str(&words)));
        super::touch_words::set_up(&field, entry);
        seen.typed.set(Some(now.field));
        field.becomeFirstResponder();
    }

    fn came_back(&self, field: &UITextField, kept: bool) {
        let seen = self.ivars();
        let was = seen.typed.take();
        let still = seen.typing.standing().map(|s| s.field);
        // It may be gone, or another may have the focus: then it is nobody's.
        if kept && was.is_some() && was == still {
            let words = field.text().map_or_default(|w| w.to_string());
            seen.typing.change(Change::Insert {
                words,
                over: Some(0..usize::MAX),
            });
            seen.keys.changed();
        }
    }

    fn frame_now(&self) {
        let seen = self.ivars();
        seen.source.set_scale(1.0);
        let told = seen.source.changes();
        {
            let mut tree = seen.tree.borrow_mut();
            match (&mut *tree, told.update) {
                (Some(tree), Some(update)) => {
                    tree.update_and_process_changes(update, &mut Quiet);
                }
                (tree @ None, Some(update)) if update.tree.is_some() => {
                    *tree = Some(Tree::new(update, true));
                }
                (None, _) => {
                    if let Some(update) = seen.source.whole() {
                        *tree = Some(Tree::new(update, true));
                    }
                }
                (Some(_), None) => {}
            }
        }
        let focus = self.arrange();
        for announcement in told.say {
            super::spoken::say(&announcement);
        }
        // Where the library put the focus itself, the system goes too.
        if focus.is_some() && seen.led.replace(focus) != focus {
            self.setNeedsFocusUpdate();
            self.updateFocusIfNeeded();
        }
    }

    /// Makes the things anew that are other than they were. Returns what the
    /// library has the focus on.
    fn arrange(&self) -> Option<NodeId> {
        let seen = self.ivars();
        let tree = seen.tree.borrow();
        let state = tree.as_ref()?.state();
        let mut old: HashMap<NodeId, Retained<Item>> = HashMap::new();
        for item in seen.items.take() {
            old.insert(item.ivars().id.get(), item);
        }
        let mut all = Vec::new();
        let root = state.root();
        let top = root.filtered_children(&common_filter);
        let top: Vec<_> = top.map(|n| self.thing(&n, &mut old, &mut all)).collect();
        *seen.items.borrow_mut() = all;
        hold(self, &top, self.mtm());
        let focus = state.focus()?;
        (common_filter(&focus) == FilterResult::Include && !focus.is_root())
            .then(|| focus.locate().0)
    }

    fn thing(
        &self,
        node: &NodeRef<'_>,
        old: &mut HashMap<NodeId, Retained<Item>>,
        all: &mut Vec<Retained<Item>>,
    ) -> Retained<Item> {
        let id = node.locate().0;
        let item = old.remove(&id).unwrap_or_else(|| Item::new(self, id));
        let thing = item.ivars();
        let bounds = node.bounding_box().unwrap_or_default();
        thing.frame.set(CGRect::new(
            CGPoint::new(bounds.x0, bounds.y0),
            CGSize::new(bounds.width(), bounds.height()),
        ));
        thing
            .takes
            .set(node.supports_action(Action::Focus, &common_filter));
        let holds = only_holds(node);
        thing.holds.set(holds);
        let lists = [Role::List, Role::ListBox, Role::Menu, Role::TabList];
        thing.list.set(lists.contains(&node.role()));
        let words = |words: Option<String>| words.map(|w| NSString::from_str(&w));
        let label = if node.label_comes_from_value() {
            node.value()
        } else {
            node.label()
        };
        item.setAccessibilityLabel(words(label).as_deref());
        let value = (!node.label_comes_from_value()).then(|| node.value());
        item.setAccessibilityValue(words(value.flatten()).as_deref());
        item.setAccessibilityHint(words(node.description()).as_deref());
        item.setAccessibilityTraits(self.traits(node));
        let acts = node.data().custom_actions();
        if *thing.acts.borrow() != acts {
            acts.clone_into(&mut thing.acts.borrow_mut());
            let view = Weak::new(self);
            let does: Rc<dyn Fn(i32)> = Rc::new(move |which| {
                if let Some(view) = view.load() {
                    let asks = super::named::request(id, which);
                    view.asks(id, asks.action, asks.data);
                }
            });
            let acts = super::named::list(acts, &does, self.mtm());
            item.setAccessibilityCustomActions(Some(&acts), self.mtm());
        }
        all.push(item.clone());
        if holds {
            let inside = node.filtered_children(&common_filter);
            let inside: Vec<_> = inside.map(|n| self.thing(&n, old, all)).collect();
            hold(&item, &inside, self.mtm());
        } else {
            hold(&item, &[], self.mtm());
        }
        item
    }

    #[allow(unsafe_code, reason = "UIKit's own names")]
    fn traits(&self, node: &NodeRef<'_>) -> UIAccessibilityTraits {
        // SAFETY: constants of every tvOS.
        unsafe {
            let mut traits = match node.role() {
                Role::Heading => UIAccessibilityTraitHeader,
                Role::Image => UIAccessibilityTraitImage,
                Role::Label => UIAccessibilityTraitStaticText,
                Role::Status | Role::ProgressIndicator => UIAccessibilityTraitUpdatesFrequently,
                // What the system itself calls one of its own.
                _ if node.is_text_input() => {
                    let field = self.ivars().field.borrow();
                    field.as_ref().map_or(UIAccessibilityTraitNone, |f| {
                        f.accessibilityTraits(self.mtm())
                    })
                }
                _ if node.supports_action(Action::Click, &common_filter) => {
                    UIAccessibilityTraitButton
                }
                _ => UIAccessibilityTraitNone,
            };
            if node.is_selected() == Some(true) {
                traits |= UIAccessibilityTraitSelected;
            }
            if node.is_disabled() {
                traits |= UIAccessibilityTraitNotEnabled;
            }
            if node.supports_increment(&common_filter) {
                traits |= UIAccessibilityTraitAdjustable;
            }
            traits
        }
    }
}

/// Says what is read in something, one by one. Nothing where that is nothing.
#[allow(unsafe_code, reason = "a list of objects of any kind")]
fn hold(object: &NSObject, items: &[Retained<Item>], main: MainThreadMarker) {
    let items: Vec<Retained<AnyObject>> = items.iter().cloned().map(Into::into).collect();
    let items = (!items.is_empty()).then(|| NSArray::from_retained_slice(&items));
    // SAFETY: each is an element that is read.
    unsafe { object.setAccessibilityElements(items.as_deref(), main) };
}

/// An Apple TV's focus, screen reader and keyboard, for one window.
pub struct TvBridge {
    view: Retained<TvView>,
}

impl core::fmt::Debug for TvBridge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TvBridge").finish_non_exhaustive()
    }
}

impl TvBridge {
    /// Lets a remote, `VoiceOver` and the system's keyboard work what `source`
    /// and `typing` have, over `above`, which is what the library draws in.
    #[must_use]
    pub fn new(
        above: &UIView,
        source: Rc<dyn Source>,
        typing: Rc<dyn Typing>,
        keys: Rc<dyn TvKeys>,
        main: MainThreadMarker,
    ) -> Self {
        let view = TvView::new(source, typing, keys, above.bounds(), main);
        above.addSubview(&view);
        Self { view }
    }

    /// The view that the focus moves in.
    #[must_use]
    pub fn view(&self) -> &UIView {
        &self.view
    }

    /// Tells the system what the last frame changed. A host calls this after
    /// each.
    pub fn frame(&self) {
        let above = self.view.superview_bounds();
        if let Some(bounds) = above {
            self.view.setFrame(bounds);
        }
        self.view.frame_now();
    }
}

impl TvView {
    #[allow(unsafe_code, reason = "a property of the view that it lies on")]
    fn superview_bounds(&self) -> Option<CGRect> {
        self.superview().map(|above| above.bounds())
    }
}

impl Drop for TvBridge {
    fn drop(&mut self) {
        self.view.removeFromSuperview();
    }
}
