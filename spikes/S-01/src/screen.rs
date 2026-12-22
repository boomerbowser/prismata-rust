//! The test screen: a heading, a text field, a list, a button, a status line and a dialog. Its state, its
//! accessibility tree and its pixels come from one place, so what a screen reader is told is what is drawn.
use accesskit::{Action, ActionData, ActionRequest, Live, Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection, Tree, TreeId, TreeUpdate};
use parley::{FontContext, Layout, LayoutContext, PlainEditor, PositionedLayoutItem, StyleProperty};
use vello_cpu::kurbo::{Affine, Rect as KRect, RoundedRect, Shape};
use vello_cpu::peniko::Color;
use vello_cpu::{Glyph, Pixmap, RenderContext, Resources};

pub const ROOT: NodeId = NodeId(0);
pub const HEADING: NodeId = NodeId(1);
pub const FIELD: NodeId = NodeId(2);
pub const LIST: NodeId = NodeId(3);
pub const ADD: NodeId = NodeId(4);
pub const STATUS: NodeId = NodeId(5);
pub const DIALOG: NodeId = NodeId(6);
pub const QUESTION: NodeId = NodeId(7);
pub const KEEP: NodeId = NodeId(8);
pub const REMOVE: NodeId = NodeId(9);
const ITEM: u64 = 20;
const RUN: u64 = 1000;
const ITEMS: [&str; 3] = ["Bread", "نعناع", "お茶"];
pub const WIDTH: f64 = 480.0;
pub const HEIGHT: f64 = 440.0;

type Ink = [u8; 4];

pub struct Screen {
    pub editor: PlainEditor<Ink>,
    fonts: FontContext,
    layouts: LayoutContext<Ink>,
    pub items: Vec<String>,
    pub chosen: usize,
    pub dialog: bool,
    pub focus: NodeId,
    pub status: String,
    pub scale: f64,
    pub readable: Option<bool>,
}

fn field() -> KRect { KRect::new(24.0, 96.0, 344.0, 144.0) }
fn add() -> KRect { KRect::new(360.0, 96.0, 456.0, 144.0) }
fn item(i: usize) -> KRect { let y = 168.0 + 44.0 * i as f64; KRect::new(24.0, y, 456.0, y + 44.0) }
fn sheet() -> KRect { KRect::new(72.0, 120.0, 408.0, 304.0) }
fn keep() -> KRect { KRect::new(96.0, 232.0, 232.0, 280.0) }
fn remove() -> KRect { KRect::new(248.0, 232.0, 384.0, 280.0) }

impl Screen {
    pub fn new(scale: f64) -> Self {
        let mut editor = PlainEditor::new(18.0);
        editor.edit_styles().insert(StyleProperty::Brush([28, 21, 47, 255]));
        editor.set_width(None);
        editor.set_text("Tea ");
        let mut s = Self { editor, fonts: FontContext::new(), layouts: LayoutContext::new(), items: ITEMS.iter().map(ToString::to_string).collect(), chosen: 0, dialog: false, focus: FIELD, status: "3 items".into(), scale, readable: None };
        s.edit(|d| d.move_to_text_end());
        s
    }

