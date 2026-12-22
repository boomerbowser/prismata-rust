//! Spike S-02 on iOS and iPadOS: the S-01 screen in a UIView the library owns, with AccessKit's iOS adapter on it and
//! a text view inside it that speaks the system's whole text-input protocol. This is the shape `prismata-embed` takes.
#![allow(non_snake_case, reason = "UIKit's names")]
#[path = "../../../S-01/src/screen.rs"]
mod screen;
mod text;
use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, NodeId, TreeId, TreeUpdate};
use accesskit_ios::SubclassingAdapter;
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, rc::Retained, runtime::AnyObject};
use objc2_foundation::{CGPoint, CGRect, CGSize, MainThreadMarker, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSSet, NSString, NSValue};
use objc2_ui_kit::{UIApplication, UIApplicationDelegate, UIColor, UIEvent, UIResponder, UIScene, UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIScreen, UITouch, UIView, UIViewController, UIWindow, UIWindowScene};
use screen::{FIELD, Screen, WIDTH};
use std::{cell::RefCell, ptr::NonNull};
use text::TextView;

pub fn say(kind: &str, fields: &[(&str, String)]) { let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")); println!("{{\"event\":{}{}}}", q(kind), fields.iter().map(|(k, v)| format!(",{}:{}", q(k), q(v))).collect::<String>()); }

pub struct App { pub screen: Screen, adapter: Option<SubclassingAdapter>, gpu: Option<Gpu>, pub view: Retained<Host>, pub text: Retained<TextView>, pub zoom: f64, top: f64, lost: u32 }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
/// The app's state, for as long as `f` runs. UIKit calls back into the views, so nothing may be held across a call to it.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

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
        surface.configure(&device, &config); say("gpu", &[("adapter", adapter.get_info().name)]); Ok(Self { surface, device, queue, config })
    }
}
impl App {
    fn paint(&mut self) {
        let (w, h, p) = self.screen.draw(); let Some(g) = &mut self.gpu else { return };
        let (fw, fh) = (g.config.width as usize, g.config.height as usize); let (w, h, top) = (w as usize, h as usize, self.top as usize);
        let frame = match g.surface.get_current_texture() { wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f, other => { self.lost += 1; say("no frame", &[("why", format!("{other:?}"))]); g.surface.configure(&g.device, &g.config); return; } };
        let mut data = [255u8, 246, 248, 255].repeat(fw * fh);
        for y in 0..h.min(fh.saturating_sub(top)) { for x in 0..w.min(fw) { let (i, o) = ((y * w + x) * 4, ((y + top) * fw + x) * 4); data[o..o + 4].copy_from_slice(&[p[i + 2], p[i + 1], p[i], 255]); } }
        g.queue.write_texture(frame.texture.as_image_copy(), &data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(fw as u32 * 4), rows_per_image: None }, wgpu::Extent3d { width: fw as u32, height: fh as u32, depth_or_array_layers: 1 });
        g.queue.submit([]); g.queue.present(frame);
        if let Some(r) = self.screen.readable.take() { say("backdrop", &[("the panel read what is behind it", r.to_string())]); }
    }
    /// The tree in the view's points, moved below the safe area.
    fn tree(&self) -> TreeUpdate { let mut t = self.screen.tree(); let k = self.zoom / self.screen.scale; let top = self.view.safe_top(); for (_, n) in &mut t.nodes { if let Some(b) = n.bounds() { n.set_bounds(accesskit::Rect { x0: b.x0 * k, y0: b.y0 * k + top, x1: b.x1 * k, y1: b.y1 * k + top }); } } t }
    /// The field in the view's points.
    fn field(&self) -> CGRect { let z = self.zoom; CGRect::new(CGPoint::new(24.0 * z, 96.0 * z + self.view.safe_top()), CGSize::new(320.0 * z, 48.0 * z)) }
}
/// After any change: draw, tell the adapter, and give the keyboard to whichever has the focus.
pub fn changed(why: &str) {
    let Some((events, field, wants, text)) = with(|a| {
        a.screen.edit(|_| ()); a.paint(); let tree = a.tree(); let e = a.adapter.as_ref().and_then(|d| d.update_if_active(|| tree));
        say("state", &[("after", why.into()), ("text", a.screen.editor.raw_text().into()), ("composing", a.screen.editor.raw_compose().as_ref().map_or(String::new(), |r| a.screen.editor.raw_text()[r.clone()].into())), ("focus", a.screen.focus.0.to_string()), ("status", a.screen.status.clone()), ("dialog", a.screen.dialog.to_string())]);
        (e, a.field(), a.screen.focus == FIELD && !a.screen.dialog, a.text.clone())
    }) else { return };
    if let Some(e) = events { e.raise(); }
    text.setFrame(field);
    let is = unsafe { text.isFirstResponder() };
    if wants && !is { unsafe { text.becomeFirstResponder() }; } else if !wants && is { unsafe { text.resignFirstResponder() }; }
}
pub fn editing(on: bool) { with(|a| if let Some(d) = &a.adapter { if on { unsafe { d.set_text_input_view(Retained::as_ptr(&a.text).cast_mut().cast(), FIELD, TreeId::ROOT) } } else { d.clear_text_input_view() } }); }
pub fn tokenizer(v: &TextView) -> Option<Retained<accesskit_ios::TextTokenizer>> { with(|a| a.adapter.as_ref().map(|d| unsafe { d.text_tokenizer(std::ptr::from_ref(v).cast_mut().cast()) })).flatten() }
pub fn redirect() { if let Some(Some(e)) = with(|a| a.adapter.as_ref().and_then(SubclassingAdapter::redirect_accessibility_focus)) { e.raise(); } }

