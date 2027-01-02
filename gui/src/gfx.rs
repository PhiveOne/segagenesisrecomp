//! PortBox's drawing helpers (its src/gfx.rs), less what only its library needs: text with letter spacing, SVG icons,
//! its controls. Kept the same so the two programs look the same.
use crate::theme::{alpha, Theme};
use eframe::egui::{text::LayoutJob, *};
use std::path::Path;
use std::sync::Arc;

pub const UI: &str = "ui";
pub const SEMI: &str = "semi";
pub const HEAD: &str = "head";
/// Bahnschrift's line gap is all below its letters, so capitals sit above the middle of their line; this much of the
/// size lower they are centered: half the line, (1626 + 422 + 410) / 2, less the capitals' middle, 1626 - 1454 / 2, of 2048.
const HEAD_DROP: f32 = 330.0 / 2048.0;

/// Segoe UI and Bahnschrift from the computer's own fonts, as the stylesheet asks for; egui's font fills any gap.
pub fn fonts(ctx: &Context) {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let mut defs = FontDefinitions::default();
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, file, wght) in [(UI, "segoeui.ttf", 400.0), (SEMI, "seguisb.ttf", 600.0), (HEAD, "bahnschrift.ttf", 600.0)] {
        let mut list = Vec::new();
        let p = Path::new(&win).join("Fonts").join(file);
        if let Ok(b) = std::fs::read(&p) {
            let mut d = FontData::from_owned(b);
            if name == HEAD {
                d.tweak.coords = epaint::text::VariationCoords::new([(b"wght", wght)]);
            }
            if name == HEAD {
                d.tweak.y_offset_factor = HEAD_DROP;
            }
            defs.font_data.insert(name.into(), Arc::new(d));
            list.push(name.to_string());
        }
        list.extend(fallback.iter().cloned());
        list.push("Hack".into()); // arrows, should the fonts above lack them
        defs.families.insert(FontFamily::Name(name.into()), list.clone());
        if name == UI {
            defs.families.insert(FontFamily::Proportional, list);
        }
    }
    ctx.set_fonts(defs);
}
pub fn font(f: &str, size: f32) -> FontId { FontId::new(size, FontFamily::Name(f.into())) }

