//! One changed row in a 10,000-row list, in each style. Prints one JSON line for each.
use std::{alloc::{GlobalAlloc, Layout, System}, hint::black_box, rc::Rc, sync::atomic::{AtomicU64, Ordering::Relaxed}, time::Instant};
use views::{App, Id, Signal, Tree, Update, View, bound, button, button_msg, group, kept, list, rows, text};
struct Count; static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Count { unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Relaxed); unsafe { System.alloc(l) } } unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } } unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { ALLOCS.fetch_add(1, Relaxed); unsafe { System.realloc(p, l, n) } } }
#[global_allocator] static A: Count = Count;
const ROWS: usize = 10_000; const SEEN: usize = 30; const RUNS: usize = 400;
#[derive(Clone)] struct Item { subject: Rc<str>, sender: Rc<str>, version: u64 }
struct Inbox { items: Vec<Item>, first: usize }
#[derive(Clone)] enum Msg { Open(usize) }
fn open(s: &mut Inbox, i: usize) { let it = &mut s.items[i]; it.version += 1; it.subject = format!("Message {i}, opened {}", it.version).into(); }
impl Update<Msg> for Inbox { fn update(&mut self, m: Msg) { let Msg::Open(i) = m; open(self, i); } }
fn inbox() -> Inbox { Inbox { items: (0..ROWS).map(|i| Item { subject: format!("Message {i}").into(), sender: format!("Sender {}", i % 97).into(), version: 0 }).collect(), first: 4_990 } }
fn row(i: usize, it: &Item) -> impl View<Inbox> + use<> { group("row", (text("title", &*it.subject), text("supporting", &*it.sender), button("Open", move |s: &mut Inbox| open(s, i)))) }
fn row_msg(i: usize, it: &Item) -> impl View<Inbox> + use<> { group("row", (text("title", &*it.subject), text("supporting", &*it.sender), button_msg("Open", Msg::Open(i)))) }
fn report(name: &str, tree: &mut Tree, elements: usize, start: f64, mut once: impl FnMut()) { let _ = tree; let mut t = Vec::new(); once(); let a = ALLOCS.load(Relaxed); once(); let allocs = ALLOCS.load(Relaxed) - a; for _ in 0..RUNS { let s = Instant::now(); once(); t.push(s.elapsed().as_nanos() as f64 / 1000.0); } t.sort_by(f64::total_cmp); println!("{{\"case\":\"{name}\",\"us\":{:.2},\"us_median\":{:.2},\"allocations\":{allocs},\"elements\":{elements},\"first_ms\":{start:.2}}}", t[0], t[RUNS / 2]); }
fn case<V: View<Inbox>, F: Fn(&Inbox) -> V>(name: &str, describe: F) {
    let s = Instant::now(); let mut a = App::new(inbox(), describe); let start = s.elapsed().as_secs_f64() * 1000.0; let live = a.tree.live();
    let list = a.tree.get(a.root).children.clone(); let r: Id = list[list.len() / 2 + list.len() % 2]; let b = a.tree.get(r).children[2]; let title = a.tree.get(r).children[0]; let before = a.tree.get(title).text.clone();
    a.tree.touched = 0; assert!(a.press(b)); assert_eq!(a.tree.touched, 1, "{name}: one element changes"); assert_ne!(a.tree.get(title).text, before);
    let mut none = Tree::default(); report(name, &mut none, live, start, || { black_box(a.press(b)); });
}
fn main() {
    case("closures, every row", |s| rows(s.items.iter().enumerate().map(|(i, it)| (i as u64, row(i, it)))));
    case("closures, every row, erased", |s| rows(s.items.iter().enumerate().map(|(i, it)| (i as u64, row(i, it).any()))));
    case("messages, every row, erased", |s| rows(s.items.iter().enumerate().map(|(i, it)| (i as u64, row_msg(i, it).any()))));
    case("closures, unchanged rows skipped, erased", |s| { let items: Rc<Vec<Item>> = Rc::new(s.items.clone()); kept(Rc::new(items.iter().enumerate().map(|(i, it)| (i as u64, it.version)).collect()), move |i| row(i, &items[i]).any()) });
    case("closures, 30 rows in view, erased", |s| rows((s.first..s.first + SEEN).map(|i| (i as u64, row(i, &s.items[i]).any()))));
    case("closures, a list that asks for the rows in view, erased", |s| list(s.items.len(), |s: &Inbox, i| row(i, &s.items[i]).any()));
    case("messages, 30 rows in view, erased", |s| rows((s.first..s.first + SEEN).map(|i| (i as u64, row_msg(i, &s.items[i]).any()))));
    // Signals: each row's subject is one, and its handler sets it.
    let s = Instant::now(); let items: Rc<Vec<Signal<Item>>> = Rc::new(inbox().items.into_iter().map(Signal::new).collect());
    let mut a = App::new((), |(): &()| rows(items.iter().enumerate().map(|(i, it)| (i as u64, group("row", (bound("title", it, |i| i.subject.to_string()), text("supporting", it.with(|i| i.sender.to_string())), button("Open", |(): &mut ()| {}))).any()))));
    let start = s.elapsed().as_secs_f64() * 1000.0; let live = a.tree.live(); let one = items[5_000].clone(); a.tree.touched = 0; let mut tree = std::mem::take(&mut a.tree);
    let mut set = |tree: &mut Tree| one.set(tree, |it| { it.version += 1; it.subject = format!("Message 5000, opened {}", it.version).into(); }); set(&mut tree); assert_eq!(tree.touched, 1);
    let mut none = Tree::default(); report("signals, every row", &mut none, live, start, || set(&mut tree));
}
