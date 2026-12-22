//! Spike S-01: one window, hosted by winit and drawn through wgpu, with an AccessKit tree. It writes what
//! happens to it, one JSON line an event, so a screen reader's own log can be set beside it.
//!   s01 [--script] [--show] [--scale N] [--png FILE] [--seconds N]
//! On macOS it is never shown unless asked, and never takes the focus: it runs on a Mac someone is using.
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod win;
mod screen;
use accesskit_winit::{Adapter, Event as AxEvent, WindowEvent as Ax};
use screen::{FIELD, HEIGHT, Screen, WIDTH};
use std::{sync::Arc, time::{Duration, Instant}};
use winit::{application::ApplicationHandler, dpi::{LogicalSize, PhysicalPosition, PhysicalSize}, event::{ElementState, Ime, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy}, keyboard::{Key, NamedKey}, window::{ImePurpose, Window, WindowId}};

pub fn say(kind: &str, fields: &[(&str, String)]) {
    let q = |s: &str| { let mut o = String::from("\""); for c in s.chars() { match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), c if c < ' ' => o.push(' '), c => o.push(c) } } o.push('"'); o };
    println!("{{\"event\":{}{}}}", q(kind), fields.iter().map(|(k, v)| format!(",{}:{}", q(k), q(v))).collect::<String>());
}

pub enum User { Ax(AxEvent), Step(usize), Walk(usize) }
impl From<AxEvent> for User { fn from(e: AxEvent) -> Self { Self::Ax(e) } }

struct Gpu { surface: wgpu::Surface<'static>, device: wgpu::Device, queue: wgpu::Queue, config: wgpu::SurfaceConfiguration }
impl Gpu {
    fn new(window: &Arc<Window>) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&adapter); let i = adapter.get_info();
        say("gpu", &[("backend", format!("{:?}", i.backend)), ("adapter", i.name), ("copy", caps.usages.contains(wgpu::TextureUsages::COPY_DST).to_string()), ("alpha", format!("{:?}", caps.alpha_modes))]);
        if !caps.usages.contains(wgpu::TextureUsages::COPY_DST) { return Err("the surface takes no copies".into()); }
        let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).ok_or("no 8-bit format")?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("no configuration")?; config.usage = wgpu::TextureUsages::COPY_DST; config.format = format; config.view_formats = Vec::new();
        surface.configure(&device, &config); Ok(Self { surface, device, queue, config })
    }
    fn show(&mut self, w: u16, h: u16, p: &[u8]) -> Result<(), String> {
        let (w, h) = (u32::from(w), u32::from(h));
        if (self.config.width, self.config.height) != (w, h) { self.config.width = w; self.config.height = h; self.surface.configure(&self.device, &self.config); }
        let frame = match self.surface.get_current_texture() { wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f, other => return Err(format!("{other:?}")) };
        let data: Vec<u8> = if self.config.format == wgpu::TextureFormat::Bgra8Unorm { p.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect() } else { p.to_vec() };
        self.queue.write_texture(frame.texture.as_image_copy(), &data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.queue.submit([]); self.queue.present(frame); Ok(())
    }
}

struct Args { script: bool, walk: bool, show: bool, scale: Option<f64>, seconds: u64, png: Option<String> }
struct App { args: Args, proxy: EventLoopProxy<User>, window: Option<Arc<Window>>, adapter: Option<Adapter>, gpu: Option<Gpu>, screen: Screen, end: Option<Instant>, shift: bool, frames: u32, told: bool, caret: Option<[i64; 4]>, ime: Option<bool> }

