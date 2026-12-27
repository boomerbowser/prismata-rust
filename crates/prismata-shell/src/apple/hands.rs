//! What a finger, a pencil, a mouse and a hardware keyboard do on an iPhone and an
//! iPad, in the library's words.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_foundation::NSArray;
use objc2_ui_kit::{
    UIEvent, UIEventButtonMask, UIGestureRecognizerState, UIHoverGestureRecognizer,
    UIKeyModifierFlags, UIPanGestureRecognizer, UIPress, UIScrollTypeMask, UITouch, UITouchPhase,
    UITouchType,
};
use prismata_ui::input::{
    Button, Modifiers, Phase, PointerEvent, PointerKind, WheelEvent, WheelPhase,
};
use prismata_ui::{InputEvent, KeyEvent};

use super::HostView;
use crate::usage;

fn modifiers(flags: UIKeyModifierFlags) -> Modifiers {
    Modifiers {
        shift: flags.contains(UIKeyModifierFlags::Shift),
        control: flags.contains(UIKeyModifierFlags::Control),
        alt: flags.contains(UIKeyModifierFlags::Alternate),
        meta: flags.contains(UIKeyModifierFlags::Command),
    }
}

/// A key of a keyboard. Nothing for a press that is none.
pub(super) fn press(press: &UIPress, down: bool, main: MainThreadMarker) -> Option<KeyEvent> {
    let key = press.key(main)?;
    let code = u16::try_from(key.keyCode().0).ok()?;
    let with = modifiers(key.modifierFlags());
    // With a modifier a shortcut is meant, and not what the two together write.
    let writes = if with.control || with.alt || with.meta {
        key.charactersIgnoringModifiers()
    } else {
        key.characters()
    };
    let writes = writes.to_string();
    let mut letters = writes.chars();
    let letter = letters.next().filter(|_| letters.next().is_none());
    Some(KeyEvent {
        key: usage::key(code, letter),
        code: Some(code),
        down,
        repeat: false,
        with,
        remote: false,
    })
}

/// The number of a mouse, which has one. A finger's is where its touch is kept.
const MOUSE: u64 = 0;

pub(super) fn touch(view: &HostView, touch: &UITouch, event: Option<&UIEvent>) -> InputEvent {
    let at = touch.locationInView(Some(view));
    let kind = match touch.r#type() {
        UITouchType::Pencil => PointerKind::Pen,
        UITouchType::IndirectPointer => PointerKind::Mouse,
        _ => PointerKind::Touch,
    };
    let second = event.is_some_and(|e| e.buttonMask().contains(UIEventButtonMask::Secondary));
    let button = if second && kind == PointerKind::Mouse {
        Button::Secondary
    } else {
        Button::Primary
    };
    let phase = match touch.phase() {
        UITouchPhase::Began => Phase::Down(button),
        UITouchPhase::Ended => Phase::Up(button),
        UITouchPhase::Cancelled => Phase::Cancel,
        _ => Phase::Move,
    };
    let most = touch.maximumPossibleForce();
    let id = if kind == PointerKind::Mouse {
        MOUSE
    } else {
        u64::try_from(std::ptr::from_ref(touch).addr()).unwrap_or(u64::MAX)
    };
    InputEvent::Pointer(PointerEvent {
        id,
        kind,
        phase,
        x: at.x,
        y: at.y,
        pressure: (most > 0.0).then(|| touch.force() / most),
        with: event.map_or(Modifiers::NONE, |e| modifiers(e.modifierFlags())),
    })
}

/// A mouse that is over the window with nothing down.
pub(super) fn hover(view: &HostView, by: &UIHoverGestureRecognizer) -> InputEvent {
    let at = by.locationInView(Some(view));
    let over = matches!(
        by.state(),
        UIGestureRecognizerState::Ended
            | UIGestureRecognizerState::Cancelled
            | UIGestureRecognizerState::Failed
    );
    InputEvent::Pointer(PointerEvent {
        id: MOUSE,
        kind: PointerKind::Mouse,
        phase: if over { Phase::Leave } else { Phase::Move },
        x: at.x,
        y: at.y,
        pressure: None,
        with: modifiers(by.modifierFlags()),
    })
}

/// A wheel, or two fingers on a trackpad. The system says how far the content
/// goes, and the library how far the view does.
#[allow(unsafe_code, reason = "going back to nought after each")]
pub(super) fn scroll(view: &HostView, by: &UIPanGestureRecognizer) -> InputEvent {
    let at = by.locationInView(Some(view));
    let far = by.translationInView(Some(view));
    by.setTranslation_inView(objc2_core_foundation::CGPoint::ZERO, Some(view));
    let phase = match by.state() {
        UIGestureRecognizerState::Began => WheelPhase::Began,
        UIGestureRecognizerState::Changed => WheelPhase::Moved,
        _ => WheelPhase::Ended,
    };
    InputEvent::Wheel(WheelEvent {
        x: at.x,
        y: at.y,
        by_x: -far.x,
        by_y: -far.y,
        phase,
    })
}

/// Hears a mouse that hovers and what scrolls, which are no touches.
#[allow(unsafe_code, reason = "a target and its method")]
pub(super) fn listen(view: &Retained<HostView>, main: MainThreadMarker) {
    // SAFETY: the view has both methods, each with its recogniser, and a
    // recogniser does not keep its target.
    let (hovers, scrolls) = unsafe {
        (
            UIHoverGestureRecognizer::initWithTarget_action(
                UIHoverGestureRecognizer::alloc(main),
                Some(view),
                Some(sel!(hovers:)),
            ),
            UIPanGestureRecognizer::initWithTarget_action(
                UIPanGestureRecognizer::alloc(main),
                Some(view),
                Some(sel!(scrolls:)),
            ),
        )
    };
    scrolls.setAllowedScrollTypesMask(UIScrollTypeMask::All);
    // A finger that drags is the library's to follow.
    scrolls.setAllowedTouchTypes(&NSArray::new());
    view.addGestureRecognizer(&hovers);
    view.addGestureRecognizer(&scrolls);
}
