//! Spike S-03 on Android TV: the S-01 screen in a SurfaceView the library owns, with AccessKit's low-level adapter behind
//! the view's own node provider and the system's whole input connection in front of the editor.
#![allow(non_snake_case, reason = "the names Java looks for")]
#[path = "../../../S-01/src/screen.rs"]
mod screen;
use accesskit::{ActionHandler, ActionRequest, ActivationHandler, NodeId, TreeUpdate};
use accesskit_android::{Adapter, PlatformAction, QueuedEvents};
use jni::objects::{JClass, JIntArray, JObject, JString};
use jni::sys::{jboolean, jfloat, jint};
use jni::{Env, EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_sig, jni_str};
use screen::{FIELD, HEADING, Screen, WIDTH};
use std::{cell::RefCell, ffi::CString, ptr::NonNull};

#[link(name = "log")]
unsafe extern "C" { fn __android_log_write(level: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32; }
#[link(name = "android")]
unsafe extern "C" { fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut std::ffi::c_void; fn ANativeWindow_release(w: *mut std::ffi::c_void); }

fn say(kind: &str, fields: &[(&str, String)]) {
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
    let line = CString::new(format!("{{\"event\":{}{}}}", q(kind), fields.iter().map(|(k, v)| format!(",{}:{}", q(k), q(v))).collect::<String>())).unwrap();
    unsafe { __android_log_write(4, c"s03".as_ptr(), line.as_ptr()) };
}

struct Gpu { surface: Option<wgpu::Surface<'static>>, device: wgpu::Device, queue: wgpu::Queue, config: wgpu::SurfaceConfiguration, window: *mut std::ffi::c_void }
struct App { screen: Screen, gpu: Option<Gpu>, density: f64, zoom: f64, top: f64 }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; static ADAPTER: RefCell<Adapter> = RefCell::new(Adapter::default()); }
/// Everything here runs on the UI thread. The adapter has its own cell, since it calls back for the tree.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> R { APP.with(|a| f(a.borrow_mut().as_mut().expect("started"))) }

impl Gpu {
    fn new(window: *mut std::ffi::c_void, w: u32, h: u32) -> Result<Self, String> {
        // Debug names crash the television image's Vulkan driver (vk_common_SetDebugUtilsObjectNameEXT), so none are given.
        let mut asked = wgpu::InstanceDescriptor::new_without_display_handle_from_env(); asked.flags = wgpu::InstanceFlags::empty(); let instance = wgpu::Instance::new(asked);
        let handle = raw_window_handle::AndroidNdkWindowHandle::new(NonNull::new(window).ok_or("no window")?);
        let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(raw_window_handle::RawDisplayHandle::Android(raw_window_handle::AndroidDisplayHandle::new())), raw_window_handle: raw_window_handle::RawWindowHandle::AndroidNdk(handle) }) }.map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() })).map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&adapter); let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).ok_or(format!("no 8-bit format in {:?}", caps.formats))?;
        let mut config = surface.get_default_config(&adapter, w, h).ok_or("no configuration")?; config.usage = wgpu::TextureUsages::COPY_DST; config.format = format; config.view_formats = Vec::new();
        surface.configure(&device, &config); let i = adapter.get_info(); say("gpu", &[("adapter", i.name), ("through", format!("{:?}", i.backend)), ("format", format!("{format:?}"))]); Ok(Self { surface: Some(surface), device, queue, config, window })
    }
}
impl Drop for Gpu { fn drop(&mut self) { self.surface = None; unsafe { ANativeWindow_release(self.window) }; } }
impl App {
    fn paint(&mut self) {
        let (w, h, p) = self.screen.draw(); let Some(g) = &mut self.gpu else { return }; let s = g.surface.as_ref().unwrap();
        let (fw, fh) = (g.config.width as usize, g.config.height as usize); let (w, h, top) = (w as usize, h as usize, self.top as usize);
        let frame = match s.get_current_texture() { wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f, other => { say("no frame", &[("why", format!("{other:?}"))]); s.configure(&g.device, &g.config); return; } };
        let bgra = g.config.format == wgpu::TextureFormat::Bgra8Unorm;
        let mut data = if bgra { [255u8, 246, 248, 255] } else { [248, 246, 255, 255] }.repeat(fw * fh);
        for y in 0..h.min(fh.saturating_sub(top)) { for x in 0..w.min(fw) { let (i, o) = ((y * w + x) * 4, ((y + top) * fw + x) * 4); let c = if bgra { [p[i + 2], p[i + 1], p[i], 255] } else { [p[i], p[i + 1], p[i + 2], 255] }; data[o..o + 4].copy_from_slice(&c); } }
        g.queue.write_texture(frame.texture.as_image_copy(), &data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(fw as u32 * 4), rows_per_image: None }, wgpu::Extent3d { width: fw as u32, height: fh as u32, depth_or_array_layers: 1 });
        g.queue.submit([]); g.queue.present(frame);
        if let Some(r) = self.screen.readable.take() { say("backdrop", &[("the panel read what is behind it", r.to_string())]); }
    }
    /// The tree in the view's pixels, moved below the status bar.
    fn tree(&self) -> TreeUpdate { let mut t = self.screen.tree(); for (_, n) in &mut t.nodes { if let Some(b) = n.bounds() { n.set_bounds(accesskit::Rect { x0: b.x0, y0: b.y0 + self.top, x1: b.x1, y1: b.y1 + self.top }); } } t }
}