    pub fn edit<R>(&mut self, f: impl FnOnce(&mut parley::PlainEditorDriver<'_, Ink>) -> R) -> R {
        let mut driver = self.editor.driver(&mut self.fonts, &mut self.layouts);
        let r = f(&mut driver);
        driver.refresh_layout();
        r
    }

    pub fn order(&self) -> Vec<NodeId> { if self.dialog { vec![KEEP, REMOVE] } else { let mut v = vec![FIELD, ADD]; v.push(NodeId(ITEM + self.chosen as u64)); v } }
    pub fn advance_focus(&mut self, back: bool) { let o = self.order(); let i = o.iter().position(|n| *n == self.focus).unwrap_or(0); self.focus = o[if back { (i + o.len() - 1) % o.len() } else { (i + 1) % o.len() }]; }

    pub fn press(&mut self, node: NodeId) {
        match node {
            ADD if !self.dialog => { let t = self.editor.text().to_string(); let t = t.trim(); if t.is_empty() { self.status = "Type a name first".into(); } else { self.items.push(t.to_owned()); self.status = format!("Added {t}, {} items", self.items.len()); self.editor.set_text(""); self.edit(|_| ()); } }
            KEEP => { self.dialog = false; self.focus = NodeId(ITEM + self.chosen as u64); self.status = "Kept".into(); }
            REMOVE => { let gone = self.items.remove(self.chosen); self.chosen = self.chosen.min(self.items.len().saturating_sub(1)); self.dialog = false; self.focus = FIELD; self.status = format!("Removed {gone}"); }
            NodeId(n) if n >= ITEM && n < RUN && !self.dialog => { let i = (n - ITEM) as usize; if i < self.items.len() { if self.chosen == i && self.focus == node && self.items.len() > 1 { self.dialog = true; self.focus = KEEP; } else { self.chosen = i; self.focus = node; } } }
            _ => {}
        }
    }

    /// What an assistive technology asks for. Returns whether it was understood.
    pub fn act(&mut self, r: &ActionRequest) -> bool {
        match (r.action, &r.data) {
            (Action::Click, _) => { self.press(r.target_node); true }
            (Action::Focus, _) => { self.focus = r.target_node; true }
            (Action::SetValue, Some(ActionData::Value(v))) if r.target_node == FIELD => { let v = v.to_string(); self.editor.set_text(&v); self.edit(|d| d.move_to_text_end()); true }
            (Action::ReplaceSelectedText, Some(ActionData::Value(v))) if r.target_node == FIELD => { let v = v.to_string(); self.edit(|d| d.insert_or_replace_selection(&v)); true }
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(sel))) => { let (a, f) = (self.byte_of(sel.anchor), self.byte_of(sel.focus)); self.edit(|d| { d.move_to_byte(a); d.extend_selection_to_byte(f); }); true }
            _ => false,
        }
    }

    /// The runs of the field: node, text range, and each character's byte length, in logical order.
    fn runs(&self) -> Vec<(NodeId, std::ops::Range<usize>, Vec<u8>, Vec<f32>, Vec<f32>, bool, KRect, Vec<u8>)> {
        let Some(layout) = self.editor.try_layout() else { return Vec::new() };
        let mut out = Vec::new();
        let text = self.editor.raw_text();
        for line in layout.lines() {
            let m = line.metrics();
            let mut x = m.offset;
            for run in line.runs() {
                let left = x;
                let mut widths: Vec<(std::ops::Range<usize>, f32, f32, bool)> = Vec::new();
                for c in run.visual_clusters() { widths.push((c.text_range(), x - left, c.advance(), c.is_word_boundary())); x += c.advance(); }
                widths.sort_by_key(|w| w.0.start);
                let range = run.text_range();
                let words = { let mut w = Vec::new(); let mut inside = false; for (i, c) in widths.iter().enumerate() { let space = text[c.0.clone()].chars().all(char::is_whitespace); if !space && !inside { w.push(i as u8); } inside = !space; } w };
                out.push((NodeId(RUN + out.len() as u64), range, widths.iter().map(|w| w.0.len() as u8).collect(), widths.iter().map(|w| w.1).collect(), widths.iter().map(|w| w.2).collect(), run.is_rtl(), KRect::new(f64::from(left), f64::from(m.block_min_coord), f64::from(x), f64::from(m.block_max_coord)), words));
            }
        }
        out
    }
    fn position_of(&self, byte: usize) -> TextPosition {
        let runs = self.runs();
        for (i, (id, range, lens, ..)) in runs.iter().enumerate() {
            if byte < range.end || i + 1 == runs.len() { let mut at = range.start; for (k, l) in lens.iter().enumerate() { if byte <= at { return TextPosition { node: *id, character_index: k }; } at += *l as usize; } return TextPosition { node: *id, character_index: lens.len() }; }
        }
        TextPosition { node: NodeId(RUN), character_index: 0 }
    }
    fn byte_of(&self, p: TextPosition) -> usize { self.runs().iter().find(|r| r.0 == p.node).map_or(0, |(_, range, lens, ..)| range.start + lens.iter().take(p.character_index).map(|l| *l as usize).sum::<usize>()) }

    pub fn tree(&self) -> TreeUpdate {
        let px = |r: KRect| Rect { x0: r.x0 * self.scale, y0: r.y0 * self.scale, x1: r.x1 * self.scale, y1: r.y1 * self.scale };
        let mut nodes = Vec::new();
        let mut push = |id: NodeId, role: Role, r: KRect, f: &mut dyn FnMut(&mut Node)| { let mut n = Node::new(role); n.set_bounds(px(r)); f(&mut n); nodes.push((id, n)); };
        push(HEADING, Role::Heading, KRect::new(24.0, 24.0, 456.0, 64.0), &mut |n| { n.set_label("Shopping list"); n.set_level(1); });
        let runs = self.runs();
        let ids: Vec<NodeId> = runs.iter().map(|r| r.0).collect();
        let sel = self.editor.raw_selection();
        let selection = TextSelection { anchor: self.position_of(sel.anchor().index()), focus: self.position_of(sel.focus().index()) };
        push(FIELD, Role::TextInput, field(), &mut |n| {
            n.set_label("Item name"); n.set_children(if ids.is_empty() { vec![NodeId(RUN)] } else { ids.clone() });
            for a in [Action::Focus, Action::SetValue, Action::SetTextSelection, Action::ReplaceSelectedText] { n.add_action(a); }
            n.set_text_selection(selection.clone());
        });
        let origin = (field().x0 + 16.0, field().y0 + 12.0);
        if runs.is_empty() { push(NodeId(RUN), Role::TextRun, field(), &mut |n| { n.set_value(""); n.set_character_lengths(Vec::<u8>::new()); n.set_text_direction(TextDirection::LeftToRight); }); }
        for (id, range, lens, pos, wid, rtl, b, words) in &runs {
            let r = KRect::new(origin.0 + b.x0, origin.1 + b.y0, origin.0 + b.x1, origin.1 + b.y1);
            let s = self.scale as f32;
            push(*id, Role::TextRun, r, &mut |n| {
                n.set_value(&self.editor.raw_text()[range.clone()]); n.set_character_lengths(lens.clone());
                let p: Vec<f32> = if *rtl { pos.iter().zip(wid).map(|(p, w)| (b.width() as f32 - p - w) * s).collect() } else { pos.iter().map(|p| p * s).collect() };
                n.set_character_positions(p); n.set_character_widths(wid.iter().map(|w| w * s).collect::<Vec<_>>()); n.set_word_starts(words.clone());
                n.set_text_direction(if *rtl { TextDirection::RightToLeft } else { TextDirection::LeftToRight });
            });
        }
        push(ADD, Role::Button, add(), &mut |n| { n.set_label("Add"); n.add_action(Action::Click); n.add_action(Action::Focus); });
        let kids: Vec<NodeId> = (0..self.items.len()).map(|i| NodeId(ITEM + i as u64)).collect();
        push(LIST, Role::ListBox, KRect::new(24.0, 168.0, 456.0, 168.0 + 44.0 * self.items.len() as f64), &mut |n| { n.set_label("Items"); n.set_children(kids.clone()); });
        for (i, t) in self.items.iter().enumerate() { push(NodeId(ITEM + i as u64), Role::ListBoxOption, item(i), &mut |n| { n.set_label(t.as_str()); n.set_selected(i == self.chosen); n.set_position_in_set(i); n.set_size_of_set(self.items.len()); n.add_action(Action::Click); n.add_action(Action::Focus); }); }
        push(STATUS, Role::Status, KRect::new(24.0, 396.0, 456.0, 424.0), &mut |n| { n.set_label(self.status.as_str()); n.set_live(Live::Polite); });
        let mut top = vec![HEADING, FIELD, ADD, LIST, STATUS];
        if self.dialog {
            top.push(DIALOG);
            push(DIALOG, Role::Dialog, sheet(), &mut |n| { n.set_label("Remove this item?"); n.set_modal(); n.set_children(vec![QUESTION, KEEP, REMOVE]); n.set_described_by(vec![QUESTION]); });
            let q = format!("{} will be taken off the list.", self.items[self.chosen]);
            push(QUESTION, Role::Label, KRect::new(96.0, 176.0, 384.0, 208.0), &mut |n| n.set_value(q.as_str()));
            push(KEEP, Role::Button, keep(), &mut |n| { n.set_label("Keep"); n.add_action(Action::Click); n.add_action(Action::Focus); });
            push(REMOVE, Role::Button, remove(), &mut |n| { n.set_label("Remove"); n.add_action(Action::Click); n.add_action(Action::Focus); });
        }
        push(ROOT, Role::Window, KRect::new(0.0, 0.0, WIDTH, HEIGHT), &mut |n| { n.set_label("Prismata S-01"); n.set_children(top.clone()); n.set_language("en"); });
        TreeUpdate { nodes, tree: Some(Tree::new(ROOT)), tree_id: TreeId::ROOT, focus: self.focus }
    }

    /// Where the candidate window belongs, in the window's physical pixels.
    pub fn caret(&self) -> KRect { let b = self.editor.ime_cursor_area(); let (x, y) = (field().x0 + 16.0, field().y0 + 12.0); KRect::new((x + b.x0) * self.scale, (y + b.y0) * self.scale, (x + b.x1) * self.scale, (y + b.y1) * self.scale) }

    fn label(&mut self, ctx: &mut RenderContext, res: &mut Resources, text: &str, size: f32, x: f64, y: f64, ink: Ink) {
        let s = self.scale;
        let mut b = self.layouts.ranged_builder(&mut self.fonts, text, s as f32, true);
        b.push_default(StyleProperty::FontSize(size)); b.push_default(StyleProperty::Brush(ink));
        let mut l: Layout<Ink> = b.build(text); l.break_all_lines(None);
        glyphs(ctx, res, &l, x * s, y * s);
    }

    /// Draws the screen. With the dialog open, the panel shows the screen's own pixels behind it, blurred: the
    /// first of the three questions, answered by reading back what was drawn.
    pub fn draw(&mut self) -> (u16, u16, Vec<u8>) {
        let s = self.scale; let (w, h) = ((WIDTH * s).round() as u16, (HEIGHT * s).round() as u16);
        let (ink, soft, line, tint) = ([28, 21, 47, 255], [75, 61, 113, 255], Color::from_rgba8(124, 79, 216, 255), Color::from_rgba8(214, 206, 248, 255));
        let mut res = Resources::new(); let mut ctx = RenderContext::new(w, h);
        let fill = |ctx: &mut RenderContext, r: KRect, rad: f64, c: Color| { ctx.set_transform(Affine::scale(s)); ctx.set_paint(c); ctx.fill_path(&RoundedRect::from_rect(r, rad).to_path(0.1)); ctx.set_transform(Affine::IDENTITY); };
        fill(&mut ctx, KRect::new(0.0, 0.0, WIDTH, HEIGHT), 0.0, Color::from_rgba8(248, 246, 255, 255));
        self.label(&mut ctx, &mut res, "Shopping list", 26.0, 24.0, 24.0, ink);
        let ring = |ctx: &mut RenderContext, r: KRect, rad: f64| fill(ctx, r.inflate(3.0, 3.0), rad + 3.0, line);
        if self.focus == FIELD { ring(&mut ctx, field(), 12.0); } fill(&mut ctx, field(), 12.0, Color::WHITE);
        for (r, _) in self.editor.selection_geometry() { let o = (field().x0 + 16.0, field().y0 + 12.0); fill(&mut ctx, KRect::new(o.0 + r.x0, o.1 + r.y0, o.0 + r.x1, o.1 + r.y1), 0.0, tint); }
        self.edit(|_| ());
        if let Some(l) = self.editor.try_layout() { ctx.set_transform(Affine::scale(s)); scaled_glyphs(&mut ctx, &mut res, l, field().x0 + 16.0, field().y0 + 12.0, s); ctx.set_transform(Affine::IDENTITY); }
        if let Some(r) = self.editor.raw_compose().clone() { let l = self.editor.try_layout().unwrap(); let (a, b) = (parley::Cursor::from_byte_index(l, r.start, parley::Affinity::Downstream).geometry(l, 1.0), parley::Cursor::from_byte_index(l, r.end, parley::Affinity::Upstream).geometry(l, 1.0)); let (x0, x1) = (a.x0.min(b.x0), a.x0.max(b.x0)); fill(&mut ctx, KRect::new(field().x0 + 16.0 + x0, field().y0 + 12.0 + a.y1, field().x0 + 16.0 + x1, field().y0 + 14.0 + a.y1), 0.0, line); }
        if let Some(c) = self.editor.cursor_geometry(1.5) { if self.focus == FIELD { let o = (field().x0 + 16.0, field().y0 + 12.0); fill(&mut ctx, KRect::new(o.0 + c.x0, o.1 + c.y0, o.0 + c.x1, o.1 + c.y1), 0.0, line); } }
        if self.focus == ADD { ring(&mut ctx, add(), 24.0); } fill(&mut ctx, add(), 24.0, line); self.label(&mut ctx, &mut res, "Add", 17.0, 392.0, 109.0, [255, 255, 255, 255]);
        for i in 0..self.items.len() { if self.focus == NodeId(ITEM + i as u64) { ring(&mut ctx, item(i).inflate(-3.0, -3.0), 12.0); } if i == self.chosen { fill(&mut ctx, item(i).inflate(-3.0, -3.0), 12.0, tint); } let t = self.items[i].clone(); self.label(&mut ctx, &mut res, &t, 17.0, 40.0, item(i).y0 + 11.0, ink); }
        let st = self.status.clone(); self.label(&mut ctx, &mut res, &st, 15.0, 24.0, 398.0, soft);
        ctx.flush(); let mut page = Pixmap::new(w, h); ctx.render(&mut page, &mut res);
        let mut out = page.data_as_u8_slice().to_vec();
        if self.dialog {
            let before = out.clone(); blur(&mut out, w as usize, h as usize, (12.0 * s) as usize);
            let r = sheet(); let inside = |x: usize, y: usize| r.contains((x as f64 / s, y as f64 / s)); let mut differs = false;
            for y in 0..h as usize { for x in 0..w as usize { let i = (y * w as usize + x) * 4; for c in 0..3 { if inside(x, y) { out[i + c] = (u16::from(out[i + c]) * 45 / 100 + 255 * 55 / 100) as u8; if before[i + c] != before[c] { differs = true; } } else { out[i + c] = (u16::from(before[i + c]) * 60 / 100) as u8; } } } }
            self.readable = Some(differs);
            let mut res = Resources::new(); let mut ctx = RenderContext::new(w, h);
            self.label(&mut ctx, &mut res, "Remove this item?", 20.0, 96.0, 140.0, ink); let q = format!("{} will be taken off the list.", self.items[self.chosen]); self.label(&mut ctx, &mut res, &q, 15.0, 96.0, 178.0, soft);
            for (r, t, id) in [(keep(), "Keep", KEEP), (remove(), "Remove", REMOVE)] { if self.focus == id { ring(&mut ctx, r, 24.0); } fill(&mut ctx, r, 24.0, Color::WHITE); self.label(&mut ctx, &mut res, t, 17.0, r.x0 + 40.0, r.y0 + 13.0, ink); }
            ctx.flush(); let mut top = Pixmap::new(w, h); ctx.render(&mut top, &mut res);
            for (o, t) in out.chunks_exact_mut(4).zip(top.data_as_u8_slice().chunks_exact(4)) { let a = 255 - u16::from(t[3]); for c in 0..3 { o[c] = (u16::from(t[c]) + u16::from(o[c]) * a / 255).min(255) as u8; } }
        }
        (w, h, out)
    }
}