struct Handler;
impl ActivationHandler for Handler { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { say("accessibility on", &[]); with(|a| a.tree()) } }
impl DeactivationHandler for Handler { fn deactivate_accessibility(&mut self) { say("accessibility off", &[]); } }
impl ActionHandler for Handler { fn do_action(&mut self, r: ActionRequest) { let ok = with(|a| a.screen.act(&r)); say("action", &[("asked", format!("{:?}", r.action)), ("of", r.target_node.0.to_string()), ("data", format!("{:?}", r.data)), ("understood", format!("{ok:?}"))]); changed("action"); } }

declare_class!(
    pub struct Host;
    unsafe impl ClassType for Host { type Super = UIView; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S02Host"; }
    impl DeclaredClass for Host {}
    unsafe impl Host {
        #[method(touchesEnded:withEvent:)]
        fn touchesEnded_withEvent(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
            let Some(t) = (unsafe { touches.anyObject() }) else { return }; let p = unsafe { t.locationInView(Some(self)) };
            with(|a| { let (x, y) = (p.x / a.zoom, (p.y - a.view.safe_top()) / a.zoom); let hit = |x0: f64, y0: f64, x1: f64, y1: f64| x >= x0 && x < x1 && y >= y0 && y < y1;
                if a.screen.dialog { if hit(96.0, 232.0, 232.0, 280.0) { a.screen.press(screen::KEEP); } else if hit(248.0, 232.0, 384.0, 280.0) { a.screen.press(screen::REMOVE); } }
                else if hit(24.0, 96.0, 344.0, 144.0) { a.screen.focus = FIELD; } else if hit(360.0, 96.0, 456.0, 144.0) { a.screen.focus = screen::ADD; a.screen.press(screen::ADD); }
                else if y >= 168.0 { let i = ((y - 168.0) / 44.0) as u64; if (i as usize) < a.screen.items.len() { a.screen.press(NodeId(20 + i)); } } });
            changed("touch");
        }
        #[method(safeAreaInsetsDidChange)]
        fn safeAreaInsetsDidChange(&self) { let i = self.safeAreaInsets(); say("safe area", &[("top", i.top.to_string()), ("left", i.left.to_string()), ("bottom", i.bottom.to_string()), ("right", i.right.to_string())]); }
        #[method(layoutSubviews)]
        fn layoutSubviews(&self) { layout(self); }
        #[method(keyboard:)]
        fn keyboard(&self, n: &NSNotification) { let f: Option<Retained<NSValue>> = unsafe { n.userInfo().and_then(|u| objc2::msg_send_id![&u, objectForKey: objc2_ui_kit::UIKeyboardFrameEndUserInfoKey]) }; if let Some(f) = f { let r: CGRect = unsafe { objc2::msg_send![&f, CGRectValue] }; say("keyboard", &[("frame", format!("{:.0},{:.0} {:.0}x{:.0}", r.origin.x, r.origin.y, r.size.width, r.size.height))]); } }
    }
);
unsafe impl NSObjectProtocol for Host {}
impl Host {
    fn new(m: MainThreadMarker, f: CGRect) -> Retained<Self> { unsafe { msg_send_id![m.alloc::<Self>(), initWithFrame: f] } }
    fn safe_top(&self) -> f64 { self.safeAreaInsets().top }
}
fn layout(v: &Host) {
    let b = v.bounds().size; let k = UIScreen::mainScreen(MainThreadMarker::new().unwrap()).scale(); let (w, h) = ((b.width * k) as u32, (b.height * k) as u32); if w == 0 { return; }
    let top = v.safe_top();
    with(|a| { a.zoom = (b.width / WIDTH).min(1.25); a.screen.scale = a.zoom * k; a.top = top * k; match &mut a.gpu { Some(g) => { g.config.width = w; g.config.height = h; g.surface.configure(&g.device, &g.config); } None => match Gpu::new(v, w, h) { Ok(g) => a.gpu = Some(g), Err(e) => say("no gpu", &[("why", e)]) } } });
    say("layout", &[("points", format!("{}x{}", b.width, b.height)), ("scale", k.to_string())]); changed("layout");
}

declare_class!(
    struct Delegate;
    unsafe impl ClassType for Delegate { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S02Delegate"; }
    impl DeclaredClass for Delegate { type Ivars = RefCell<Option<Retained<UIWindow>>>; }
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl Delegate { #[method_id(init)] fn init(this: objc2::rc::Allocated<Self>) -> Option<Retained<Self>> { let this = this.set_ivars(RefCell::new(None)); unsafe { msg_send_id![super(this), init] } } }
    unsafe impl UIApplicationDelegate for Delegate {
        #[method(application:didFinishLaunchingWithOptions:)]
        fn launched(&self, _: &UIApplication, _: Option<&AnyObject>) -> bool { say("launched", &[]); true }
    }
);
// iOS 27 stops an application built with its kit that has no scene. The property list names this class.
declare_class!(
    struct Scene;
    unsafe impl ClassType for Scene { type Super = UIResponder; type Mutability = mutability::MainThreadOnly; const NAME: &'static str = "S02Scene"; }
    impl DeclaredClass for Scene { type Ivars = RefCell<Option<Retained<UIWindow>>>; }
    unsafe impl NSObjectProtocol for Scene {}
    unsafe impl Scene { #[method_id(init)] fn init(this: objc2::rc::Allocated<Self>) -> Option<Retained<Self>> { let this = this.set_ivars(RefCell::new(None)); unsafe { msg_send_id![super(this), init] } } }
    unsafe impl UISceneDelegate for Scene {
        #[method(scene:willConnectToSession:options:)]
        fn connect(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
            let m = MainThreadMarker::from(self); let scene: &UIWindowScene = unsafe { &*std::ptr::from_ref(scene).cast() };
            let w = unsafe { UIWindow::initWithWindowScene(m.alloc(), scene) }; let bounds = w.bounds(); let c = unsafe { UIViewController::new(m) }; let view = Host::new(m, bounds); let white = unsafe { UIColor::whiteColor() }; view.setBackgroundColor(Some(&white));
            let text = TextView::new(m); unsafe { view.addSubview(&text) };
            let adapter = unsafe { SubclassingAdapter::new(Retained::as_ptr(&view).cast_mut().cast(), Handler, Handler, Handler) };
            APP.with(|a| *a.borrow_mut() = Some(App { screen: Screen::new(1.0), adapter: Some(adapter), gpu: None, view: view.clone(), text, zoom: 1.0, top: 0.0, lost: 0 }));
            unsafe { NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&view, objc2::sel!(keyboard:), Some(objc2_ui_kit::UIKeyboardWillChangeFrameNotification), None); }
            c.setView(Some(&view)); w.setRootViewController(Some(&c)); w.makeKeyAndVisible(); *self.ivars().borrow_mut() = Some(w); say("ready", &[]);
        }
        #[method(sceneDidEnterBackground:)]
        fn background(&self, _: &UIScene) { say("background", &[]); }
        #[method(sceneWillEnterForeground:)]
        fn foreground(&self, _: &UIScene) { say("foreground", &[]); }
        #[method(sceneDidBecomeActive:)]
        fn active(&self, _: &UIScene) { say("active", &[]); changed("active"); }
    }
);
fn main() {
    let _ = (Delegate::class(), Scene::class()); let name = NSString::from_str(Delegate::NAME); let args = Vec::<*mut std::ffi::c_char>::from([std::ptr::null_mut()]);
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" { fn UIApplicationMain(argc: i32, argv: *const *mut std::ffi::c_char, principal: *const NSString, delegate: *const NSString) -> i32; }
    unsafe { UIApplicationMain(0, args.as_ptr(), std::ptr::null(), &raw const *name) };
}
#[allow(unused)] fn _unused(_: &NSObject) {}
