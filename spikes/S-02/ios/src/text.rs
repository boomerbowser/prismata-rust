//! The view that edits the field. It is transparent and sits over the field the library draws; the system talks to it.
use crate::{changed, editing, redirect, say, tokenizer, with};
use accesskit_ios::{TextPosition as P, TextRange as R, TextSelectionRect, TextTokenizer};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, rc::Retained, runtime::{AnyObject, ProtocolObject, Sel}, sel};
use objc2_foundation::{CGPoint, CGRect, CGSize, MainThreadMarker, NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSObjectProtocol, NSRange, NSString};
use objc2_ui_kit::{NSWritingDirection, UIKeyInput, UIPasteboard, UITextInput, UITextInputDelegate, UITextInputTokenizer, UITextInputTraits, UITextInteraction, UITextInteractionMode, UITextLayoutDirection, UITextPosition, UITextRange, UITextSelectionRect, UITextStorageDirection, UIView};
use std::{cell::{OnceCell, RefCell}, ops::Range};

#[derive(Default)]
pub struct Ivars { delegate: RefCell<Option<Retained<ProtocolObject<dyn UITextInputDelegate>>>>, tokens: OnceCell<Retained<TextTokenizer>> }
fn mt() -> MainThreadMarker { MainThreadMarker::new().unwrap() }
fn text() -> String { with(|a| a.screen.editor.raw_text().to_owned()).unwrap_or_default() }
fn len() -> usize { text().encode_utf16().count() }
fn byte(s: &str, u: usize) -> usize { let mut n = 0; for (i, c) in s.char_indices() { if n >= u { return i; } n += c.len_utf16(); } s.len() }
fn unit(s: &str, b: usize) -> usize { s[..b].encode_utf16().count() }
fn selected() -> Range<usize> { with(|a| { let r = a.screen.editor.raw_selection().text_range(); let t = a.screen.editor.raw_text(); unit(t, r.start)..unit(t, r.end) }).unwrap_or(0..0) }
fn marked() -> Option<Range<usize>> { with(|a| { let t = a.screen.editor.raw_text(); a.screen.editor.raw_compose().clone().map(|r| unit(t, r.start)..unit(t, r.end)) }).flatten() }
fn select(r: Range<usize>) { let t = text(); let (a, b) = (byte(&t, r.start), byte(&t, r.end)); with(|s| s.screen.edit(|d| { d.move_to_byte(a); d.extend_selection_to_byte(b); })); }
/// Where a caret at this unit is, in the text view's points.
fn caret(u: usize) -> CGRect { let b = byte(&text(), u); with(|a| { let z = a.zoom; let l = a.screen.editor.try_layout()?; let g = parley::Cursor::from_byte_index(l, b, parley::Affinity::Downstream).geometry(l, 2.0); Some(CGRect::new(CGPoint::new((16.0 + g.x0) * z, (12.0 + g.y0) * z), CGSize::new(2.0, (g.y1 - g.y0) * z))) }).flatten().unwrap_or(CGRect::ZERO) }
fn at(p: CGPoint) -> usize { with(|a| { let z = a.zoom; let t = a.screen.editor.raw_text(); let l = a.screen.editor.try_layout()?; let c = parley::Cursor::from_point(l, (p.x / z - 16.0) as f32, (p.y / z - 12.0) as f32); Some(unit(t, c.index())) }).flatten().unwrap_or(0) }
fn range(r: &UITextRange) -> Range<usize> { let r = R::range(r).unwrap_or(0..0); let n = len(); r.start.min(n)..r.end.min(n) }
fn pos(p: &UITextPosition) -> usize { P::index(p).unwrap_or(0).min(len()) }
fn made(r: Range<usize>) -> Retained<UITextRange> { Retained::into_super(R::new(mt(), r)) }
fn place(i: usize) -> Retained<UITextPosition> { Retained::into_super(P::new(mt(), i)) }
fn log(what: &str, more: &[(&str, String)]) { let mut f = vec![("doing", what.to_owned())]; f.extend(more.iter().map(|(a, b)| (*a, b.clone()))); say("text input", &f); }