/// One line of text placed by `align` at `pos`; cut with … past `max`. Returns where it is.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, f: &str, size: f32, spacing: f32, color: Color32, max: f32) -> Rect {
    let mut fmt = TextFormat::simple(font(f, size), color);
    fmt.extra_letter_spacing = spacing;
    let mut job = LayoutJob::single_section(s.to_string(), fmt);
    if max.is_finite() {
        job.wrap = epaint::text::TextWrapping::truncate_at_width(max);
    }
    let galley = p.layout_job(job);
    let r = align.anchor_size(pos, galley.size());
    p.galley(r.min, galley, color);
    r
}
/// Wrapped text; `**bold**` parts are drawn in `strong`. Returns its height.
pub fn para(p: &Painter, pos: Pos2, s: &str, size: f32, color: Color32, strong: Color32, width: f32) -> f32 {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, part) in s.split("**").enumerate() {
        let (f, c) = if i % 2 == 1 { (SEMI, strong) } else { (UI, color) };
        let mut fmt = TextFormat::simple(font(f, size), c);
        fmt.line_height = Some(size * 1.55);
        job.append(part, 0.0, fmt);
    }
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos, g, color);
    h
}
pub fn vgrad(p: &Painter, r: Rect, top: Color32, bottom: Color32) { grad(p, r, [top, top, bottom, bottom]) }
fn grad(p: &Painter, r: Rect, c: [Color32; 4]) {
    let mut m = Mesh::default();
    for (pos, c) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(c) {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}
pub fn shadow(p: &Painter, r: Rect, radius: u8, dy: i8, blur: u8, color: Color32) {
    p.add(Shadow { offset: [0, dy], blur, spread: 0, color }.as_shape(r, CornerRadius::same(radius)));
}

// ------------------------------------------------------------------------------------------------ icons
// Most of these paths are Google's Material Icons (Apache-2.0, licenses/Apache-2.0.txt), some with shorter paths.
pub const PLAY: &str = "M8 5v14l11-7z";

pub const CLOSE: &str = "M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z";
pub const REFRESH: &str = "M17.65 6.35A7.96 7.96 0 0 0 12 4a8 8 0 1 0 7.73 10h-2.08A6 6 0 1 1 12 6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z";
pub const ADD: &str = "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z";
pub const FOLDER: &str = "M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2z";

pub const STOP: &str = "M6 6h12v12H6z";

/// Draws an icon of the web version's SVG paths, rasterised at the screen's own pixel size.
pub fn icon(p: &Painter, path: &'static str, center: Pos2, size: f32, color: Color32) {
    let ctx = p.ctx();
    let px = (size * ctx.pixels_per_point()).round().max(1.0) as u32;
    let id = Id::new(("icon", path.as_ptr() as usize, px));
    let tex: Option<TextureHandle> = ctx.data(|d| d.get_temp(id));
    let tex = tex.unwrap_or_else(|| {
        use resvg::{tiny_skia, usvg};
        let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path fill='white' d='{path}'/></svg>");
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("icon");
        let mut pm = tiny_skia::Pixmap::new(px, px).unwrap();
        let s = px as f32 / 24.0;
        resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
        let img = ColorImage::from_rgba_premultiplied([px as usize; 2], pm.data());
        let t = ctx.load_texture("icon", img, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let r = Rect::from_center_size(center, Vec2::splat(size));
    p.image(tex.id(), r, UV, color);
}
pub const UV: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

// ------------------------------------------------------------------------------------------------ controls
pub struct W<'a> {
    pub ui: &'a mut Ui,
    pub p: Painter,
    pub t: Theme,
}
impl<'a> W<'a> {
    pub fn new(ui: &'a mut Ui, t: Theme) -> W<'a> { let p = ui.painter().clone(); W { ui, p, t } }
    fn hit(&mut self, r: Rect, id: Id) -> Response {
        self.ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
    }

    pub fn icon_btn(&mut self, r: Rect, id: Id, ic: &'static str, size: f32, on: bool, tip: &str) -> bool {
        let q = self.hit(r, id);
        let h = q.hovered();
        if on || h { self.p.rect_filled(r, 6, if on { alpha(self.t.accent, 0.16) } else { self.t.raise2 }); }
        icon(&self.p, ic, r.center(), size, if on { self.t.accent } else if h { Color32::WHITE } else { self.t.text2 });
        let c = q.clicked();
        if !tip.is_empty() { q.on_hover_text(tip); }
        c
    }
    /// `kind`: 0 plain, 1 primary, 2 danger. Returns the button and its width.
    pub fn btn(&mut self, at: Pos2, h: f32, id: Id, ic: Option<&'static str>, label: &str, kind: u8) -> (Response, f32) {
        let t = self.t;
        let (size, pad) = if h < 34.0 { (11.5, 12.0) } else { (13.0, if kind == 1 { 24.0 } else { 18.0 }) };
        let up = label.to_uppercase();
        let mut fmt = TextFormat::simple(font(HEAD, size), Color32::WHITE);
        fmt.extra_letter_spacing = 1.2;
        let tw = self.p.layout_job(LayoutJob::single_section(up.clone(), fmt)).size().x;
        let iw = if ic.is_some() { 24.0 } else { 0.0 };
        let r = Rect::from_min_size(at, vec2(tw + iw + pad * 2.0, h));
        let q = self.hit(r, id);
        let red = Color32::from_rgb(229, 72, 77);
        let (bg, line, fg) = match (kind, q.hovered()) {
            (1, false) => (t.accent, t.accent, t.deep),
            (1, true) => (t.accent2, t.accent2, t.deep),
            (2, false) => (alpha(red, 0.1), alpha(red, 0.55), Color32::from_rgb(255, 123, 127)),
            (2, true) => (red, red, Color32::WHITE),
            (_, false) => (t.raise2, t.raise3b, Color32::from_gray(238)),
            (_, true) => (t.raise3, Color32::from_gray(85), Color32::from_gray(238)),
        };
        self.p.rect(r, 6, bg, Stroke::new(1.0, line), StrokeKind::Inside);
        if let Some(i) = ic { icon(&self.p, i, pos2(r.left() + pad + 8.0, r.center().y), 16.0, fg); }
        text(&self.p, pos2(r.left() + pad + iw, r.center().y), Align2::LEFT_CENTER, &up, HEAD, size, 1.2, fg, f32::INFINITY);
        (q, r.width())
    }
    pub fn switch(&mut self, r: Rect, id: Id, on: bool) -> bool {
        let q = self.hit(r, id);
        let a = self.ui.ctx().animate_bool_with_time(id.with("a"), on, 0.15);
        self.p.rect_filled(r, 12, self.t.raise3b.lerp_to_gamma(self.t.accent, a));
        self.p.circle_filled(pos2(r.left() + 12.0 + 20.0 * a, r.center().y), 9.0, Color32::from_gray(221 + (34.0 * a) as u8));
        q.clicked()
    }
    /// A slider over 0..=1; gives the new place while it is dragged, and whether it was let go there.
    pub fn slider(&mut self, r: Rect, id: Id, v: f32) -> Option<(f32, bool)> {
        let q = self.ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let (x0, x1) = (r.left() + 8.0, r.right() - 8.0);
        let done = q.clicked() || q.drag_stopped();
        let at = q.interact_pointer_pos().or_else(|| done.then(|| self.ui.ctx().pointer_latest_pos()).flatten());
        let new = at.map(|m| ((m.x - x0) / (x1 - x0)).clamp(0.0, 1.0));
        let x = x0 + (x1 - x0) * new.unwrap_or(v).clamp(0.0, 1.0);
        let y = r.center().y;
        let track = Rect::from_min_max(pos2(r.left(), y - 3.0), pos2(r.right(), y + 3.0));
        self.p.rect(track, 3, self.t.raise3, Stroke::new(1.0, self.t.raise4), StrokeKind::Inside);
        self.p.rect_filled(track.with_max_x(x), 3, self.t.accent);
        self.p.circle_filled(pos2(x, y), if q.hovered() || q.dragged() { 8.5 } else { 7.5 }, self.t.accent);
        new.map(|v| (v, done))
    }
}
pub fn pop_frame(t: Theme) -> Frame {
    Frame::new().fill(t.raise1).stroke(Stroke::new(1.0, t.raise3b)).corner_radius(6).inner_margin(5)
        .shadow(Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) })
}
pub fn pop_item(ui: &mut Ui, t: Theme, w: f32, label: &str, sub: &str, on: bool) -> bool {
    let (r, q) = ui.allocate_exact_size(vec2(w, if sub.is_empty() { 30.0 } else { 52.0 }), Sense::click());
    let p = ui.painter();
    if q.hovered() { p.rect_filled(r, 4, t.raise3); }
    let col = if on { t.accent } else if q.hovered() { Color32::WHITE } else { t.text };
    if sub.is_empty() {
        text(p, r.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, label, UI, 13.0, 0.0, col, w - 16.0);
    } else {
        text(p, r.left_top() + vec2(9.0, 7.0), Align2::LEFT_TOP, label, UI, 14.0, 0.0, col, w - 16.0);
        text(p, r.left_top() + vec2(9.0, 28.0), Align2::LEFT_TOP, sub, UI, 12.0, 0.0, t.text3, w - 16.0);
    }
    q.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