impl App {
    fn changed(&mut self) {
        let s = &mut self.screen; s.edit(|_| ()); let tree = s.tree();
        if let Some(a) = &mut self.adapter { a.update_if_active(|| tree); }
        if let Some(w) = &self.window { let c = self.screen.caret(); let on = self.screen.focus == FIELD && !self.screen.dialog;
            // Only when it changed: on Wayland each call brings an input-method event back, so answering every event with a call never ends.
            let at = [c.x0 as i64, c.y0 as i64, c.x1 as i64, c.y1 as i64]; if self.caret != Some(at) { self.caret = Some(at); w.set_ime_cursor_area(PhysicalPosition::new(c.x0, c.y0), PhysicalSize::new((c.x1 - c.x0).max(1.0), c.y1 - c.y0)); }
            if self.ime != Some(on) { self.ime = Some(on); w.set_ime_allowed(on); } w.request_redraw(); }
    }
    fn paint(&mut self) {
        let (w, h, p) = self.screen.draw(); self.frames += 1;
        if let Some(r) = self.screen.readable.take() { say("backdrop", &[("the panel read what is behind it", r.to_string())]); }
        if let Some(f) = &self.args.png { std::fs::write(format!("{f}.{}.rgba", self.frames), &p).ok(); if !self.told { say("size", &[("w", w.to_string()), ("h", h.to_string())]); } }
        if let Some(g) = &mut self.gpu { match g.show(w, h, &p) { Ok(()) if !self.told => say("presented", &[("w", w.to_string()), ("h", h.to_string())]), Ok(()) => {}, Err(e) if !self.told => say("not presented", &[("why", e)]), Err(_) => {} } }
        self.told = true;
    }
    /// Moves through the screen by itself, so that a screen reader speaks with no key pressed.
    fn walk(&mut self, i: usize, el: &ActiveEventLoop) {
        use accesskit::NodeId as N; let s = &mut self.screen;
        let what = match i {
            0 => { s.focus = screen::ADD; "focus Add" } 1 => { s.focus = FIELD; "focus the field" }
            2 => { s.edit(|d| d.insert_or_replace_selection("a")); "type a" } 3 => { s.edit(|d| d.move_left()); "caret left" } 4 => { s.edit(|d| d.move_left()); "caret left" }
            5 => { s.press(screen::ADD); "press Add" } 6 => { s.chosen = 0; s.focus = N(20); "focus Bread" } 7 => { s.chosen = 1; s.focus = N(21); "focus the Arabic item" } 8 => { s.chosen = 2; s.focus = N(22); "focus the Japanese item" }
            9 => { s.press(N(22)); "choose it, which asks" } 10 => { s.focus = screen::REMOVE; "focus Remove" } 11 => { s.press(screen::KEEP); "press Keep" } 40 => { el.exit(); return; } _ => "wait",
        };
        say("walk", &[("doing", what.into())]); self.changed();
    }
    fn state(&self, why: &str) { say("state", &[("after", why.into()), ("text", self.screen.editor.raw_text().into()), ("composing", self.screen.editor.raw_compose().as_ref().map_or(String::new(), |r| self.screen.editor.raw_text()[r.clone()].into())), ("focus", format!("{:?}", self.screen.focus.0)), ("status", self.screen.status.clone()), ("dialog", self.screen.dialog.to_string())]); }
}