struct Handler;
impl ActivationHandler for Handler { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { say("accessibility on", &[]); Some(with(|a| a.tree())) } }
impl ActionHandler for Handler { fn do_action(&mut self, r: ActionRequest) { let ok = with(|a| a.screen.act(&r)); say("action", &[("asked", format!("{:?}", r.action)), ("of", r.target_node.0.to_string()), ("data", format!("{:?}", r.data)), ("understood", ok.to_string())]); } }

type Done<T> = Result<T, jni::errors::Error>;
fn raise(env: &mut Env, host: &JObject, e: Option<QueuedEvents>) -> Done<()> { e.map_or(Ok(()), |e| e.raise(env, host)) }
/// After any change: draw, tell the adapter, and unless the keyboard made the change, tell the keyboard.
fn changed(env: &mut Env, host: &JObject, why: &str) -> Done<()> {
    let tree = with(|a| { a.screen.edit(|_| ()); let s = &a.screen;
        say("state", &[("after", why.into()), ("text", s.editor.raw_text().into()), ("composing", s.editor.raw_compose().as_ref().map_or(String::new(), |r| s.editor.raw_text()[r.clone()].into())), ("focus", s.focus.0.to_string()), ("status", s.status.clone()), ("dialog", s.dialog.to_string())]);
        a.tree() });
    let events = ADAPTER.with(|d| d.borrow_mut().update_if_active(|| tree)); raise(env, host, events)?;
    // Drawn once, on the next frame. A keyboard makes several calls for a letter, and drawing on each stalls the thread.
    env.call_method(host, jni_str!("frame"), jni_sig!("()V"), &[])?;
    if why != "typed" { env.call_method(host, jni_str!("settle"), jni_sig!("()V"), &[])?; }
    Ok(())
}
fn units(t: &str, byte: usize) -> jint { t[..byte].encode_utf16().count() as jint }
fn byte(t: &str, unit: jint) -> usize { let mut n = 0; for (i, c) in t.char_indices() { if n >= unit { return i; } n += c.len_utf16() as jint; } t.len() }

