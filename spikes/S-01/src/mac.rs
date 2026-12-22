//! The macOS script. It calls what the system would call on the view: the accessibility protocol, as VoiceOver
//! reads it, and the text-input client protocol, as an input method, dictation and the character viewer use it.
//! Nothing is typed, shown or focused, so it can run while the Mac is in use.
use crate::say;
use objc2::{msg_send, rc::Retained, runtime::{AnyObject, NSObject, Sel}, sel};
use objc2_foundation::{NSArray, NSRange, NSRect, NSString};
use winit::{raw_window_handle::{HasWindowHandle, RawWindowHandle}, window::Window};

fn view(w: &Window) -> Retained<NSObject> { let RawWindowHandle::AppKit(h) = w.window_handle().unwrap().as_raw() else { unreachable!() }; unsafe { Retained::retain(h.ns_view.as_ptr().cast()).unwrap() } }
fn text(o: Option<Retained<AnyObject>>) -> String { o.map_or(String::new(), |o| { let d: Retained<NSString> = unsafe { msg_send![&*o, description] }; d.to_string() }) }
fn has(o: &AnyObject, s: Sel) -> bool { unsafe { msg_send![o, respondsToSelector: s] } }

fn walk(o: &AnyObject, depth: usize) {
    unsafe {
        let get = |s: Sel| -> String { if has(o, s) { let v: Option<Retained<AnyObject>> = objc2::MainThreadMarker::new().and_then(|_| msg_send![o, performSelector: s]); text(v) } else { "-".into() } };
        let mut f = vec![("depth", depth.to_string()), ("role", get(sel!(accessibilityRole))), ("subrole", get(sel!(accessibilitySubrole))), ("described", get(sel!(accessibilityRoleDescription))), ("title", get(sel!(accessibilityTitle))), ("label", get(sel!(accessibilityLabel))), ("value", get(sel!(accessibilityValue))), ("help", get(sel!(accessibilityHelp)))];
        if has(o, sel!(isAccessibilityFocused)) { let b: bool = msg_send![o, isAccessibilityFocused]; f.push(("focused", b.to_string())); }
        if has(o, sel!(isAccessibilitySelected)) { let b: bool = msg_send![o, isAccessibilitySelected]; f.push(("selected", b.to_string())); }
        if f[1].1 == "AXTextField" || f[1].1 == "AXTextArea" { let n: isize = msg_send![o, accessibilityNumberOfCharacters]; let r: NSRange = msg_send![o, accessibilitySelectedTextRange]; f.push(("characters", n.to_string())); f.push(("caret", format!("{}+{}", r.location, r.length))); if n > 0 { let s: Option<Retained<NSString>> = msg_send![o, accessibilityStringForRange: NSRange::new(0, n as usize)]; f.push(("read", s.map_or(String::new(), |s| s.to_string()))); let q: NSRect = msg_send![o, accessibilityFrameForRange: NSRange::new(n as usize - 1, 1)]; f.push(("last character is", format!("{:.0}x{:.0}", q.size.width, q.size.height))); } }
        say("ax", &f);
        let kids: Option<Retained<NSArray<AnyObject>>> = if has(o, sel!(accessibilityChildren)) { msg_send![o, accessibilityChildren] } else { None };
        if let Some(k) = kids { for c in k.iter() { walk(&c, depth + 1); } }
    }
}

fn mark(v: &NSObject, s: &str, at: usize) { let t = NSString::from_str(s); unsafe { let _: () = msg_send![v, setMarkedText: &*t, selectedRange: NSRange::new(at, 0), replacementRange: NSRange::new(isize::MAX as usize, 0)]; } }
fn insert(v: &NSObject, s: &str, over: NSRange) { let t = NSString::from_str(s); unsafe { let _: () = msg_send![v, insertText: &*t, replacementRange: over]; } }
const NONE: NSRange = NSRange { location: isize::MAX as usize, length: 0 };

