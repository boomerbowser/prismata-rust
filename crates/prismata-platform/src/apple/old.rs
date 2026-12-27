//! Between the two versions of the Objective-C bindings.
//!
//! `accesskit_ios` 0.3 is built on an older one, and a view that `VoiceOver`
//! follows while a person types has to use that crate's own positions and
//! ranges. The objects are the same: only what Rust calls them differs. All of it
//! is here, to be taken out when the adapter moves on.
#![allow(unsafe_code, reason = "one object under two names")]

use std::ops::Range;

use accesskit_ios::{TextPosition, TextRange, TextSelectionRect, TextTokenizer};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CGRect;
use objc2_foundation::NSArray;
use objc2_foundation_old::MainThreadMarker;
use objc2_ui_kit::{
    UITextInputStringTokenizer, UITextInputTokenizer, UITextPosition, UITextRange,
    UITextSelectionRect,
};

use objc2_old::rc::Retained as Old;

fn older(_: objc2::MainThreadMarker) -> MainThreadMarker {
    // SAFETY: the newer marker is the same proof.
    unsafe { MainThreadMarker::new_unchecked() }
}

/// Holds an object under its newer name.
fn newer<T: objc2_old::Message, U: objc2::Message>(held: Old<T>) -> Retained<U> {
    let pointer: *mut U = Old::into_raw(held).cast();
    // SAFETY: each caller names the class that it is of, or one above it, and
    // the count of who holds it goes with the pointer, which is not null.
    unsafe { Retained::from_raw(pointer).unwrap_unchecked() }
}

/// A place in the words, in UTF-16.
pub(super) fn position(at: usize, main: objc2::MainThreadMarker) -> Retained<UITextPosition> {
    newer(TextPosition::new(older(main), at))
}

/// Where a position is. Nothing for one that is not the adapter's.
pub(super) fn place(position: &UITextPosition) -> Option<usize> {
    // SAFETY: the same class, under the older name.
    TextPosition::index(unsafe { &*std::ptr::from_ref(position).cast() })
}

/// A stretch of the words.
pub(super) fn range(stretch: Range<usize>, main: objc2::MainThreadMarker) -> Retained<UITextRange> {
    newer(TextRange::new(older(main), stretch))
}

/// Which stretch a range is. Nothing for one that is not the adapter's.
pub(super) fn stretch(range: &UITextRange) -> Option<Range<usize>> {
    // SAFETY: the same class, under the older name.
    TextRange::range(unsafe { &*std::ptr::from_ref(range).cast() })
}

/// What is drawn behind selected words, the first of them first.
pub(super) fn selection(
    rects: &[CGRect],
    main: objc2::MainThreadMarker,
) -> Retained<NSArray<UITextSelectionRect>> {
    let last = rects.len().saturating_sub(1);
    let rects = rects.iter().enumerate().map(|(at, rect)| {
        // SAFETY: four numbers of the same width, in the same order.
        let rect = unsafe { *std::ptr::from_ref(rect).cast() };
        newer(TextSelectionRect::new(
            older(main),
            rect,
            at == 0,
            at == last,
        ))
    });
    NSArray::from_retained_slice(&rects.collect::<Vec<_>>())
}

/// What finds the words and lines of a text.
pub(super) fn tokenizer(
    held: Old<TextTokenizer>,
) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
    let plain: Retained<UITextInputStringTokenizer> = newer(held);
    ProtocolObject::from_retained(plain)
}