fn glyphs(ctx: &mut RenderContext, res: &mut Resources, l: &Layout<Ink>, x: f64, y: f64) { scaled_glyphs(ctx, res, l, x, y, 1.0); }
fn scaled_glyphs(ctx: &mut RenderContext, res: &mut Resources, l: &Layout<Ink>, x: f64, y: f64, _s: f64) {
    for line in l.lines() { for it in line.items() { let PositionedLayoutItem::GlyphRun(g) = it else { continue }; let [r, gr, b, a] = g.style().brush; ctx.set_paint(Color::from_rgba8(r, gr, b, a)); let run = g.run(); let coords: Vec<i16> = run.normalized_coords().iter().map(|c| c.to_bits()).collect();
        let _ = ctx.glyph_run(res, run.font()).font_size(run.font_size()).normalized_coords(&coords).fill_glyphs(g.positioned_glyphs().map(|q| Glyph { id: q.id, x: q.x + x as f32, y: q.y + y as f32 })); } }
}
/// Three box passes each way.
fn blur(p: &mut [u8], w: usize, h: usize, r: usize) {
    let mut line = vec![0u8; w.max(h)];
    for _ in 0..3 { for (n, m, step, next) in [(w, h, 4, w * 4), (h, w, w * 4, 4)] { for k in 0..m { for c in 0..3 { let at = |i: usize| k * next + i * step + c; let mut sum: usize = (0..=r).map(|i| p[at(i.min(n - 1))] as usize).sum::<usize>() + r * p[at(0)] as usize; for (i, slot) in line.iter_mut().enumerate().take(n) { *slot = (sum / (2 * r + 1)) as u8; sum += p[at((i + r + 1).min(n - 1))] as usize; sum -= p[at(i.saturating_sub(r))] as usize; } for i in 0..n { p[at(i)] = line[i]; } } } } }
}