impl ApplicationHandler<User> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() { return; }
        let a = Window::default_attributes().with_title("Prismata S-01").with_visible(false).with_active(self.args.show || !cfg!(target_os = "macos")).with_resizable(false).with_inner_size(LogicalSize::new(WIDTH, HEIGHT));
        let w = Arc::new(el.create_window(a).expect("a window"));
        self.adapter = Some(Adapter::with_event_loop_proxy(el, &w, self.proxy.clone()));
        let scale = self.args.scale.unwrap_or_else(|| w.scale_factor()); self.screen.scale = scale;
        if self.args.scale.is_some() { let _ = w.request_inner_size(PhysicalSize::new(WIDTH * scale, HEIGHT * scale)); }
        say("window", &[("scale", w.scale_factor().to_string()), ("drawn at", scale.to_string()), ("theme", format!("{:?}", w.theme())), ("monitors", el.available_monitors().count().to_string()), ("system theme", format!("{:?}", el.system_theme()))]);
        w.set_ime_purpose(ImePurpose::Normal);
        match Gpu::new(&w) { Ok(g) => self.gpu = Some(g), Err(e) => say("no gpu", &[("why", e)]) }
        if self.args.show || !cfg!(target_os = "macos") { w.set_visible(true); w.focus_window(); }
        self.window = Some(w); self.changed(); self.paint();
        self.end = (self.args.seconds > 0).then(|| Instant::now() + Duration::from_secs(self.args.seconds));
        if self.args.script { let p = self.proxy.clone(); std::thread::spawn(move || for i in 0.. { std::thread::sleep(Duration::from_millis(250)); if p.send_event(User::Step(i)).is_err() { break; } }); }
        if self.args.walk { let p = self.proxy.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(6)); for i in 0.. { if p.send_event(User::Walk(i)).is_err() { break; } std::thread::sleep(Duration::from_millis(2600)); } }); }
        say("ready", &[]);
    }
    fn user_event(&mut self, el: &ActiveEventLoop, e: User) {
        match e {
            User::Ax(AxEvent { window_event, .. }) => match window_event {
                Ax::InitialTreeRequested => { say("accessibility on", &[]); self.changed(); }
                Ax::ActionRequested(r) => { let ok = self.screen.act(&r); say("action", &[("asked", format!("{:?}", r.action)), ("of", r.target_node.0.to_string()), ("data", format!("{:?}", r.data)), ("understood", ok.to_string())]); self.changed(); self.state("action"); }
                Ax::AccessibilityDeactivated => say("accessibility off", &[]),
            },
            User::Walk(i) => self.walk(i, el),
            #[cfg(target_os = "macos")]
            User::Step(i) => { let w = self.window.clone().unwrap(); if mac::step(i, &w) { el.exit(); } self.state(&format!("step {i}")); }
            #[cfg(windows)]
            User::Step(i) => { let _ = el; if let Some(w) = &self.window { win::step(i, w); } }
            #[cfg(not(any(target_os = "macos", windows)))]
            User::Step(_) => { let _ = el; }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        if let (Some(a), Some(w)) = (&mut self.adapter, &self.window) { a.process_event(w, &e); }
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
            WindowEvent::Focused(f) => { say("focused", &[("now", f.to_string())]); self.changed(); }
            WindowEvent::ThemeChanged(t) => say("theme", &[("now", format!("{t:?}"))]),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => { say("scale", &[("now", scale_factor.to_string())]); self.screen.scale = self.args.scale.unwrap_or(scale_factor); self.changed(); }
            WindowEvent::Ime(i) => { say("ime", &[("got", format!("{i:?}"))]); match i { Ime::Preedit(t, c) if !t.is_empty() => self.screen.edit(|d| d.set_compose(&t, c)), Ime::Preedit(..) => self.screen.edit(|d| d.clear_compose()), Ime::Commit(t) => self.screen.edit(|d| d.insert_or_replace_selection(&t)), _ => {} } self.changed(); self.state("ime"); }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                say("key", &[("key", format!("{:?}", event.logical_key)), ("text", event.text.as_ref().map_or(String::new(), ToString::to_string))]);
                let s = &mut self.screen; let (f, shift) = (s.focus, self.shift);
                match &event.logical_key {
                    Key::Named(NamedKey::Tab) => s.advance_focus(shift),
                    Key::Named(NamedKey::Escape) if s.dialog => s.press(screen::KEEP),
                    Key::Named(NamedKey::Enter | NamedKey::Space) if f != FIELD => s.press(f),
                    Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp) if f.0 >= 20 && f.0 < 1000 => { let n = if event.logical_key == Key::Named(NamedKey::ArrowDown) { (s.chosen + 1).min(s.items.len() - 1) } else { s.chosen.saturating_sub(1) }; s.chosen = n; s.focus = accesskit::NodeId(20 + n as u64); }
                    Key::Named(NamedKey::ArrowLeft) if f == FIELD => s.edit(|d| if shift { d.select_left() } else { d.move_left() }),
                    Key::Named(NamedKey::ArrowRight) if f == FIELD => s.edit(|d| if shift { d.select_right() } else { d.move_right() }),
                    Key::Named(NamedKey::Home) if f == FIELD => s.edit(|d| d.move_to_line_start()),
                    Key::Named(NamedKey::End) if f == FIELD => s.edit(|d| d.move_to_line_end()),
                    Key::Named(NamedKey::Backspace) if f == FIELD => s.edit(|d| d.backdelete()),
                    _ if f == FIELD => if let Some(t) = &event.text && !t.chars().any(char::is_control) { let t = t.to_string(); s.edit(|d| d.insert_or_replace_selection(&t)); },
                    _ => {}
                }
                self.changed(); self.state("key");
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) { if let Some(end) = self.end { if Instant::now() >= end { say("done", &[("frames", self.frames.to_string())]); el.exit(); } else { el.set_control_flow(ControlFlow::WaitUntil(end)); } } }
}

fn main() {
    let v: Vec<String> = std::env::args().collect(); let has = |n: &str| v.iter().any(|a| a == n); let val = |n: &str| v.iter().position(|a| a == n).and_then(|i| v.get(i + 1)).cloned();
    let args = Args { script: has("--script"), walk: has("--walk"), show: has("--show"), scale: val("--scale").and_then(|s| s.parse().ok()), seconds: val("--seconds").and_then(|s| s.parse().ok()).unwrap_or(20), png: val("--png") };
    let mut b = EventLoop::<User>::with_user_event();
    #[cfg(target_os = "macos")]
    { use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS}; if !args.show { b.with_activation_policy(ActivationPolicy::Prohibited).with_activate_ignoring_other_apps(false).with_default_menu(false); } }
    let el = b.build().expect("an event loop"); let proxy = el.create_proxy();
    let mut app = App { args, proxy, window: None, adapter: None, gpu: None, screen: Screen::new(1.0), end: None, shift: false, frames: 0, told: false, caret: None, ime: None };
    el.run_app(&mut app).expect("a run");
}