macro_rules! native { ($name:ident($env:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block) => {
    #[unsafe(no_mangle)] pub extern "system" fn $name<'l>(mut e: EnvUnowned<'l>, _: JClass<'l> $(, $a: $t)*) $(-> $r)? { e.with_env(|$env| -> Done<_> { $body }).resolve::<ThrowRuntimeExAndDefault>() } } }

native!(Java_test_prismata_s03_Host_start(_env, _host: JObject<'l>, density: jfloat) { std::panic::set_hook(Box::new(|p| say("panic", &[("what", p.to_string())]))); say("start", &[("density", density.to_string())]); APP.with(|a| *a.borrow_mut() = Some(App { screen: Screen::new(1.0), gpu: None, density: density.into(), zoom: 1.0, top: 0.0 })); Ok(()) });
native!(Java_test_prismata_s03_Host_surface(env, host: JObject<'l>, surface: JObject<'l>, w: jint, h: jint, top: jint) {
    if surface.is_null() { with(|a| a.gpu = None); say("surface", &[("gone", String::new())]); return Ok(()); }
    let window = unsafe { ANativeWindow_fromSurface(env.get_raw(), surface.as_raw()) };
    with(|a| { a.gpu = None; a.top = top.into(); let wide = w > h; let edge = if wide { f64::from(h) * 0.05 } else { 0.0 }; a.top += edge; a.zoom = (f64::from(w) / a.density / WIDTH).min(if wide { (f64::from(h) - a.top - edge) / a.density / screen::HEIGHT } else { 1.25 }); a.screen.scale = a.zoom * a.density; match Gpu::new(window, w as u32, h as u32) { Ok(g) => a.gpu = Some(g), Err(e) => say("no gpu", &[("why", e)]) } });
    say("layout", &[("pixels", format!("{w}x{h}")), ("top", top.to_string())]); changed(env, &host, "layout")
});
native!(Java_test_prismata_s03_Host_touch(env, host: JObject<'l>, x: jfloat, y: jfloat, held: jboolean) {
    with(|a| { let (x, y) = (f64::from(x) / a.screen.scale, (f64::from(y) - a.top) / a.screen.scale); let hit = |x0: f64, y0: f64, x1: f64, y1: f64| x >= x0 && x < x1 && y >= y0 && y < y1;
        if a.screen.dialog { if hit(96.0, 232.0, 232.0, 280.0) { a.screen.press(screen::KEEP); } else if hit(248.0, 232.0, 384.0, 280.0) { a.screen.press(screen::REMOVE); } }
        else if hit(24.0, 96.0, 344.0, 144.0) { a.screen.focus = FIELD; let (tx, ty) = ((x - 40.0) as f32, (y - 108.0) as f32); a.screen.edit(|d| if held { d.select_word_at_point(tx, ty) } else { d.move_to_point(tx, ty) }); }
        else if held {} else if hit(360.0, 96.0, 456.0, 144.0) { a.screen.focus = screen::ADD; a.screen.press(screen::ADD); }
        else if y >= 168.0 { let i = ((y - 168.0) / 44.0) as u64; if (i as usize) < a.screen.items.len() { a.screen.press(NodeId(20 + i)); } } });
    changed(env, &host, if held { "held" } else { "touch" })
});
/// Moves the focus the way the remote points: to the nearest thing that takes it, on that side.
fn step(s: &screen::Screen, button: jint) -> Option<NodeId> {
    let takes = |id: NodeId| if s.dialog { matches!(id, screen::KEEP | screen::REMOVE) } else { matches!(id, FIELD | screen::ADD) || (20..1000).contains(&id.0) };
    let all: Vec<_> = s.tree().nodes.iter().filter(|(id, _)| takes(*id)).filter_map(|(id, n)| Some((*id, n.bounds()?))).collect();
    let from = all.iter().find(|(id, _)| *id == s.focus)?.1; let mid = |a: f64, b: f64| (a + b) / 2.0;
    all.iter().filter(|(id, _)| *id != s.focus).filter_map(|(id, b)| {
        let (along, across) = match button { 1 => (from.y0 - b.y1, b.x0.max(from.x0) - b.x1.min(from.x1)), 2 => (b.y0 - from.y1, b.x0.max(from.x0) - b.x1.min(from.x1)), 5 => (from.x0 - b.x1, b.y0.max(from.y0) - b.y1.min(from.y1)), _ => (b.x0 - from.x1, b.y0.max(from.y0) - b.y1.min(from.y1)) };
        (along > -1.0).then(|| (*id, along + across.max(0.0) * 4.0 + (mid(b.x0, b.x1) - mid(from.x0, from.x1)).abs() * 0.01))
    }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
}
native!(Java_test_prismata_s03_Host_remote(env, host: JObject<'l>, button: jint) -> jboolean {
    let kept = with(|a| match button { 0 => { let f = a.screen.focus; a.screen.press(f); true } 4 if a.screen.dialog => { a.screen.press(screen::KEEP); true } 4 => false, _ => match step(&a.screen, button) { Some(id) => { a.screen.focus = id; true } None => false } });
    if kept { changed(env, &host, "remote")?; } Ok(kept)
});
native!(Java_test_prismata_s03_Host_typed(env, host: JObject<'l>, text: JString<'l>, from: jint, to: jint, cf: jint, ct: jint) {
    let t = text.try_to_string(env)?;
    with(|a| { let (f, e) = (byte(&t, from), byte(&t, to)); let s = &mut a.screen;
        if cf >= 0 && ct > cf { // Put the composition back in as one, so the editor draws and reports it as such.
            let (c0, c1) = (byte(&t, cf), byte(&t, ct)); let rest = format!("{}{}", &t[..c0], &t[c1..]); s.editor.set_text(&rest); s.edit(|d| { d.move_to_byte(c0); d.set_compose(&t[c0..c1], Some((f.saturating_sub(c0).min(c1 - c0), e.saturating_sub(c0).min(c1 - c0)))); });
        } else { s.edit(|d| d.clear_compose()); s.editor.set_text(&t); s.edit(|d| { d.move_to_byte(f); d.extend_selection_to_byte(e); }); } });
    changed(env, &host, "typed")
});
native!(Java_test_prismata_s03_Host_draw(_env) { with(App::paint); Ok(()) });
native!(Java_test_prismata_s03_Host_text(env) -> JString<'l> { let t = with(|a| a.screen.editor.raw_text().to_string()); env.new_string(t) });
native!(Java_test_prismata_s03_Host_state(env) -> JIntArray<'l> {
    let v = with(|a| { let s = &a.screen; let r = s.editor.raw_selection(); let t = s.editor.raw_text(); let c = s.caret(); let top = a.top; [units(t, r.anchor().index()), units(t, r.focus().index()), jint::from(s.focus == FIELD && !s.dialog), c.x0 as jint, (c.y0 + top) as jint, (c.y1 + top) as jint, jint::from(s.dialog)] });
    let out = env.new_int_array(7)?; out.set_region(env, 0, &v)?; Ok(out)
});
native!(Java_test_prismata_s03_Host_node(env, host: JObject<'l>, id: jint) -> JObject<'l> {
    let n = ADAPTER.with(|d| d.borrow_mut().create_accessibility_node_info(&mut Handler, env, &host, id))?;
    // The adapter has no word for a heading. The view builds the node, so it can add one.
    if !n.is_null() { let label = env.call_method(&n, jni_str!("getContentDescription"), jni_sig!("()Ljava/lang/CharSequence;"), &[])?.l()?; let text = env.call_method(&n, jni_str!("getText"), jni_sig!("()Ljava/lang/CharSequence;"), &[])?.l()?;
        let mut is = false; for t in [label, text] { if !t.is_null() { let s = env.call_method(&t, jni_str!("toString"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?; let s = env.cast_local::<JString>(s)?; is |= s.try_to_string(env)? == "Shopping list"; } }
        let _ = HEADING; if is { env.call_method(&n, jni_str!("setHeading"), jni_sig!("(Z)V"), &[true.into()])?; } }
    Ok(n)
});
native!(Java_test_prismata_s03_Host_focused(env, host: JObject<'l>, kind: jint) -> JObject<'l> { ADAPTER.with(|d| d.borrow_mut().find_focus(&mut Handler, env, &host, kind)) });
native!(Java_test_prismata_s03_Host_perform(env, host: JObject<'l>, id: jint, action: jint, arguments: JObject<'l>) -> jboolean {
    let Some(p) = PlatformAction::from_java(env, action, &arguments)? else { return Ok(false) };
    let Some(e) = ADAPTER.with(|d| d.borrow_mut().perform_action(&mut Handler, id, &p)) else { return Ok(false) };
    raise(env, &host, Some(e))?; changed(env, &host, "action")?; Ok(true)
});
native!(Java_test_prismata_s03_Host_hover(env, host: JObject<'l>, action: jint, x: jfloat, y: jfloat) -> jboolean {
    let Some(e) = ADAPTER.with(|d| d.borrow_mut().on_hover_event(&mut Handler, action, x, y)) else { return Ok(false) }; raise(env, &host, Some(e))?; Ok(true)
});
native!(Java_test_prismata_s03_Host_say(env, what: JString<'l>, detail: JString<'l>) { let (w, d) = (what.try_to_string(env)?, detail.try_to_string(env)?); say(&w, &[("what", d)]); Ok(()) });
