//! Spike S-03 on tvOS: the S-01 screen in a UIView the library owns. A television has no pointer: the system moves
//! focus between things that say they take it, and VoiceOver follows. So each control drawn here is one object that is
//! both a focus item and an accessibility element. `--adapter` puts AccessKit's iOS adapter on the view in its place.
#![allow(non_snake_case, reason = "UIKit's names")]
#[path = "../../../S-01/src/screen.rs"]
mod screen;
use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, NodeId, TreeUpdate};
use accesskit_ios::SubclassingAdapter;
use objc2::{ClassType, DeclaredClass, declare_class, msg_send, msg_send_id, mutability, rc::Retained, runtime::{AnyObject, ProtocolObject}};
use objc2_foundation::{CGPoint, CGRect, CGSize, MainThreadMarker, NSArray, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSSet, NSString};
use objc2_ui_kit::{UIApplication, UIApplicationDelegate, UIColor, UICoordinateSpace, UIFocusAnimationCoordinator, UIFocusEnvironment, UIFocusItem, UIFocusItemContainer, UIFocusUpdateContext, UIPress, UIPressType, UIPressesEvent, UIResponder, UIScene, UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIScreen, UITextField, UIView, UIViewController, UIWindow, UIWindowScene};
use screen::{ADD, FIELD, HEIGHT, KEEP, QUESTION, REMOVE, Screen, STATUS, WIDTH};
use std::{cell::{Cell, RefCell}, ptr::NonNull};

