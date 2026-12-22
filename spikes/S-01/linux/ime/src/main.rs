use std::{thread::sleep, time::Duration};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, globals::{GlobalListContents, registry_queue_init}, protocol::{wl_registry::WlRegistry, wl_seat::{self, WlSeat}}};
use wayland_protocols_misc::zwp_input_method_v2::client::{zwp_input_method_manager_v2::ZwpInputMethodManagerV2, zwp_input_method_v2::{self, ZwpInputMethodV2}};
#[derive(Default)]
struct S { serial: u32, active: bool }
impl Dispatch<WlRegistry, GlobalListContents> for S { fn event(_: &mut Self, _: &WlRegistry, _: wayland_client::protocol::wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {} }
impl Dispatch<WlSeat, ()> for S { fn event(_: &mut Self, _: &WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }
delegate_noop!(S: ignore ZwpInputMethodManagerV2);
impl Dispatch<ZwpInputMethodV2, ()> for S { fn event(s: &mut Self, _: &ZwpInputMethodV2, e: zwp_input_method_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) { use zwp_input_method_v2::Event as E; match e { E::Activate => s.active = true, E::Deactivate => s.active = false, E::Done => s.serial += 1, E::SurroundingText { text, cursor, anchor } => println!("told the surrounding text: '{text}' {cursor} {anchor}"), E::ContentType { hint, purpose } => println!("told the content type: {hint:?} {purpose:?}"), E::Unavailable => println!("another input method is running"), _ => {} } } }
fn main() {
    let c = Connection::connect_to_env().unwrap(); let (g, mut q) = registry_queue_init::<S>(&c).unwrap(); let h = q.handle();
    let seat: WlSeat = g.bind(&h, 1..=7, ()).unwrap(); let m: ZwpInputMethodManagerV2 = g.bind(&h, 1..=1, ()).unwrap(); let im = m.get_input_method(&seat, &h, ()); let mut s = S::default();
    for _ in 0..200 { q.roundtrip(&mut s).unwrap(); if s.active { break; } sleep(Duration::from_millis(100)); }
    println!("active {} serial {}", s.active, s.serial);
    let mut go = |what: &str, f: &dyn Fn()| { q.roundtrip(&mut s).unwrap(); println!("{what}"); f(); im.commit(s.serial); q.roundtrip(&mut s).unwrap(); sleep(Duration::from_millis(400)); };
    for t in ["に", "にほん", "日本"] { go(&format!("compose {t}"), &|| im.set_preedit_string(t.into(), t.len() as i32, t.len() as i32)); }
    go("commit 日本", &|| im.commit_string("日本".into()));
    go("compose شاي", &|| im.set_preedit_string("شاي".into(), 6, 6)); go("commit شاي", &|| im.commit_string("شاي".into()));
    go("commit an emoji with nothing composed", &|| im.commit_string("🍵".into()));
    go("replace the two characters before the caret with 茶 (reconversion)", &|| { im.delete_surrounding_text(10, 0); im.commit_string("茶".into()); });
    go("cancel a composition", &|| im.set_preedit_string("x".into(), 1, 1)); go("  empty", &|| im.set_preedit_string(String::new(), 0, 0));
}