/// One step a quarter of a second. True when finished.
pub fn step(i: usize, w: &Window) -> bool {
    let v = view(w); let say_step = |s: &str| say("step", &[("n", i.to_string()), ("doing", s.into())]);
    match i {
        0 => { say_step("the system asks for the tree"); walk(&v, 0); }
        2 => { say_step("the tree, once awake"); walk(&v, 0); }
        3 => { say_step("a fresh field: the character viewer inserts an emoji, nothing composed before"); insert(&v, "🍵", NONE); let m: bool = unsafe { msg_send![&*v, hasMarkedText] }; say("still composing", &[("the view says", m.to_string())]); }
        4 => { say_step("a fresh field: dictation inserts a phrase"); insert(&v, "green tea", NONE); }
        5 => { say_step("Japanese: に, then にほん, then 日本 as the candidate"); mark(&v, "に", 1); }
        6 => mark(&v, "にほん", 3),
        7 => { mark(&v, "日本", 2); let r: NSRect = unsafe { msg_send![&*v, firstRectForCharacterRange: NSRange::new(0, 1), actualRange: std::ptr::null_mut::<NSRange>()] }; say("candidate window", &[("at", format!("{:.0},{:.0} {:.0}x{:.0}", r.origin.x, r.origin.y, r.size.width, r.size.height))]); }
        8 => { insert(&v, "日本", NONE); let m: bool = unsafe { msg_send![&*v, hasMarkedText] }; say("still composing", &[("the view says, after the commit", m.to_string())]); }
        9 => { say_step("Arabic: a composed word"); mark(&v, "شاي", 3); }
        10 => insert(&v, "شاي", NONE),
        12 => { say_step("the tree with mixed directions"); walk(&v, 0); }
        13 => { say_step("press and hold: replace the last letter with an accented one"); insert(&v, "é", NSRange::new(0, 1)); }
        14 => { let r: NSRange = unsafe { msg_send![&*v, selectedRange] }; let s: Option<Retained<AnyObject>> = unsafe { msg_send![&*v, attributedSubstringForProposedRange: NSRange::new(0, 3), actualRange: std::ptr::null_mut::<NSRange>()] }; say("what an input method can ask", &[("selection", if r.location == isize::MAX as usize { "not given".into() } else { format!("{}+{}", r.location, r.length) }), ("surrounding text", s.map_or("not given".into(), |o| text(Some(o))))]); }
        15 => { say_step("an assistive technology presses Add"); press(&v, "Add"); }
        17 => { say_step("it chooses Bread twice, which asks"); press(&v, "Bread"); }
        18 => press(&v, "Bread"),
        20 => { say_step("the tree with the dialog open"); walk(&v, 0); }
        21 => { say_step("it sets the field's value"); press(&v, "Keep"); }
        22 => { if let Some(f) = find(&v, "Item name") { let t = NSString::from_str("Sugar"); unsafe { let _: () = msg_send![&*f, setAccessibilityValue: &*t]; } } }
        24 => return true,
        _ => {}
    }
    false
}

fn find(o: &AnyObject, name: &str) -> Option<Retained<AnyObject>> {
    unsafe {
        for s in [sel!(accessibilityTitle), sel!(accessibilityValue)] { if has(o, s) { let v: Option<Retained<AnyObject>> = msg_send![o, performSelector: s]; if text(v) == name { return Retained::retain(std::ptr::from_ref(o).cast_mut()); } } }
        if !has(o, sel!(accessibilityChildren)) { return None; }
        let k: Option<Retained<NSArray<AnyObject>>> = msg_send![o, accessibilityChildren]; k?.iter().find_map(|c| find(&c, name))
    }
}
fn press(v: &AnyObject, name: &str) { match find(v, name) { Some(o) => { let ok: bool = unsafe { msg_send![&*o, accessibilityPerformPress] }; say("pressed", &[("what", name.into()), ("accepted", ok.to_string())]); } None => say("not found", &[("what", name.into())]) } }