declare_class!(
    pub struct TextView;
    unsafe impl ClassType for TextView { type Super = UIView; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S02TextView"; }
    impl DeclaredClass for TextView { type Ivars = Ivars; }
    unsafe impl NSObjectProtocol for TextView {}
    unsafe impl TextView {
        #[method(canBecomeFirstResponder)] fn canBecomeFirstResponder(&self) -> bool { true }
        #[method(becomeFirstResponder)] fn becomeFirstResponder(&self) -> bool { let ok: bool = unsafe { objc2::msg_send![super(self), becomeFirstResponder] }; if ok { editing(true); } log("the keyboard comes", &[("ok", ok.to_string())]); ok }
        #[method(resignFirstResponder)] fn resignFirstResponder(&self) -> bool { editing(false); log("the keyboard goes", &[]); unsafe { objc2::msg_send![super(self), resignFirstResponder] } }
        #[method(accessibilityElementDidBecomeFocused)] fn accessibilityElementDidBecomeFocused(&self) { redirect(); }
        #[method(canPerformAction:withSender:)] fn canPerformAction_withSender(&self, a: Sel, _: Option<&AnyObject>) -> bool { let some = !selected().is_empty(); let yes = if a == sel!(copy:) || a == sel!(cut:) { some } else if a == sel!(paste:) { unsafe { UIPasteboard::generalPasteboard().hasStrings() } } else if a == sel!(selectAll:) || a == sel!(select:) { len() > 0 } else { false }; yes }
        #[method(copy:)] fn copy_(&self, _: Option<&AnyObject>) { self.to_board(); log("copy", &[]); }
        #[method(cut:)] fn cut(&self, _: Option<&AnyObject>) { self.to_board(); self.edit("cut", |a| a.screen.edit(|d| d.delete_selection())); }
        #[method(paste:)] fn paste(&self, _: Option<&AnyObject>) { if let Some(s) = unsafe { UIPasteboard::generalPasteboard().string() } { let s = s.to_string(); self.edit("paste", |a| a.screen.edit(|d| d.insert_or_replace_selection(&s))); } }
        #[method(selectAll:)] fn selectAll(&self, _: Option<&AnyObject>) { select(0..len()); changed("select all"); }
    }
    unsafe impl UITextInputTraits for TextView {}
    unsafe impl UIKeyInput for TextView {
        #[method(hasText)] fn hasText(&self) -> bool { len() > 0 }
        #[method(insertText:)] fn insertText(&self, t: &NSString) { let s = t.to_string(); log("insert", &[("text", s.clone())]); if s == "\n" { return; } with(|a| a.screen.edit(|d| { if let Some(r) = d.editor.raw_compose().clone() { d.clear_compose(); let _ = r; } d.insert_or_replace_selection(&s); })); changed("insert"); }
        #[method(deleteBackward)] fn deleteBackward(&self) { log("delete backward", &[]); with(|a| a.screen.edit(|d| d.backdelete())); changed("delete"); }
    }
    unsafe impl UITextInput for TextView {
        #[method_id(textInRange:)] fn textInRange(&self, r: &UITextRange) -> Option<Retained<NSString>> { let (t, r) = (text(), range(r)); Some(NSString::from_str(&t[byte(&t, r.start)..byte(&t, r.end)])) }
        #[method(replaceRange:withText:)] fn replaceRange_withText(&self, r: &UITextRange, t: &NSString) { let (r, s) = (range(r), t.to_string()); log("replace", &[("from", format!("{r:?}")), ("with", s.clone())]); select(r); with(|a| a.screen.edit(|d| if s.is_empty() { d.delete_selection() } else { d.insert_or_replace_selection(&s) })); changed("replace"); }
        #[method_id(selectedTextRange)] fn selectedTextRange(&self) -> Option<Retained<UITextRange>> { Some(made(selected())) }
        #[method(setSelectedTextRange:)] fn setSelectedTextRange(&self, r: Option<&UITextRange>) { if let Some(r) = r { let r = range(r); if r != selected() { log("select", &[("range", format!("{r:?}"))]); select(r); changed("select"); } } }
        #[method_id(markedTextRange)] fn markedTextRange(&self) -> Option<Retained<UITextRange>> { marked().map(made) }
        #[method_id(markedTextStyle)] fn markedTextStyle(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> { None }
        #[method(setMarkedTextStyle:)] fn setMarkedTextStyle(&self, _: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}
        #[method(setMarkedText:selectedRange:)] fn setMarkedText_selectedRange(&self, t: Option<&NSString>, r: NSRange) { let s = t.map(ToString::to_string).unwrap_or_default(); log("compose", &[("text", s.clone())]); with(|a| a.screen.edit(|d| if s.is_empty() { d.clear_compose() } else { let c = (byte(&s, r.location), byte(&s, r.location + r.length)); d.set_compose(&s, Some(c)); })); changed("compose"); }
        #[method(unmarkText)] fn unmarkText(&self) { log("finish composing", &[]); with(|a| a.screen.edit(|d| d.finish_compose())); changed("finish"); }
        #[method_id(beginningOfDocument)] fn beginningOfDocument(&self) -> Retained<UITextPosition> { place(0) }
        #[method_id(endOfDocument)] fn endOfDocument(&self) -> Retained<UITextPosition> { place(len()) }
        #[method_id(textRangeFromPosition:toPosition:)] fn textRangeFromPosition_toPosition(&self, a: &UITextPosition, b: &UITextPosition) -> Option<Retained<UITextRange>> { let (a, b) = (pos(a), pos(b)); Some(made(a.min(b)..a.max(b))) }
        #[method_id(positionFromPosition:offset:)] fn positionFromPosition_offset(&self, p: &UITextPosition, o: NSInteger) -> Option<Retained<UITextPosition>> { let i = pos(p) as isize + o; (i >= 0 && i as usize <= len()).then(|| place(i as usize)) }
        #[method_id(positionFromPosition:inDirection:offset:)] fn positionFromPosition_inDirection_offset(&self, p: &UITextPosition, d: UITextLayoutDirection, o: NSInteger) -> Option<Retained<UITextPosition>> { let o = if d == UITextLayoutDirection::Left || d == UITextLayoutDirection::Up { -o } else { o }; let i = pos(p) as isize + o; (i >= 0 && i as usize <= len()).then(|| place(i as usize)) }
        #[method(comparePosition:toPosition:)] fn comparePosition_toPosition(&self, a: &UITextPosition, b: &UITextPosition) -> NSComparisonResult { pos(a).cmp(&pos(b)).into() }
        #[method(offsetFromPosition:toPosition:)] fn offsetFromPosition_toPosition(&self, a: &UITextPosition, b: &UITextPosition) -> NSInteger { pos(b) as isize - pos(a) as isize }
        #[method_id(inputDelegate)] fn inputDelegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> { self.delegate() }
        #[method(setInputDelegate:)] fn setInputDelegate(&self, d: Option<&ProtocolObject<dyn UITextInputDelegate>>) { *self.ivars().delegate.borrow_mut() = d.map(|d| unsafe { Retained::retain(std::ptr::from_ref(d).cast_mut()).unwrap() }); }
        #[method_id(tokenizer)] fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> { let t = self.ivars().tokens.get_or_init(|| tokenizer(self).expect("the adapter")); let any: Retained<AnyObject> = unsafe { Retained::cast(t.clone()) }; unsafe { Retained::cast(any) } }
        #[method_id(positionWithinRange:farthestInDirection:)] fn positionWithinRange_farthestInDirection(&self, r: &UITextRange, d: UITextLayoutDirection) -> Option<Retained<UITextPosition>> { let r = range(r); Some(place(if d == UITextLayoutDirection::Left || d == UITextLayoutDirection::Up { r.start } else { r.end })) }
        #[method_id(characterRangeByExtendingPosition:inDirection:)] fn characterRangeByExtendingPosition_inDirection(&self, p: &UITextPosition, d: UITextLayoutDirection) -> Option<Retained<UITextRange>> { let i = pos(p); Some(made(if d == UITextLayoutDirection::Left || d == UITextLayoutDirection::Up { 0..i } else { i..len() })) }
        #[method(baseWritingDirectionForPosition:inDirection:)] fn baseWritingDirectionForPosition_inDirection(&self, _: &UITextPosition, _: UITextStorageDirection) -> NSWritingDirection { NSWritingDirection::Natural }
        #[method(setBaseWritingDirection:forRange:)] fn setBaseWritingDirection_forRange(&self, _: NSWritingDirection, _: &UITextRange) {}
        #[method(firstRectForRange:)] fn firstRectForRange(&self, r: &UITextRange) -> CGRect { let r = range(r); let (a, b) = (caret(r.start), caret(r.end)); let (x0, x1) = (a.origin.x.min(b.origin.x), a.origin.x.max(b.origin.x)); CGRect::new(CGPoint::new(x0, a.origin.y), CGSize::new((x1 - x0).max(1.0), a.size.height)) }
        #[method(caretRectForPosition:)] fn caretRectForPosition(&self, p: &UITextPosition) -> CGRect { caret(pos(p)) }
        #[method_id(selectionRectsForRange:)] fn selectionRectsForRange(&self, _: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> { let b = with(|a| { let z = a.zoom; a.screen.editor.selection_geometry().iter().map(|(b, _)| CGRect::new(CGPoint::new((16.0 + b.x0) * z, (12.0 + b.y0) * z), CGSize::new((b.x1 - b.x0) * z, (b.y1 - b.y0) * z))).collect::<Vec<_>>() }).unwrap_or_default(); let n = b.len(); NSArray::from_vec(b.into_iter().enumerate().map(|(i, r)| Retained::into_super(TextSelectionRect::new(mt(), r, i == 0, i + 1 == n))).collect()) }
        #[method_id(closestPositionToPoint:)] fn closestPositionToPoint(&self, p: CGPoint) -> Option<Retained<UITextPosition>> { Some(place(at(p))) }
        #[method_id(closestPositionToPoint:withinRange:)] fn closestPositionToPoint_withinRange(&self, p: CGPoint, r: &UITextRange) -> Option<Retained<UITextPosition>> { let r = range(r); Some(place(at(p).clamp(r.start, r.end))) }
        #[method_id(characterRangeAtPoint:)] fn characterRangeAtPoint(&self, p: CGPoint) -> Option<Retained<UITextRange>> { let i = at(p); let n = len(); (n > 0).then(|| made(i.min(n - 1)..(i + 1).min(n))) }
    }
);
impl TextView {
    pub fn new(m: MainThreadMarker) -> Retained<Self> {
        let this = m.alloc::<Self>().set_ivars(Ivars::default()); let v: Retained<Self> = unsafe { msg_send_id![super(this), initWithFrame: CGRect::ZERO] };
        // The system's own caret, handles, loupe and edit menu, over the library's drawing.
        let i = unsafe { UITextInteraction::textInteractionForMode(UITextInteractionMode::Editable, m) }; let input: &ProtocolObject<dyn UITextInput> = ProtocolObject::from_ref(&*v);
        unsafe { let r: &AnyObject = &*std::ptr::from_ref(input).cast(); let _: () = objc2::msg_send![&i, setTextInput: r]; v.addInteraction(ProtocolObject::from_ref(&*i)); } v
    }
    fn delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> { self.ivars().delegate.borrow().as_ref().map(|d| unsafe { Retained::retain(Retained::as_ptr(d).cast_mut()).unwrap() }) }
    fn to_board(&self) { let (t, r) = (text(), selected()); let s = NSString::from_str(&t[byte(&t, r.start)..byte(&t, r.end)]); unsafe { UIPasteboard::generalPasteboard().setString(Some(&s)) }; }
    /// A change the system did not ask for by protocol: it is told before and after.
    fn edit(&self, why: &str, f: impl FnOnce(&mut crate::App)) { let d = self.delegate(); let me: &ProtocolObject<dyn UITextInput> = ProtocolObject::from_ref(self); if let Some(d) = &d { unsafe { d.textWillChange(Some(me)) }; } with(f); if let Some(d) = &d { unsafe { d.textDidChange(Some(me)) }; } log(why, &[]); changed(why); }
}
