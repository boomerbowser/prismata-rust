//! The design's view model (01 §5), small enough to measure: a tree that is not generic, views that are, erasure at a
//! component's boundary, and the message and signal styles as thin layers over the same views.
use std::{any::Any, cell::RefCell, rc::Rc};

/// An element of the retained tree.
pub type Id = u32;
#[derive(Default, Debug)]
pub struct Element { pub kind: &'static str, pub text: String, pub children: Vec<Id>, pub path: Vec<u32>, live: bool }
#[derive(Default)]
pub struct Tree { nodes: Vec<Element>, free: Vec<Id>, pub touched: u64 }
impl Tree {
    pub fn add(&mut self, kind: &'static str, text: &str, children: Vec<Id>, path: &[u32]) -> Id {
        self.touched += 1; let e = Element { kind, text: text.into(), children, path: path.to_vec(), live: true };
        if let Some(i) = self.free.pop() { self.nodes[i as usize] = e; i } else { self.nodes.push(e); self.nodes.len() as Id - 1 }
    }
    pub fn drop(&mut self, i: Id) { self.touched += 1; self.nodes[i as usize].live = false; self.free.push(i); }
    pub fn get(&self, i: Id) -> &Element { &self.nodes[i as usize] }
    pub fn set_text(&mut self, i: Id, t: &str) { self.touched += 1; let s = &mut self.nodes[i as usize].text; s.clear(); s.push_str(t); }
    pub fn set_children(&mut self, i: Id, c: Vec<Id>) { self.touched += 1; self.nodes[i as usize].children = c; }
    pub fn live(&self) -> usize { self.nodes.iter().filter(|n| n.live).count() }
    pub fn find(&self, kind: &str) -> Vec<Id> { (0..self.nodes.len() as Id).filter(|i| { let n = self.get(*i); n.live && n.kind == kind }).collect() }
}
pub struct Cx<'a> { pub tree: &'a mut Tree, path: Vec<u32> }
impl Cx<'_> { fn at<R>(&mut self, i: u32, f: impl FnOnce(&mut Self) -> R) -> R { self.path.push(i); let r = f(self); self.path.pop(); r } }

