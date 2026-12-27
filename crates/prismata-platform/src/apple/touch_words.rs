//! What a field asks of an iPhone's, an iPad's and an Apple TV's keyboard, in
//! `UIKit`'s words.

use objc2::Message;
use objc2::rc::Retained;
use objc2_ui_kit::{
    UIKeyboardType, UIReturnKeyType, UITextAutocapitalizationType, UITextAutocorrectionType,
    UITextContentType, UITextContentTypeAddressCity, UITextContentTypeAddressState,
    UITextContentTypeCountryName, UITextContentTypeEmailAddress, UITextContentTypeFamilyName,
    UITextContentTypeFullStreetAddress, UITextContentTypeGivenName, UITextContentTypeName,
    UITextContentTypeNewPassword, UITextContentTypeOneTimeCode, UITextContentTypeOrganizationName,
    UITextContentTypePassword, UITextContentTypePostalCode, UITextContentTypeTelephoneNumber,
    UITextContentTypeUsername, UITextSpellCheckingType,
};
use prismata_text::Entry;
use prismata_text::typing::{Capitals, Content, Keys, Returns};

pub(super) fn capitals(entry: Entry) -> UITextAutocapitalizationType {
    match entry.capitals {
        Capitals::None => UITextAutocapitalizationType::None,
        Capitals::Words => UITextAutocapitalizationType::Words,
        Capitals::Sentences => UITextAutocapitalizationType::Sentences,
        Capitals::All => UITextAutocapitalizationType::AllCharacters,
    }
}

pub(super) fn corrects(entry: Entry) -> UITextAutocorrectionType {
    if entry.corrects {
        UITextAutocorrectionType::Default
    } else {
        UITextAutocorrectionType::No
    }
}

pub(super) fn spells(entry: Entry) -> UITextSpellCheckingType {
    if entry.corrects {
        UITextSpellCheckingType::Default
    } else {
        UITextSpellCheckingType::No
    }
}

pub(super) fn keyboard(entry: Entry) -> UIKeyboardType {
    match entry.keys {
        Keys::Words => UIKeyboardType::Default,
        Keys::Number => UIKeyboardType::NumbersAndPunctuation,
        Keys::Digits => UIKeyboardType::NumberPad,
        Keys::Email => UIKeyboardType::EmailAddress,
        Keys::Phone => UIKeyboardType::PhonePad,
        Keys::Address => UIKeyboardType::URL,
        Keys::Search => UIKeyboardType::WebSearch,
    }
}

pub(super) fn returns(entry: Entry) -> UIReturnKeyType {
    match entry.returns {
        Returns::Plain => UIReturnKeyType::Default,
        Returns::Done => UIReturnKeyType::Done,
        Returns::Go => UIReturnKeyType::Go,
        Returns::Next => UIReturnKeyType::Next,
        Returns::Search => UIReturnKeyType::Search,
        Returns::Send => UIReturnKeyType::Send,
    }
}

#[allow(unsafe_code, reason = "UIKit's own names")]
pub(super) fn content_type(content: Content) -> Option<Retained<UITextContentType>> {
    // SAFETY: these are constants of every iOS the library supports.
    let name = unsafe {
        match content {
            Content::Name => UITextContentTypeName,
            Content::GivenName => UITextContentTypeGivenName,
            Content::FamilyName => UITextContentTypeFamilyName,
            Content::Organisation => UITextContentTypeOrganizationName,
            Content::Email => UITextContentTypeEmailAddress,
            Content::Phone => UITextContentTypeTelephoneNumber,
            Content::Street => UITextContentTypeFullStreetAddress,
            Content::City => UITextContentTypeAddressCity,
            Content::Region => UITextContentTypeAddressState,
            Content::PostalCode => UITextContentTypePostalCode,
            Content::Country => UITextContentTypeCountryName,
            Content::Username => UITextContentTypeUsername,
            Content::Password => UITextContentTypePassword,
            Content::NewPassword => UITextContentTypeNewPassword,
            Content::OneTimeCode => UITextContentTypeOneTimeCode,
            _ => return None,
        }
    };
    Some(name.retain())
}

/// Sets up a field of the system's own.
///
/// It passes these on to something inside it, and so has no such methods to be
/// found: the bindings look for them first, and stop a debug build.
#[cfg(target_os = "tvos")]
#[allow(unsafe_code, reason = "methods that the class passes on")]
pub(super) fn set_up(field: &objc2_ui_kit::UITextField, entry: Entry) {
    use objc2::runtime::{AnyObject, Sel};
    use objc2::sel;
    let tell = |method: Sel, value: isize| {
        // SAFETY: each of the methods below takes one enumeration as wide as
        // this, or a yes or no, which is read from the same register, and gives nothing back; the field is alive.
        unsafe {
            let send: unsafe extern "C-unwind" fn(*const AnyObject, Sel, isize) =
                std::mem::transmute(objc2::ffi::objc_msgSend as unsafe extern "C-unwind" fn());
            send(std::ptr::from_ref(field).cast(), method, value);
        }
    };
    tell(sel!(setAutocapitalizationType:), capitals(entry).0);
    tell(sel!(setAutocorrectionType:), corrects(entry).0);
    tell(sel!(setSpellCheckingType:), spells(entry).0);
    tell(sel!(setKeyboardType:), keyboard(entry).0);
    tell(sel!(setReturnKeyType:), returns(entry).0);
    tell(sel!(setSecureTextEntry:), isize::from(entry.secret));
    let content = entry.content.and_then(content_type);
    let content = content
        .as_deref()
        .map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: it takes a string or nil, and copies it.
    unsafe {
        let send: unsafe extern "C-unwind" fn(*const AnyObject, Sel, *const UITextContentType) =
            std::mem::transmute(objc2::ffi::objc_msgSend as unsafe extern "C-unwind" fn());
        send(
            std::ptr::from_ref(field).cast(),
            sel!(setTextContentType:),
            content,
        );
    }
}