fn say(kind: &str, fields: &[(&str, String)]) { let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")); println!("{{\"event\":{}{}}}", q(kind), fields.iter().map(|(k, v)| format!(",{}:{}", q(k), q(v))).collect::<String>()); }

struct App { screen: Screen, adapter: Option<SubclassingAdapter>, gpu: Option<Gpu>, view: Retained<Host>, field: Retained<UITextField>, items: Vec<Retained<Item>>, zoom: f64, left: f64, top: f64, scale: f64 }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
/// The app's state, for as long as `f` runs. UIKit calls back into the view, so nothing may be held across a call to it.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

struct Gpu { surface: wgpu::Surface<'static>, device: wgpu::Device, queue: wgpu::Queue, config: wgpu::SurfaceConfiguration }
impl Gpu {
    fn new(view: &UIView, w: u32, h: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let handle = raw_window_handle::UiKitWindowHandle::new(NonNull::from(view).cast());
        let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(raw_window_handle::RawDisplayHandle::UiKit(raw_window_handle::UiKitDisplayHandle::new())), raw_window_handle: raw_window_handle::RawWindowHandle::UiKit(handle) }) }.map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() })).map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&adapter); let format = caps.formats.iter().copied().find(|f| *f == wgpu::TextureFormat::Bgra8Unorm).ok_or("no 8-bit format")?;
        let mut config = surface.get_default_config(&adapter, w, h).ok_or("no configuration")?; config.usage = wgpu::TextureUsages::COPY_DST; config.format = format; config.view_formats = Vec::new();
        let i = adapter.get_info(); let l = adapter.limits();
        surface.configure(&device, &config); say("gpu", &[("adapter", i.name), ("through", format!("{:?}", i.backend)), ("kind", format!("{:?}", i.device_type)), ("formats", format!("{:?}", caps.formats)), ("largest texture", l.max_texture_dimension_2d.to_string()), ("compute", l.max_compute_workgroups_per_dimension.to_string()), ("features", format!("{:?}", adapter.features()))]); Ok(Self { surface, device, queue, config })
    }
}
impl App {
    fn paint(&mut self) {
        let (w, h, p) = self.screen.draw(); let Some(g) = &mut self.gpu else { return };
        let (fw, fh) = (g.config.width as usize, g.config.height as usize); let (w, h, left, top) = (w as usize, h as usize, (self.left * self.scale) as usize, (self.top * self.scale) as usize);
        let frame = match g.surface.get_current_texture() { wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f, other => { say("no frame", &[("why", format!("{other:?}"))]); g.surface.configure(&g.device, &g.config); return; } };
        let mut data = [255u8, 246, 248, 255].repeat(fw * fh);
        for y in 0..h.min(fh.saturating_sub(top)) { for x in 0..w.min(fw.saturating_sub(left)) { let (i, o) = ((y * w + x) * 4, ((y + top) * fw + x + left) * 4); data[o..o + 4].copy_from_slice(&[p[i + 2], p[i + 1], p[i], 255]); } }
        g.queue.write_texture(frame.texture.as_image_copy(), &data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(fw as u32 * 4), rows_per_image: None }, wgpu::Extent3d { width: fw as u32, height: fh as u32, depth_or_array_layers: 1 });
        g.queue.submit([]); g.queue.present(frame);
        if let Some(r) = self.screen.readable.take() { say("backdrop", &[("the panel read what is behind it", r.to_string())]); }
    }
    /// The tree in the view's points.
    fn tree(&self) -> TreeUpdate { let mut t = self.screen.tree(); let k = self.zoom / self.screen.scale; for (_, n) in &mut t.nodes { if let Some(b) = n.bounds() { n.set_bounds(accesskit::Rect { x0: b.x0 * k + self.left, y0: b.y0 * k + self.top, x1: b.x1 * k + self.left, y1: b.y1 * k + self.top }); } } t }
    /// Every element of the screen as one object, kept by its node, with the modal's rest of the screen left out.
    fn arrange(&mut self, m: MainThreadMarker) {
        let tree = self.tree(); let mut next = Vec::new();
        for (id, n) in &tree.nodes {
            let dialog = matches!(*id, KEEP | REMOVE | QUESTION); let row = (20..1000).contains(&id.0);
            if self.screen.dialog != dialog || !(row || matches!(*id, FIELD | ADD | STATUS | KEEP | REMOVE | QUESTION | screen::HEADING)) { continue; }
            let item = self.items.iter().find(|i| i.ivars().id.get() == id.0).cloned().unwrap_or_else(|| Item::new(m, &self.view, id.0));
            let b = n.bounds().unwrap(); item.ivars().frame.set(CGRect::new(CGPoint::new(b.x0, b.y0), CGSize::new(b.x1 - b.x0, b.y1 - b.y0)));
            item.ivars().takes.set(row || matches!(*id, FIELD | ADD | KEEP | REMOVE));
            // UIAccessibilityTraits: button 1, selected 8 (1<<3), static text 1<<6, header 1<<16, updates 1<<9.
            let traits: u64 = match *id { ADD | KEEP | REMOVE => 1, STATUS => 1 << 9, QUESTION => 1 << 6, screen::HEADING => 1 << 16, _ if row => 1 | if n.is_selected() == Some(true) { 8 } else { 0 }, _ => 0 };
            let label = NSString::from_str(n.label().or(n.value()).unwrap_or_default());
            unsafe { let _: () = msg_send![&item, setAccessibilityLabel: &*label]; let _: () = msg_send![&item, setAccessibilityTraits: traits]; let _: () = msg_send![&item, setAccessibilityFrameInContainerSpace: item.ivars().frame.get()];
                if *id == FIELD { let v = NSString::from_str(self.screen.editor.raw_text()); let _: () = msg_send![&item, setAccessibilityValue: &*v]; } }
            next.push(item);
        }
        self.items = next;
    }
}
/// After any change: draw, tell accessibility, and send the focus where the screen says it is.
fn changed(why: &str) {
    let m = MainThreadMarker::new().unwrap();
    let Some((view, items, events)) = with(|a| { a.screen.edit(|_| ()); a.paint(); a.arrange(m); let tree = a.tree(); let e = a.adapter.as_ref().and_then(|d| d.update_if_active(|| tree));
        say("state", &[("after", why.into()), ("text", a.screen.editor.raw_text().into()), ("focus", a.screen.focus.0.to_string()), ("status", a.screen.status.clone()), ("dialog", a.screen.dialog.to_string())]);
        (a.view.clone(), a.items.clone(), e.map(|e| (e,))) }) else { return };
    if let Some((e,)) = events { e.raise(); }
    let adapter = with(|a| a.adapter.is_some()).unwrap_or(false);
    if !adapter { let list = NSArray::from_vec(items); unsafe { let _: () = msg_send![&view, setAccessibilityElements: &*list]; } }
    if why != "focus" { unsafe { let _: () = msg_send![&view, setNeedsFocusUpdate]; let _: () = msg_send![&view, updateFocusIfNeeded]; } }
}
fn announce(words: &str) { #[link(name = "UIKit", kind = "framework")] unsafe extern "C" { static UIAccessibilityScreenChangedNotification: u32; fn UIAccessibilityPostNotification(n: u32, what: *const NSString); } let w = NSString::from_str(words); unsafe { UIAccessibilityPostNotification(UIAccessibilityScreenChangedNotification, &raw const *w) }; }

struct Handler;
impl ActivationHandler for Handler { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { say("accessibility on", &[]); with(|a| a.tree()) } }
impl DeactivationHandler for Handler { fn deactivate_accessibility(&mut self) {} }
impl ActionHandler for Handler { fn do_action(&mut self, r: ActionRequest) { let ok = with(|a| a.screen.act(&r)); say("action", &[("asked", format!("{:?}", r.action)), ("of", r.target_node.0.to_string()), ("understood", format!("{ok:?}"))]); changed("action"); } }

pub struct ItemState { id: Cell<u64>, frame: Cell<CGRect>, takes: Cell<bool>, host: RefCell<Option<Retained<Host>>> }
declare_class!(
    /// One control: what the focus engine moves to, and what VoiceOver reads.
    pub struct Item;
    unsafe impl ClassType for Item { type Super = objc2_ui_kit::UIAccessibilityElement; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S03Item"; }
    impl DeclaredClass for Item { type Ivars = ItemState; }
    unsafe impl NSObjectProtocol for Item {}
    unsafe impl UIFocusEnvironment for Item {
        #[method_id(preferredFocusEnvironments)] fn preferredFocusEnvironments(&self) -> Retained<NSArray<ProtocolObject<dyn UIFocusEnvironment>>> { NSArray::new() }
        #[method_id(parentFocusEnvironment)] fn parentFocusEnvironment(&self) -> Option<Retained<ProtocolObject<dyn UIFocusEnvironment>>> { self.ivars().host.borrow().clone().map(ProtocolObject::from_retained) }
        #[method_id(focusItemContainer)] fn focusItemContainer(&self) -> Option<Retained<ProtocolObject<dyn UIFocusItemContainer>>> { None }
        #[method(setNeedsFocusUpdate)] fn setNeedsFocusUpdate(&self) {}
        #[method(updateFocusIfNeeded)] fn updateFocusIfNeeded(&self) {}
        #[method(shouldUpdateFocusInContext:)] fn shouldUpdateFocusInContext(&self, _: &UIFocusUpdateContext) -> bool { true }
        #[method(didUpdateFocusInContext:withAnimationCoordinator:)] fn didUpdateFocus(&self, _: &UIFocusUpdateContext, _: &UIFocusAnimationCoordinator) {}
    }
    unsafe impl UIFocusItem for Item {
        #[method(canBecomeFocused)] fn canBecomeFocused(&self) -> bool { self.ivars().takes.get() }
        #[method(frame)] fn frame(&self) -> CGRect { self.ivars().frame.get() }
    }
    unsafe impl Item {
        #[method(isAccessibilityElement)] fn isAccessibilityElement(&self) -> bool { true }
        #[method(accessibilityActivate)] fn accessibilityActivate(&self) -> bool { say("activated", &[("of", self.ivars().id.get().to_string())]); press(); true }
    }
);
impl Item { fn new(m: MainThreadMarker, host: &Retained<Host>, id: u64) -> Retained<Self> { let this = m.alloc::<Self>().set_ivars(ItemState { id: Cell::new(id), frame: Cell::new(CGRect::ZERO), takes: Cell::new(false), host: RefCell::new(Some(host.clone())) }); unsafe { msg_send_id![super(this), initWithAccessibilityContainer: &***host] } } }

/// The remote's centre button on what has the focus.
fn press() {
    let Some(focus) = with(|a| a.screen.focus) else { return };
    if focus == FIELD { let Some((f, t)) = with(|a| (a.field.clone(), a.screen.editor.raw_text().to_string())) else { return }; unsafe { f.setText(Some(&NSString::from_str(&t))); say("text entry", &[("asked for", f.becomeFirstResponder().to_string())]); } return; }
    let before = with(|a| a.screen.dialog).unwrap_or(false); with(|a| a.screen.press(focus)); changed("select");
    let now = with(|a| (a.screen.dialog, a.screen.status.clone())); if let Some((open, status)) = now { if open && !before { announce("Remove this item?"); } else { let _ = status; } }
}

declare_class!(
    pub struct Host;
    unsafe impl ClassType for Host { type Super = UIView; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S03Host"; }
    impl DeclaredClass for Host {}
    unsafe impl Host {
        #[method(canBecomeFocused)] fn canBecomeFocused(&self) -> bool { false }
        #[method_id(focusItemsInRect:)] fn focusItemsInRect(&self, r: CGRect) -> Retained<NSArray<ProtocolObject<dyn UIFocusItem>>> {
            let all = with(|a| a.items.clone()).unwrap_or_default(); let hit = |f: CGRect| f.origin.x < r.origin.x + r.size.width && f.origin.x + f.size.width > r.origin.x && f.origin.y < r.origin.y + r.size.height && f.origin.y + f.size.height > r.origin.y;
            NSArray::from_vec(all.into_iter().filter(|i| i.ivars().takes.get() && hit(i.ivars().frame.get())).map(ProtocolObject::from_retained).collect())
        }
        #[method_id(preferredFocusEnvironments)] fn preferredFocusEnvironments(&self) -> Retained<NSArray<ProtocolObject<dyn UIFocusEnvironment>>> { let i = with(|a| a.items.iter().find(|i| i.ivars().id.get() == a.screen.focus.0).cloned()).flatten(); NSArray::from_vec(i.into_iter().map(ProtocolObject::from_retained).collect()) }
        #[method(didUpdateFocusInContext:withAnimationCoordinator:)]
        fn didUpdateFocus(&self, c: &UIFocusUpdateContext, _: &UIFocusAnimationCoordinator) {
            let next: Option<Retained<AnyObject>> = unsafe { msg_send_id![c, nextFocusedItem] }; let Some(next) = next else { say("focus", &[("to", "nothing".into())]); return };
            let ours: bool = unsafe { msg_send![&next, isKindOfClass: Item::class()] }; if !ours { say("focus", &[("to", "something else".into())]); return; }
            let item: &Item = unsafe { &*Retained::as_ptr(&next).cast() }; let id = item.ivars().id.get(); let moved = with(|a| { let m = a.screen.focus.0 != id; a.screen.focus = NodeId(id); m }); say("focus", &[("to", id.to_string())]); if moved == Some(true) { changed("focus"); }
        }
        #[method(pressesBegan:withEvent:)] fn pressesBegan(&self, p: &NSSet<UIPress>, e: Option<&UIPressesEvent>) { if !ours(p, "down") { unsafe { msg_send![super(self), pressesBegan: p, withEvent: e] } } }
        #[method(pressesEnded:withEvent:)] fn pressesEnded(&self, p: &NSSet<UIPress>, e: Option<&UIPressesEvent>) {
            if !ours(p, "up") { unsafe { msg_send![super(self), pressesEnded: p, withEvent: e] } return; }
            match kind(p) { Some(UIPressType::Select) => press(), Some(UIPressType::Menu) => { with(|a| a.screen.press(KEEP)); changed("back"); } _ => {} }
        }
        #[method(edited:)] fn edited(&self, _: &NSNotification) { let t = with(|a| a.field.clone()).and_then(|f| unsafe { f.text() }).map_or(String::new(), |t| t.to_string()); with(|a| { a.screen.editor.set_text(&t); a.screen.edit(|d| d.move_to_text_end()); a.screen.focus = FIELD; }); changed("system text entry"); }
        #[method(safeAreaInsetsDidChange)] fn safeAreaInsetsDidChange(&self) { let i = self.safeAreaInsets(); say("safe area", &[("top", i.top.to_string()), ("left", i.left.to_string()), ("bottom", i.bottom.to_string()), ("right", i.right.to_string())]); }
        #[method(layoutSubviews)] fn layoutSubviews(&self) { layout(self); }
    }
);
unsafe impl NSObjectProtocol for Host {}
unsafe impl UIFocusEnvironment for Host {}
unsafe impl UICoordinateSpace for Host {}
fn kind(p: &NSSet<UIPress>) -> Option<UIPressType> { unsafe { p.anyObject() }.map(|p| unsafe { p.r#type() }) }
/// Whether a press is the library's: the centre button always, and Back only while there is something to go back from.
fn ours(p: &NSSet<UIPress>, how: &str) -> bool { let k = kind(p); let open = with(|a| a.screen.dialog).unwrap_or(false); let mine = k == Some(UIPressType::Select) || (k == Some(UIPressType::Menu) && open); say("remote", &[("button", format!("{:?}", k.map(|k| k.0))), ("how", how.into()), ("kept", mine.to_string())]); mine }
fn layout(v: &Host) {
    let b = v.bounds().size; let k = UIScreen::mainScreen(MainThreadMarker::new().unwrap()).scale(); let (w, h) = ((b.width * k) as u32, (b.height * k) as u32); if w == 0 { return; } let i = v.safeAreaInsets();
    with(|a| { a.zoom = ((b.height - i.top - i.bottom) / HEIGHT).min((b.width - i.left - i.right) / WIDTH); a.scale = k; a.screen.scale = a.zoom * k; a.left = (b.width - WIDTH * a.zoom) / 2.0; a.top = i.top; match &mut a.gpu { Some(g) => { g.config.width = w; g.config.height = h; g.surface.configure(&g.device, &g.config); } None => match Gpu::new(v, w, h) { Ok(g) => a.gpu = Some(g), Err(e) => say("no gpu", &[("why", e)]) } } });
    say("layout", &[("points", format!("{}x{}", b.width, b.height)), ("scale", k.to_string())]); changed("layout");
}

declare_class!(
    struct Delegate;
    unsafe impl ClassType for Delegate { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S03Delegate"; }
    impl DeclaredClass for Delegate {}
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl UIApplicationDelegate for Delegate { #[method(application:didFinishLaunchingWithOptions:)] fn launched(&self, _: &UIApplication, _: Option<&AnyObject>) -> bool { say("launched", &[]); true } }
);
declare_class!(
    struct Scene;
    unsafe impl ClassType for Scene { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S03Scene"; }
    impl DeclaredClass for Scene { type Ivars = RefCell<Option<Retained<UIWindow>>>; }
    unsafe impl NSObjectProtocol for Scene {}
    unsafe impl Scene { #[method_id(init)] fn init(this: objc2::rc::Allocated<Self>) -> Option<Retained<Self>> { let this = this.set_ivars(RefCell::new(None)); unsafe { msg_send_id![super(this), init] } } }
    unsafe impl UISceneDelegate for Scene {
        #[method(scene:willConnectToSession:options:)]
        fn connect(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
            let m = MainThreadMarker::from(self); let scene: &UIWindowScene = unsafe { &*std::ptr::from_ref(scene).cast() };
            let w = unsafe { UIWindow::initWithWindowScene(m.alloc(), scene) }; let c = unsafe { UIViewController::new(m) }; let view: Retained<Host> = unsafe { msg_send_id![m.alloc::<Host>(), initWithFrame: w.bounds()] }; let white = unsafe { UIColor::whiteColor() }; view.setBackgroundColor(Some(&white));
            // The system's text entry is a screen of its own, opened by a text field that is never seen.
            let field = unsafe { UITextField::new(m) }; unsafe { field.setAlpha(0.0); view.addSubview(&field) };
            let adapter = std::env::args().any(|a| a == "--adapter").then(|| unsafe { SubclassingAdapter::new(Retained::as_ptr(&view).cast_mut().cast(), Handler, Handler, Handler) });
            APP.with(|a| *a.borrow_mut() = Some(App { screen: Screen::new(1.0), adapter, gpu: None, view: view.clone(), field: field.clone(), items: Vec::new(), zoom: 1.0, left: 0.0, top: 0.0, scale: 1.0 }));
            unsafe { NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&view, objc2::sel!(edited:), Some(objc2_ui_kit::UITextFieldTextDidEndEditingNotification), Some(&field)); }
            c.setView(Some(&view)); w.setRootViewController(Some(&c)); w.makeKeyAndVisible(); *self.ivars().borrow_mut() = Some(w); say("ready", &[]);
        }
        #[method(sceneDidEnterBackground:)] fn background(&self, _: &UIScene) { say("background", &[]); }
        #[method(sceneDidBecomeActive:)] fn active(&self, _: &UIScene) { say("active", &[]); changed("active"); }
    }
);
fn main() {
    let _ = (Delegate::class(), Scene::class()); let name = NSString::from_str(Delegate::NAME); let args = Vec::<*mut std::ffi::c_char>::from([std::ptr::null_mut()]);
    unsafe extern "C" { fn UIApplicationMain(argc: i32, argv: *const *mut std::ffi::c_char, principal: *const NSString, delegate: *const NSString) -> i32; }
    unsafe { UIApplicationMain(0, args.as_ptr(), std::ptr::null(), &raw const *name) };
}
#[allow(unused)] fn _unused(_: &NSObject) {}