/// A view: a value rebuilt when the state changes, and compared with the one before.
pub trait View<S: 'static>: 'static {
    type Memo: 'static;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo);
    /// Returns the element, which is another one when the view had to be replaced.
    fn rebuild(&self, prev: &Self, s: &S, memo: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id;
    fn teardown(&self, memo: &mut Self::Memo, cx: &mut Cx<'_>, id: Id);
    fn event(&self, memo: &mut Self::Memo, path: &[u32], state: &mut S) -> bool;
    fn any(self) -> AnyView<S> where Self: Sized { AnyView(Box::new(self)) }
}

pub struct Text { kind: &'static str, text: String }
pub fn text(kind: &'static str, t: impl Into<String>) -> Text { Text { kind, text: t.into() } }
impl<S: 'static> View<S> for Text {
    type Memo = ();
    fn build(&self, _: &S, cx: &mut Cx<'_>) -> (Id, ()) { let p = std::mem::take(&mut cx.path); let i = cx.tree.add(self.kind, &self.text, Vec::new(), &p); cx.path = p; (i, ()) }
    fn rebuild(&self, prev: &Self, _: &S, (): &mut (), cx: &mut Cx<'_>, id: Id) -> Id { if self.text != prev.text { cx.tree.set_text(id, &self.text); } id }
    fn teardown(&self, (): &mut (), cx: &mut Cx<'_>, id: Id) { cx.tree.drop(id); }
    fn event(&self, (): &mut (), _: &[u32], _: &mut S) -> bool { false }
}

pub struct Button<F> { label: Text, press: F }
pub fn button<S: 'static, F: Fn(&mut S) + 'static>(label: impl Into<String>, press: F) -> Button<F> { Button { label: text("action", label), press } }
impl<S: 'static, F: Fn(&mut S) + 'static> View<S> for Button<F> {
    type Memo = ();
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, ()) { View::<S>::build(&self.label, s, cx) }
    fn rebuild(&self, prev: &Self, s: &S, m: &mut (), cx: &mut Cx<'_>, id: Id) -> Id { View::<S>::rebuild(&self.label, &prev.label, s, m, cx, id) }
    fn teardown(&self, m: &mut (), cx: &mut Cx<'_>, id: Id) { View::<S>::teardown(&self.label, m, cx, id); }
    fn event(&self, (): &mut (), path: &[u32], s: &mut S) -> bool { if path.is_empty() { (self.press)(s); } path.is_empty() }
}

/// The message style: a message is a closure that calls `update`.
pub trait Update<M>: 'static { fn update(&mut self, m: M); }
pub fn button_msg<S: Update<M>, M: Clone + 'static>(label: impl Into<String>, m: M) -> Button<impl Fn(&mut S) + 'static> { button(label, move |s: &mut S| s.update(m.clone())) }

/// The signal style: a bound text changes its element itself, and the screen is described once.
type Subscriber<T> = Box<dyn Fn(&T, &mut Tree)>;
pub struct Signal<T>(Rc<(RefCell<T>, RefCell<Vec<Subscriber<T>>>)>);
impl<T> Clone for Signal<T> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<T: 'static> Signal<T> {
    pub fn new(v: T) -> Self { Self(Rc::new((RefCell::new(v), RefCell::new(Vec::new())))) }
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R { f(&self.0.0.borrow()) }
    pub fn set(&self, tree: &mut Tree, f: impl FnOnce(&mut T)) { f(&mut self.0.0.borrow_mut()); let v = self.0.0.borrow(); for s in self.0.1.borrow().iter() { s(&v, tree); } }
}
pub struct Bound<T> { kind: &'static str, to: Signal<T>, read: fn(&T) -> String }
pub fn bound<T: 'static>(kind: &'static str, to: &Signal<T>, read: fn(&T) -> String) -> Bound<T> { Bound { kind, to: to.clone(), read } }
impl<S: 'static, T: 'static> View<S> for Bound<T> {
    type Memo = ();
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, ()) { let t = self.to.with(self.read); let (i, ()) = View::<S>::build(&text(self.kind, t), s, cx); let read = self.read; self.to.0.1.borrow_mut().push(Box::new(move |v, tree| tree.set_text(i, &read(v)))); (i, ()) }
    fn rebuild(&self, _: &Self, _: &S, (): &mut (), _: &mut Cx<'_>, id: Id) -> Id { id }
    fn teardown(&self, (): &mut (), cx: &mut Cx<'_>, id: Id) { cx.tree.drop(id); }
    fn event(&self, (): &mut (), _: &[u32], _: &mut S) -> bool { false }
}

/// Several views in a row, as a tuple.
pub trait Views<S: 'static>: 'static {
    type Memos: 'static;
    fn build_all(&self, s: &S, cx: &mut Cx<'_>) -> (Vec<Id>, Self::Memos);
    fn rebuild_all(&self, prev: &Self, s: &S, m: &mut Self::Memos, cx: &mut Cx<'_>, ids: &mut [Id]) -> bool;
    fn teardown_all(&self, m: &mut Self::Memos, cx: &mut Cx<'_>, ids: &[Id]);
    fn event_in(&self, m: &mut Self::Memos, path: &[u32], s: &mut S) -> bool;
}
macro_rules! tuples { ($($t:ident $i:tt),+) => {
    impl<S: 'static, $($t: View<S>),+> Views<S> for ($($t,)+) {
        type Memos = ($($t::Memo,)+);
        fn build_all(&self, s: &S, cx: &mut Cx<'_>) -> (Vec<Id>, Self::Memos) { let mut ids = Vec::new(); let m = ($({ let (id, m) = cx.at($i, |cx| self.$i.build(s, cx)); ids.push(id); m },)+); (ids, m) }
        fn rebuild_all(&self, prev: &Self, s: &S, m: &mut Self::Memos, cx: &mut Cx<'_>, ids: &mut [Id]) -> bool { let mut moved = false; $(let id = cx.at($i, |cx| self.$i.rebuild(&prev.$i, s, &mut m.$i, cx, ids[$i])); moved |= id != ids[$i]; ids[$i] = id;)+ moved }
        fn teardown_all(&self, m: &mut Self::Memos, cx: &mut Cx<'_>, ids: &[Id]) { $(self.$i.teardown(&mut m.$i, cx, ids[$i]);)+ }
        fn event_in(&self, m: &mut Self::Memos, path: &[u32], s: &mut S) -> bool { match path { $([$i, rest @ ..] => self.$i.event(&mut m.$i, rest, s),)+ _ => false } }
    } } }
tuples!(A 0); tuples!(A 0, B 1); tuples!(A 0, B 1, C 2); tuples!(A 0, B 1, C 2, D 3); tuples!(A 0, B 1, C 2, D 3, E 4); tuples!(A 0, B 1, C 2, D 3, E 4, F 5);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6); tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);

pub struct Group<V> { kind: &'static str, children: V }
pub fn group<V>(kind: &'static str, children: V) -> Group<V> { Group { kind, children } }
impl<S: 'static, V: Views<S>> View<S> for Group<V> {
    type Memo = (V::Memos, Vec<Id>);
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo) { let (ids, m) = self.children.build_all(s, cx); let p = std::mem::take(&mut cx.path); let i = cx.tree.add(self.kind, "", ids.clone(), &p); cx.path = p; (i, (m, ids)) }
    fn rebuild(&self, prev: &Self, s: &S, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id { if self.children.rebuild_all(&prev.children, s, &mut m.0, cx, &mut m.1) { cx.tree.set_children(id, m.1.clone()); } id }
    fn teardown(&self, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) { self.children.teardown_all(&mut m.0, cx, &m.1); cx.tree.drop(id); }
    fn event(&self, m: &mut Self::Memo, path: &[u32], s: &mut S) -> bool { self.children.event_in(&mut m.0, path, s) }
}

/// A view with its type forgotten: what a component returns at its boundary.
pub struct AnyView<S: 'static>(Box<dyn Erased<S>>);
trait Erased<S: 'static>: 'static {
    fn as_any(&self) -> &dyn Any;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Box<dyn Any>);
    fn rebuild(&self, prev: &dyn Any, s: &S, m: &mut Box<dyn Any>, cx: &mut Cx<'_>, id: Id) -> Option<Id>;
    fn teardown(&self, m: &mut Box<dyn Any>, cx: &mut Cx<'_>, id: Id);
    fn event(&self, m: &mut Box<dyn Any>, path: &[u32], s: &mut S) -> bool;
}
impl<S: 'static, V: View<S>> Erased<S> for V {
    fn as_any(&self) -> &dyn Any { self }
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Box<dyn Any>) { let (i, m) = View::build(self, s, cx); (i, Box::new(m)) }
    fn rebuild(&self, prev: &dyn Any, s: &S, m: &mut Box<dyn Any>, cx: &mut Cx<'_>, id: Id) -> Option<Id> { Some(View::rebuild(self, prev.downcast_ref::<V>()?, s, m.downcast_mut()?, cx, id)) }
    fn teardown(&self, m: &mut Box<dyn Any>, cx: &mut Cx<'_>, id: Id) { if let Some(m) = m.downcast_mut() { View::teardown(self, m, cx, id); } }
    fn event(&self, m: &mut Box<dyn Any>, path: &[u32], s: &mut S) -> bool { m.downcast_mut().is_some_and(|m| View::event(self, m, path, s)) }
}
impl<S: 'static> View<S> for AnyView<S> {
    type Memo = Box<dyn Any>;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo) { (*self.0).build(s, cx) }
    fn rebuild(&self, prev: &Self, s: &S, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id { if let Some(i) = (*self.0).rebuild((*prev.0).as_any(), s, m, cx, id) { return i; } (*prev.0).teardown(m, cx, id); let (i, new) = (*self.0).build(s, cx); *m = new; i }
    fn teardown(&self, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) { (*self.0).teardown(m, cx, id); }
    fn event(&self, m: &mut Self::Memo, path: &[u32], s: &mut S) -> bool { (*self.0).event(m, path, s) }
    fn any(self) -> AnyView<S> { self }
}

/// Rows with keys, each described from its item. `same` lets a row whose item did not change be skipped.
pub struct Rows<V> { rows: Vec<(u64, u64, Option<V>)> }
/// Every row is described again.
pub fn rows<V>(all: impl Iterator<Item = (u64, V)>) -> Rows<V> { Rows { rows: all.map(|(k, v)| (k, 0, Some(v))).collect() } }
/// A row is described only if its version differs from the last: `describe` runs inside the comparison.
pub struct Kept<S, D> { keys: Rc<Vec<(u64, u64)>>, describe: D, of: std::marker::PhantomData<fn(S)> }
pub fn kept<S: 'static, V: View<S>, D: Fn(usize) -> V + 'static>(keys: Rc<Vec<(u64, u64)>>, describe: D) -> Kept<S, D> { Kept { keys, describe, of: std::marker::PhantomData } }
pub struct Row<V, M> { key: u64, version: u64, view: V, memo: M, id: Id }
fn at_key<V, M>(old: &[Row<V, M>], from: usize, key: u64) -> Option<usize> { if old.get(from).is_some_and(|r| r.key == key) { return Some(from); } old.iter().position(|r| r.key == key) }
impl<S: 'static, V: View<S>, D: Fn(usize) -> V + 'static> View<S> for Kept<S, D> {
    type Memo = Vec<Row<V, V::Memo>>;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo) { let mut m = Vec::with_capacity(self.keys.len()); for (i, (key, version)) in self.keys.iter().enumerate() { let view = (self.describe)(i); let (id, memo) = cx.at(*key as u32, |cx| view.build(s, cx)); m.push(Row { key: *key, version: *version, view, memo, id }); } let ids = m.iter().map(|r| r.id).collect(); let p = std::mem::take(&mut cx.path); let i = cx.tree.add("list", "", ids, &p); cx.path = p; (i, m) }
    fn rebuild(&self, _: &Self, s: &S, old: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id {
        let same = old.len() == self.keys.len() && old.iter().zip(self.keys.iter()).all(|(r, k)| r.key == k.0);
        if same { let mut moved = false; for (i, (r, k)) in old.iter_mut().zip(self.keys.iter()).enumerate() { if r.version == k.1 { continue; } let v = (self.describe)(i); let n = cx.at(r.key as u32, |cx| v.rebuild(&r.view, s, &mut r.memo, cx, r.id)); moved |= n != r.id; r.id = n; r.view = v; r.version = k.1; } if moved { cx.tree.set_children(id, old.iter().map(|r| r.id).collect()); } return id; }
        let mut was: std::collections::HashMap<u64, Row<V, V::Memo>> = std::mem::take(old).into_iter().map(|r| (r.key, r)).collect();
        for (i, (key, version)) in self.keys.iter().enumerate() { match was.remove(key) { Some(mut r) => { if r.version != *version { let v = (self.describe)(i); r.id = cx.at(*key as u32, |cx| v.rebuild(&r.view, s, &mut r.memo, cx, r.id)); r.view = v; r.version = *version; } old.push(r); } None => { let view = (self.describe)(i); let (n, memo) = cx.at(*key as u32, |cx| view.build(s, cx)); old.push(Row { key: *key, version: *version, view, memo, id: n }); } } }
        for (_, mut r) in was { r.view.teardown(&mut r.memo, cx, r.id); } cx.tree.set_children(id, old.iter().map(|r| r.id).collect()); id
    }
    fn teardown(&self, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) { for r in m { r.view.teardown(&mut r.memo, cx, r.id); } cx.tree.drop(id); }
    fn event(&self, m: &mut Self::Memo, path: &[u32], s: &mut S) -> bool { let [k, rest @ ..] = path else { return false }; at_key(m, *k as usize, u64::from(*k)).is_some_and(|i| { let r = &mut m[i]; r.view.event(&mut r.memo, rest, s) }) }
}
impl<S: 'static, V: View<S>> View<S> for Rows<V> {
    type Memo = Vec<(V::Memo, Id)>;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo) { let m: Vec<_> = self.rows.iter().map(|(k, _, v)| { let (i, m) = cx.at(*k as u32, |cx| v.as_ref().unwrap().build(s, cx)); (m, i) }).collect(); let ids = m.iter().map(|r| r.1).collect(); let p = std::mem::take(&mut cx.path); let i = cx.tree.add("list", "", ids, &p); cx.path = p; (i, m) }
    fn rebuild(&self, prev: &Self, s: &S, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id { assert!(prev.rows.len() == self.rows.len(), "the measurement changes a row and never the list"); for ((new, old), m) in self.rows.iter().zip(&prev.rows).zip(m) { m.1 = cx.at(new.0 as u32, |cx| new.2.as_ref().unwrap().rebuild(old.2.as_ref().unwrap(), s, &mut m.0, cx, m.1)); } id }
    fn teardown(&self, m: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) { for (r, m) in self.rows.iter().zip(m) { r.2.as_ref().unwrap().teardown(&mut m.0, cx, m.1); } cx.tree.drop(id); }
    fn event(&self, m: &mut Self::Memo, path: &[u32], s: &mut S) -> bool { let [k, rest @ ..] = path else { return false }; self.rows.iter().position(|r| r.0 == u64::from(*k)).is_some_and(|i| self.rows[i].2.as_ref().unwrap().event(&mut m[i].0, rest, s)) }
}

/// A list that describes only the rows in view, from the state it is handed when it is built or compared.
pub struct List<S, D> { len: usize, row: D, of: std::marker::PhantomData<fn(S)> }
pub fn list<S: 'static, V: View<S>, D: Fn(&S, usize) -> V + 'static>(len: usize, row: D) -> List<S, D> { List { len, row, of: std::marker::PhantomData } }
/// What scrolling owns: the first row in view, and the rows that exist.
pub struct Window<V, M> { pub first: usize, seen: usize, rows: Vec<(usize, V, M, Id)> }
impl<S: 'static, V: View<S>, D: Fn(&S, usize) -> V + 'static> View<S> for List<S, D> {
    type Memo = Window<V, V::Memo>;
    fn build(&self, s: &S, cx: &mut Cx<'_>) -> (Id, Self::Memo) { let first = self.len / 2; let mut w = Window { first, seen: 30, rows: Vec::new() }; for i in first..(first + w.seen).min(self.len) { let v = (self.row)(s, i); let (id, m) = cx.at(i as u32, |cx| v.build(s, cx)); w.rows.push((i, v, m, id)); } let ids = w.rows.iter().map(|r| r.3).collect(); let p = std::mem::take(&mut cx.path); let i = cx.tree.add("list", "", ids, &p); cx.path = p; (i, w) }
    fn rebuild(&self, _: &Self, s: &S, w: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) -> Id {
        let want = w.first..(w.first + w.seen).min(self.len); let mut moved = false; let mut old = std::mem::take(&mut w.rows).into_iter().peekable();
        for i in want { while old.peek().is_some_and(|r| r.0 < i) { let mut r = old.next().unwrap(); r.1.teardown(&mut r.2, cx, r.3); moved = true; } let v = (self.row)(s, i);
            if old.peek().is_some_and(|r| r.0 == i) { let mut r = old.next().unwrap(); let n = cx.at(i as u32, |cx| v.rebuild(&r.1, s, &mut r.2, cx, r.3)); moved |= n != r.3; w.rows.push((i, v, r.2, n)); } else { let (n, m) = cx.at(i as u32, |cx| v.build(s, cx)); w.rows.push((i, v, m, n)); moved = true; } }
        for mut r in old { r.1.teardown(&mut r.2, cx, r.3); moved = true; } if moved { cx.tree.set_children(id, w.rows.iter().map(|r| r.3).collect()); } id
    }
    fn teardown(&self, w: &mut Self::Memo, cx: &mut Cx<'_>, id: Id) { for r in &mut w.rows { r.1.teardown(&mut r.2, cx, r.3); } cx.tree.drop(id); }
    fn event(&self, w: &mut Self::Memo, path: &[u32], s: &mut S) -> bool { let [k, rest @ ..] = path else { return false }; w.rows.iter_mut().find(|r| r.0 == *k as usize).is_some_and(|r| r.1.event(&mut r.2, rest, s)) }
}

/// A screen that is described again on every change.
pub struct App<S: 'static, V: View<S>, F: Fn(&S) -> V> { pub state: S, pub tree: Tree, describe: F, view: V, memo: V::Memo, pub root: Id }
impl<S: 'static, V: View<S>, F: Fn(&S) -> V> App<S, V, F> {
    pub fn new(state: S, describe: F) -> Self { let mut tree = Tree::default(); let view = describe(&state); let (root, memo) = view.build(&state, &mut Cx { tree: &mut tree, path: Vec::new() }); Self { state, tree, describe, view, memo, root } }
    pub fn refresh(&mut self) { let v = (self.describe)(&self.state); self.root = v.rebuild(&self.view, &self.state, &mut self.memo, &mut Cx { tree: &mut self.tree, path: Vec::new() }, self.root); self.view = v; }
    pub fn press(&mut self, id: Id) -> bool { let p = self.tree.get(id).path.clone(); let hit = self.view.event(&mut self.memo, &p, &mut self.state); if hit { self.refresh(); } hit }
    /// The signal style's press: the handler ran, and nothing is described again.
    pub fn press_only(&mut self, id: Id) -> bool { let p = self.tree.get(id).path.clone(); self.view.event(&mut self.memo, &p, &mut self.state) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_press_reaches_its_closure_and_only_what_changed_is_touched() {
        let mut a = App::new(0u32, |n: &u32| group("column", (text("label", format!("{n}")), text("label", "still"), button("add", |n: &mut u32| *n += 1).any())));
        let b = a.tree.find("action")[0]; a.tree.touched = 0; assert!(a.press(b)); assert_eq!((a.state, a.tree.touched), (1, 1)); assert_eq!(a.tree.get(a.tree.find("label")[0]).text, "1");
    }
    #[test]
    fn an_erased_view_of_another_type_is_replaced() {
        let mut a = App::new(false, |on: &bool| if *on { text("tick", "").any() } else { group("row", (text("label", "a"),)).any() });
        assert_eq!(a.tree.live(), 2); a.state = true; a.refresh(); assert_eq!((a.tree.live(), a.tree.get(a.root).kind), (1, "tick"));
    }
    #[test]
    fn a_list_describes_only_what_is_in_view_and_keeps_rows_as_it_scrolls() {
        let mut a = App::new((0..1000).collect::<Vec<u32>>(), |v: &Vec<u32>| list(v.len(), |v: &Vec<u32>, i| text("row", v[i].to_string())));
        assert_eq!(a.tree.live(), 31); a.memo.first = 502; a.tree.touched = 0; a.refresh();
        let t: Vec<_> = a.tree.get(a.root).children.iter().map(|i| a.tree.get(*i).text.clone()).collect(); assert_eq!((t.len(), &*t[0], &*t[29]), (30, "502", "531")); assert_eq!((a.tree.live(), a.tree.touched), (31, 5));
    }
    #[test]
    fn kept_rows_follow_their_keys() {
        let mut a = App::new(vec![(1u64, 0u64), (2, 0), (3, 0)], |k: &Vec<(u64, u64)>| { let k = Rc::new(k.clone()); let n = k.clone(); kept(k, move |i| text("row", format!("{} v{}", n[i].0, n[i].1))) });
        a.state = vec![(3, 0), (1, 1), (4, 0)]; a.tree.touched = 0; a.refresh();
        let t: Vec<_> = a.tree.get(a.root).children.iter().map(|i| a.tree.get(*i).text.clone()).collect(); assert_eq!(t, ["3 v0", "1 v1", "4 v0"]); assert_eq!((a.tree.live(), a.tree.touched), (4, 4));
    }
}
