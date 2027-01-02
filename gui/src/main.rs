//! NativeMD: drop a Mega Drive game on it and get a native Windows port. What segagenesisrecomp does with Python, CMake, Ninja and
//! an installed GCC, in one program.
//!
//! `roms.rs` finds and reads games, `pipeline.rs` makes a port of one, `queue.rs` does so for all that wait. This file is the
//! window; `theme.rs` and `gfx.rs` are PortBox's, so it looks like PortBox.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#![allow(deprecated)] // (Id::new, as PortBox)

mod dialogs;
mod gfx;
mod machine;
mod pipeline;
mod queue;
mod roms;
mod saved;
mod theme;

use dialogs::Ask;
use eframe::egui::*;
use gfx::*;
use machine::Machine;
use pipeline::{Discovery, STEPS};
use queue::{Item, Queue, State};
use saved::{home, Saved};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use theme::{alpha, Theme};

const BAR: f32 = 56.0;
const RED: Color32 = Color32::from_rgb(229, 72, 77);
const AMBER: Color32 = Color32::from_rgb(245, 158, 11);

/// What a click asks for; done at the end of the frame.
enum Act {
    View(bool), AddGames, AddFolder, PickPorts, DefaultPorts, OpenPorts, EditIni, Forget, Open(PathBuf), Play(PathBuf),
    Pause(bool), Again(Option<u64>), Remove(u64), Clear, ClearWaiting, AtOnce(usize), StopOne(u64), Theme(&'static str), GameExe, Subfolders, Find(Discovery),
}
/// What a dialog gave. Ports(None): it was closed.
enum Picked { Games(Vec<PathBuf>), Ports(Option<PathBuf>) }

struct Toast { text: String, err: bool, until: f64 }

struct App {
    t: Theme,
    saved: Saved,
    /// settings.ini as last read or written, to see when it is edited.
    stamp: Option<(std::time::SystemTime, u64)>,
    /// Games that wait for a ports folder to be chosen.
    pending: Vec<PathBuf>,
    queue: Option<Queue>,
    acts: Vec<Act>,
    settings: bool,
    toast: Option<Toast>,
    /// Where the "Games at once" slider is while it is dragged.
    sliding: Option<usize>,
    tx: mpsc::Sender<Picked>,
    rx: mpsc::Receiver<Picked>,
}

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_title("NativeMD").with_inner_size([1120.0, 760.0]).with_min_inner_size([960.0, 600.0])
            .with_decorations(false).with_drag_and_drop(true).with_icon(icon),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("NativeMD", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

fn style(ctx: &Context, t: Theme) {
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.always_scroll_the_only_direction = true;
        s.interaction.tooltip_delay = 0.6;
        s.spacing.item_spacing = Vec2::ZERO;
        s.spacing.scroll = style::ScrollStyle { bar_width: 7.0, ..style::ScrollStyle::solid() };
        s.spacing.scroll.bar_inner_margin = 2.0;
        s.spacing.scroll.bar_outer_margin = 1.0;
        s.visuals = Visuals::dark();
        let v = &mut s.visuals;
        v.panel_fill = t.bg;
        v.window_fill = t.raise1;
        v.window_stroke = Stroke::new(1.0, t.raise3b);
        v.extreme_bg_color = Color32::TRANSPARENT;
        v.override_text_color = Some(t.text);
        for (w, c) in [(&mut v.widgets.inactive, t.raise3), (&mut v.widgets.hovered, t.raise4), (&mut v.widgets.active, t.raise4)] {
            w.bg_fill = c;
            w.fg_stroke.color = c;
        }
    });
}
fn btn_width(ui: &Ui, label: &str, h: f32) -> f32 {
    let (size, pad) = if h < 34.0 { (11.5, 12.0) } else { (13.0, 18.0) };
    let mut f = TextFormat::simple(font(HEAD, size), Color32::WHITE);
    f.extra_letter_spacing = 1.2;
    ui.painter().layout_job(text::LayoutJob::single_section(label.to_uppercase(), f)).size().x + pad * 2.0
}
fn card<R>(ui: &mut Ui, t: Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::new().fill(t.panel).stroke(Stroke::new(1.0, Color32::BLACK)).corner_radius(6)
        .shadow(Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) });
    ui.add_space(22.0);
    r.inner
}
/// A card with a title in PortBox's Settings.
fn titled(ui: &mut Ui, t: Theme, title: &str, body: impl FnOnce(&mut Ui)) {
    card(ui, t, |ui| {
        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        text(ui.painter(), b.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, &title.to_uppercase(), HEAD, 14.0, 1.8, t.text, b.width() - 44.0);
        ui.painter().hline(b.x_range().shrink(1.0), b.bottom(), Stroke::new(1.0, t.line));
        ui.add_space(4.0);
        body(ui);
        ui.add_space(4.0);
    })
}
fn note(ui: &mut Ui, s: &str, t: Theme) {
    let at = ui.cursor().min + vec2(22.0, 12.0);
    let h = para(ui.painter(), at, s, 14.0, t.text2, Color32::WHITE, ui.available_width() - 44.0);
    ui.add_space(h + 24.0);
}
fn section_title(p: &Painter, at: Pos2, name: &str, n: usize, t: Theme) {
    let r = text(p, at, Align2::LEFT_CENTER, &name.to_uppercase(), HEAD, 15.0, 2.0, Color32::from_gray(214), 420.0);
    text(p, pos2(r.right() + 9.0, at.y + 0.5), Align2::LEFT_CENTER, &n.to_string(), HEAD, 13.0, 1.0, t.text3, 99.0);
}
fn clock(s: u64) -> String { if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
/// A progress bar, drawn as the track of PortBox's sliders.
fn bar(p: &Painter, r: Rect, done: f32, t: Theme) {
    p.rect(r, 3, t.raise3, Stroke::new(1.0, t.raise4), StrokeKind::Inside);
    if done > 0.0 { p.rect_filled(r.with_max_x(r.left() + (r.width() * done.min(1.0)).max(6.0)), 3, t.accent); }
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        let ctx = &cc.egui_ctx;
        fonts(ctx);
        ctx.options_mut(|o| { o.theme_preference = ThemePreference::Dark; o.zoom_with_keyboard = false; });
        let (saved, problem) = match Saved::read(&saved::file()) { Ok(s) => (s, None), Err(e) => (Saved::default(), Some(e)) };
        let t = theme::by_name(&saved.theme);
        style(ctx, t);
        let wake = ctx.clone();
        let queue = Queue::new(saved.options(), move || wake.request_repaint());
        // Games dropped on the program's icon.
        let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        let (tx, rx) = mpsc::channel();
        let mut a = App { t, saved, stamp: saved::stamp(&saved::file()), pending: vec![], queue: Some(queue), acts: vec![], settings: false, toast: None, sliding: None, tx, rx };
        if let Some(e) = problem { a.say(ctx, e, true); }
        a.add(args);
        a
    }
    fn q(&self) -> &Queue { self.queue.as_ref().unwrap() }
    fn say(&mut self, ctx: &Context, text: impl Into<String>, err: bool) {
        self.toast = Some(Toast { text: text.into(), err, until: ctx.input(|i| i.time) + if err { 7.0 } else { 3.5 } });
    }
    fn save(&mut self, ctx: &Context) {
        self.q().set(self.saved.options());
        if let Err(e) = self.saved.write(&saved::file()) { self.say(ctx, e, true); }
        self.stamp = saved::stamp(&saved::file());
    }
    /// Queues games; the first ones wait until it is known where ports go.
    fn add(&mut self, l: Vec<PathBuf>) {
        if l.is_empty() { return }
        self.settings = false;
        if self.saved.ports.is_empty() { self.pending.extend(l) } else { self.q().add(l) }
    }
    /// Ports go to `folder` from now on, and what waited for that is queued.
    fn set_ports(&mut self, ctx: &Context, folder: String) {
        self.saved.ports = folder;
        self.save(ctx);
        let l = std::mem::take(&mut self.pending);
        if !l.is_empty() { self.add(l); }
    }
    /// settings.ini was edited: what it says now counts.
    fn reread(&mut self, ctx: &Context) {
        // (an idle window is not drawn, so it would not notice)
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let now = saved::stamp(&saved::file());
        if now == self.stamp { return }
        self.stamp = now;
        match Saved::read(&saved::file()) {
            Ok(s) if s != self.saved => {
                self.saved = s;
                self.t = theme::by_name(&self.saved.theme);
                style(ctx, self.t);
                self.q().set(self.saved.options());
                self.say(ctx, "settings.ini was changed: its settings are used now.", false);
                if !self.saved.ports.is_empty() { let l = std::mem::take(&mut self.pending); self.add(l); }
            }
            Ok(_) => {}
            Err(e) => self.say(ctx, e, true),
        }
    }
    fn act(&mut self, ctx: &Context, frame: &eframe::Frame, a: Act) {
        let (tx, wake) = (self.tx.clone(), ctx.clone());
        match a {
            Act::View(s) => self.settings = s,
            Act::AddGames => dialogs::ask(frame, Ask::Games("Games to recompile"), move |l| { let _ = tx.send(Picked::Games(l)); wake.request_repaint(); }),
            Act::AddFolder => dialogs::ask(frame, Ask::Folder("A folder of games to recompile"), move |l| { let _ = tx.send(Picked::Games(l)); wake.request_repaint(); }),
            Act::PickPorts => dialogs::ask(frame, Ask::Folder("Where finished ports go"), move |l| { let _ = tx.send(Picked::Ports(l.into_iter().next())); wake.request_repaint(); }),
            Act::DefaultPorts => self.set_ports(ctx, saved::PORTS.into()),
            Act::Forget => self.pending.clear(),
            Act::EditIni => {
                if !saved::file().exists() { self.save(ctx); }
                // (whatever this PC opens .ini files with)
                let _ = std::process::Command::new("explorer").arg(saved::file()).spawn();
            }
            Act::OpenPorts if self.saved.ports.is_empty() => self.acts.push(Act::PickPorts),
            Act::OpenPorts => {
                let p = self.saved.options().ports;
                if let Err(e) = std::fs::create_dir_all(&p) { self.say(ctx, format!("Cannot make {}: {e}", p.display()), true) } else { self.acts.push(Act::Open(p)); }
            }
            Act::Open(p) => if !p.exists() { self.say(ctx, format!("{} is no longer there.", p.display()), true) } else { let _ = std::process::Command::new("explorer").arg(p).spawn(); },
            Act::Play(exe) => if let Err(e) = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn() {
                self.say(ctx, format!("Cannot start {}: {e}", exe.display()), true);
            },
            Act::Pause(on) => self.q().pause(on),
            Act::Again(id) => self.q().again(id),
            Act::Remove(id) => self.q().list().items.retain(|i| i.id != id || matches!(i.state, State::Working { .. })),
            Act::Clear => self.q().list().items.retain(|i| !i.state.over()),
            Act::ClearWaiting => { crate::queue::log("the waiting games were taken out by the user"); self.q().list().items.retain(|i| !matches!(i.state, State::Waiting)) }
            Act::Theme(n) => { self.t = theme::by_name(n); self.saved.theme = n.into(); style(ctx, self.t); self.save(ctx); }
            // (at its end the slider means "as many as this PC can take", also on another PC)
            Act::AtOnce(n) => { self.saved.games_at_once = if n >= Machine::get().games() { 0 } else { n }; self.save(ctx); }
            Act::StopOne(id) => self.q().stop(id),
            Act::Find(d) => if d != self.saved.discovery { self.saved.discovery = d; self.save(ctx); }
            Act::GameExe => { self.saved.game_exe = !self.saved.game_exe; self.save(ctx); }
            Act::Subfolders => { self.saved.subfolders = !self.saved.subfolders; self.save(ctx); }
        }
    }

    fn welcome(&mut self, ui: &mut Ui, r: Rect, looking: bool) {
        let t = self.t;
        let p = ui.painter().clone();
        let zone = Rect::from_center_size(r.center(), vec2((r.width() - 80.0).min(760.0), 330.0));
        p.rect(zone, 12, t.bg2, Stroke::new(2.0, t.raise3), StrokeKind::Inside);
        icon(&p, ADD, pos2(zone.center().x, zone.top() + 62.0), 44.0, t.accent);
        let at = pos2(zone.center().x, zone.top() + 116.0);
        text(&p, at, Align2::CENTER_CENTER, if looking { "Looking for games…" } else { "Drop a Mega Drive game here" }, HEAD, 22.0, 0.5, Color32::WHITE, 640.0);
        let w = zone.width() - 120.0;
        let h = para(&p, pos2(zone.left() + 60.0, at.y + 26.0), &format!("A cartridge's image (**.bin**, **.md**, **.gen** or **.smd**) or a **.zip** with one in it, several at once, or a whole folder. Each game becomes a native Windows program in a folder of its own{}. Games that have a folder there already are left as they are.", if self.saved.ports.is_empty() { ", where you choose".to_string() } else { format!(" in **{}**", self.saved.options().ports.display()) }), 14.0, t.text2, t.text, w);
        let y = at.y + 26.0 + h + 22.0;
        let total = btn_width(ui, "Choose games…", 36.0) + 12.0 + btn_width(ui, "Choose a folder…", 36.0) + 12.0;
        let x = zone.center().x - total / 2.0;
        let (a, w) = W::new(ui, t).btn(pos2(x, y), 36.0, Id::new("w-games"), None, "Choose games…", 1);
        let (b, _) = W::new(ui, t).btn(pos2(x + 12.0 + w, y), 36.0, Id::new("w-folder"), None, "Choose a folder…", 0);
        if a.clicked() { self.acts.push(Act::AddGames); }
        if b.clicked() { self.acts.push(Act::AddFolder); }
    }

    /// The game being made: its name, how far it is, and the step it is at.
    fn current(&mut self, ui: &mut Ui, i: &Item, at: usize, of: usize) {
        let t = self.t;
        let State::Working { step, line, done, since } = &i.state else { return };
        card(ui, t, |ui| {
            let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 194.0), Sense::hover());
            let p = ui.painter().clone();
            let (l, r) = (b.left() + 22.0, b.right() - 22.0);
            text(&p, pos2(l, b.top() + 24.0), Align2::LEFT_CENTER, "RECOMPILING", HEAD, 12.0, 1.8, t.accent, 200.0);
            text(&p, pos2(r, b.top() + 24.0), Align2::RIGHT_CENTER, &format!("GAME {at} OF {of}"), HEAD, 12.0, 1.8, t.text3, 300.0);
            let pct = text(&p, pos2(r, b.top() + 55.0), Align2::RIGHT_CENTER, &format!("{:.0} %", done * 100.0), HEAD, 22.0, 0.5, Color32::WHITE, 120.0);
            text(&p, pos2(l, b.top() + 55.0), Align2::LEFT_CENTER, &i.name, HEAD, 22.0, 0.5, Color32::WHITE, pct.left() - l - 24.0);
            text(&p, pos2(l, b.top() + 80.0), Align2::LEFT_CENTER, &i.about, UI, 12.0, 0.0, t.text3, r - l);
            bar(&p, Rect::from_min_max(pos2(l, b.top() + 98.0), pos2(r, b.top() + 104.0)), *done, t);
            let e = text(&p, pos2(r, b.top() + 124.0), Align2::RIGHT_CENTER, &clock(since.elapsed().as_secs()), UI, 14.0, 0.0, t.text2, 100.0);
            text(&p, pos2(l, b.top() + 124.0), Align2::LEFT_CENTER, line, UI, 14.0, 0.0, t.text2, e.left() - l - 20.0);
            // The steps, the one it is at marked.
            let mut x = l;
            let now = STEPS.iter().position(|s| s.0 == *step).unwrap_or(0);
            for (k, (_, name)) in STEPS.iter().enumerate() {
                let up = name.to_uppercase();
                let w = btn_width(ui, &up, 24.0);
                let c = Rect::from_min_size(pos2(x, b.bottom() - 42.0), vec2(w, 24.0));
                p.rect_filled(c, 4, if k == now { alpha(t.accent, 0.16) } else { t.raise2 });
                text(&p, c.center(), Align2::CENTER_CENTER, &up, HEAD, 10.5, 1.1, if k == now { t.accent } else if k < now { t.text2 } else { t.text3 }, w);
                x += w + 8.0;
            }
            let w = btn_width(ui, "Stop", 30.0) + 24.0;
            if W::new(ui, t).btn(pos2(r - w, b.bottom() - 45.0), 30.0, Id::new("stop"), Some(STOP), "Stop", 0).0.on_hover_text("Stops this game and holds the queue. Nothing of it is kept.").clicked() { self.acts.push(Act::Pause(true)); }
        });
    }

    /// Several games being made: a line for each.
    fn running(&mut self, ui: &mut Ui, l: &[Item]) {
        let t = self.t;
        self.section(ui, "Recompiling", l.len(), vec![("Stop all", 0, Act::Pause(true))]);
        card(ui, t, |ui| for (k, i) in l.iter().enumerate() {
            let State::Working { step, line, done, since } = &i.state else { continue };
            let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
            if !ui.is_rect_visible(b) { continue }
            let p = ui.painter().clone();
            if q.contains_pointer() { p.rect_filled(b.shrink2(vec2(1.0, 0.0)), 0, t.raise1); }
            if k > 0 { p.hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1)); }
            let cy = b.center().y;
            if W::new(ui, t).icon_btn(Rect::from_min_size(pos2(b.right() - 48.0, cy - 15.0), Vec2::splat(30.0)), Id::new(("stop", i.id)), STOP, 16.0, false, "Stop this game; the others go on") { self.acts.push(Act::StopOne(i.id)); }
            let r = b.right() - 64.0;
            let w = 260.0;
            let name = STEPS.iter().find(|s| s.0 == *step).map_or("", |s| s.1);
            text(&p, pos2(r, cy - 9.0), Align2::RIGHT_CENTER, &format!("{:.0} %", done * 100.0), HEAD, 14.0, 0.3, Color32::WHITE, 60.0);
            text(&p, pos2(r - w, cy - 9.0), Align2::LEFT_CENTER, &format!("{} · {}", name.to_uppercase(), clock(since.elapsed().as_secs())), HEAD, 11.0, 1.1, t.accent, w - 70.0);
            bar(&p, Rect::from_min_max(pos2(r - w, cy + 7.0), pos2(r, cy + 13.0)), *done, t);
            let lw = r - w - b.left() - 44.0;
            text(&p, pos2(b.left() + 22.0, cy - 9.0), Align2::LEFT_CENTER, &i.name, UI, 14.0, 0.0, t.text, lw);
            text(&p, pos2(b.left() + 22.0, cy + 10.0), Align2::LEFT_CENTER, line, UI, 12.0, 0.0, t.text3, lw);
        });
        ui.add_space(18.0);
    }

    /// A line of the queue: the game over what became of it, then a badge and its buttons.
    fn row(&mut self, ui: &mut Ui, i: &Item, first: bool) {
        let t = self.t;
        let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
        if !ui.is_rect_visible(b) { return }
        if q.contains_pointer() { ui.painter().rect_filled(b.shrink2(vec2(1.0, 0.0)), 0, t.raise1); }
        if !first { ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1)); }
        let id = Id::new(("item", i.id));
        let mut icons: Vec<(&'static str, &str, Act)> = Vec::new();
        let (badge, col, sub) = match &i.state {
            State::Waiting | State::Working { .. } => { icons.push((CLOSE, "Take out of the queue", Act::Remove(i.id))); ("Waiting", t.text3, i.source.path.display().to_string()) }
            State::Made { made, secs } => {
                icons.push((PLAY, "Play", Act::Play(made.exe.clone())));
                icons.push((FOLDER, "Open its folder", Act::Open(made.dir.clone())));
                match &made.warning {
                    Some(w) => ("Check", AMBER, w.clone()),
                    None => ("Done", t.accent, format!("Made in {} · {} instructions recompiled · {:.1} % native in the test play, {:.1} % in code made for its place · {} discovery · {}", clock(*secs), made.instructions, (made.native * 10.0).floor() / 10.0, (made.own * 10.0).floor() / 10.0, made.discovery.name(), made.dir.display())),
                }
            }
            State::Exists(d) => { icons.push((FOLDER, "Open its folder", Act::Open(d.clone()))); ("Exists", t.text2, format!("Recompiled already, left as it is · {}", d.display())) }
            State::Failed(e) => { icons.push((REFRESH, "Try again", Act::Again(Some(i.id)))); ("Failed", RED, e.lines().next().unwrap_or("").to_string()) }
            State::Stopped => { icons.push((REFRESH, "Put back in the queue", Act::Again(Some(i.id)))); ("Stopped", t.text2, "Stopped before it was finished; nothing was kept".into()) }
        };
        if i.state.over() { icons.push((CLOSE, "Take off the list (the port stays)", Act::Remove(i.id))); }
        let mut x = b.right() - 18.0;
        let cy = b.center().y;
        for (k, (ic, tip, act)) in icons.into_iter().enumerate().rev() {
            x -= 30.0;
            if W::new(ui, t).icon_btn(Rect::from_min_size(pos2(x, cy - 15.0), Vec2::splat(30.0)), id.with(k), ic, 16.0, false, tip) { self.acts.push(act); }
            x -= 4.0;
        }
        // Badges in one column, whatever buttons a row has.
        let s = badge.to_uppercase();
        let w = 78.0;
        let bb = Rect::from_min_size(pos2(b.right() - 18.0 - 3.0 * 34.0 - 6.0 - w, cy - 10.5), vec2(w, 21.0));
        ui.painter().rect_filled(bb, 4, if col == t.text3 || col == t.text2 { t.raise2 } else { alpha(col, 0.16) });
        text(ui.painter(), bb.center(), Align2::CENTER_CENTER, &s, HEAD, 10.5, 1.1, col, w);
        let lw = bb.left() - b.left() - 44.0;
        text(ui.painter(), pos2(b.left() + 22.0, cy - 9.0), Align2::LEFT_CENTER, &i.name, UI, 14.0, 0.0, t.text, lw);
        text(ui.painter(), pos2(b.left() + 22.0, cy + 10.0), Align2::LEFT_CENTER, &sub, UI, 12.0, 0.0, if matches!(i.state, State::Failed(_)) { Color32::from_rgb(255, 123, 127) } else { t.text3 }, lw);
        q.on_hover_text(if let State::Failed(e) = &i.state { e.as_str() } else { &sub });
    }
    /// Rows in a card; only those in view are laid out, so a queue of thousands costs nothing.
    fn rows(&mut self, ui: &mut Ui, l: &[Item]) {
        let t = self.t;
        card(ui, t, |ui| {
            let h = 58.0;
            let top = ui.cursor().top();
            let clip = ui.clip_rect();
            let a = (((clip.top() - top) / h).floor().max(0.0) as usize).min(l.len());
            let z = (((clip.bottom() - top) / h).ceil().max(0.0) as usize).clamp(a, l.len());
            ui.add_space(a as f32 * h);
            for (k, i) in l[a..z].iter().enumerate() { self.row(ui, i, a + k == 0); }
            ui.add_space((l.len() - z) as f32 * h);
        });
    }
    /// A section's title with buttons at its right end.
    fn section(&mut self, ui: &mut Ui, name: &str, n: usize, buttons: Vec<(&str, u8, Act)>) {
        let t = self.t;
        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        section_title(ui.painter(), b.left_center() - vec2(0.0, 4.0), name, n, t);
        let mut x = b.right();
        for (label, kind, act) in buttons.into_iter().rev() {
            x -= btn_width(ui, label, 30.0);
            if W::new(ui, t).btn(pos2(x, b.center().y - 19.0), 30.0, Id::new((name, label)), None, label, kind).0.clicked() { self.acts.push(act); }
            x -= 8.0;
        }
    }

    fn queue_view(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let (items, paused, looking) = { let l = self.q().list(); (l.items.clone(), l.paused, l.looking > 0) };
        if items.is_empty() { return self.welcome(ui, r, looking) }
        let (mut now, mut waiting, mut over) = (Vec::new(), Vec::new(), Vec::new());
        for i in items { match &i.state { State::Working { .. } => now.push(i), State::Waiting => waiting.push(i), _ => over.push(i) } }
        over.sort_by_key(|i| !matches!(i.state, State::Failed(_))); // what needs a look first
        // "Exists" was never work to do, so it does not count.
        let made = over.iter().filter(|i| !matches!(i.state, State::Exists(_) | State::Stopped)).count();
        let of = made + waiting.len() + now.len();
        if !now.is_empty() { ui.ctx().request_repaint_after(Duration::from_millis(250)); }
        ScrollArea::vertical().id_salt("queue").auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 40, right: 40, top: 26, bottom: 30 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if of > 1 {
                    let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                    let done = (made as f32 + now.iter().map(|i| if let State::Working { done, .. } = i.state { done } else { 0.0 }).sum::<f32>()) / of as f32;
                    let e = text(ui.painter(), pos2(b.right(), b.top() + 5.0), Align2::RIGHT_CENTER, &format!("{} being made · {} waiting · {made} of {of} done", now.len(), waiting.len()), UI, 12.0, 0.0, t.text2, 400.0);
                    text(ui.painter(), pos2(b.left(), b.top() + 5.0), Align2::LEFT_CENTER, "Whole queue", UI, 12.0, 0.0, t.text2, 200.0);
                    bar(ui.painter(), Rect::from_min_max(pos2(b.left() + 84.0, b.top() + 2.0), pos2(e.left() - 14.0, b.top() + 8.0)), done, t);
                }
                match &now[..] { [] => {} [i] => self.current(ui, i, made + 1, of), l => self.running(ui, l) }
                if !waiting.is_empty() {
                    let mut l = vec![("Remove all waiting", 0, Act::ClearWaiting)];
                    if paused && now.is_empty() { l.push(("Go on", 1, Act::Pause(false))); }
                    self.section(ui, if paused { "Queue, on hold" } else { "Queue" }, waiting.len(), l);
                    self.rows(ui, &waiting);
                }
                if !over.is_empty() {
                    let mut l = vec![("Clear list", 0, Act::Clear)];
                    let bad = over.iter().filter(|i| matches!(i.state, State::Failed(_) | State::Stopped)).count();
                    if bad > 1 { l.insert(0, ("Try all again", 0, Act::Again(None))); }
                    self.section(ui, "Finished", over.len(), l);
                    self.rows(ui, &over);
                }
            });
        });
    }

    fn settings_view(&mut self, ui: &mut Ui) {
        let t = self.t;
        ScrollArea::vertical().id_salt("settings").auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 40, right: 40, top: 26, bottom: 30 }).show(ui, |ui| {
                ui.set_width(ui.available_width().min(900.0));
                let o = self.saved.options();
                titled(ui, t, "Code discovery", |ui| {
                    for d in Discovery::ALL {
                        let (label, hint) = (d.name(), match d {
                            Discovery::Default => "The code that a test play of the game runs, and what follows from it",
                            Discovery::Thorough => "That, and a search of the whole game for code the test play does not reach. A bigger program, and a longer build",
                        });
                        let on = self.saved.discovery == d;
                        let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                        let q = q.on_hover_cursor(CursorIcon::PointingHand);
                        if q.hovered() { ui.painter().rect_filled(b.shrink2(vec2(1.0, 0.0)), 0, t.raise1); }
                        if d != Discovery::ALL[0] { ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1)); }
                        let c = pos2(b.left() + 31.0, b.center().y);
                        ui.painter().circle(c, 8.0, t.raise3, Stroke::new(1.5, if on { t.accent } else { t.raise4 }));
                        if on { ui.painter().circle_filled(c, 4.0, t.accent); }
                        text(ui.painter(), pos2(b.left() + 54.0, c.y - 9.0), Align2::LEFT_CENTER, label, UI, 14.0, 0.0, t.text, b.width() - 76.0);
                        text(ui.painter(), pos2(b.left() + 54.0, c.y + 10.0), Align2::LEFT_CENTER, hint, UI, 12.0, 0.0, t.text3, b.width() - 76.0);
                        if q.clicked() { self.acts.push(Act::Find(d)); }
                    }
                });
                titled(ui, t, "Ports", |ui| {
                    let line = |ui: &mut Ui, label: &str, hint: &str, right: f32| {
                        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
                        let w = b.width() - 66.0 - right;
                        text(ui.painter(), pos2(b.left() + 22.0, b.center().y - 9.0), Align2::LEFT_CENTER, label, UI, 14.0, 0.0, t.text, w);
                        text(ui.painter(), pos2(b.left() + 22.0, b.center().y + 10.0), Align2::LEFT_CENTER, hint, UI, 12.0, 0.0, t.text3, w);
                        b
                    };
                    let mut l = vec![("Change…", Act::PickPorts), ("Open", Act::OpenPorts)];
                    if o.ports != home().join(saved::PORTS) { l.insert(0, ("Default", Act::DefaultPorts)); }
                    let right: f32 = l.iter().map(|x| btn_width(ui, x.0, 30.0) + 8.0).sum();
                    let b = line(ui, "Ports folder", &if self.saved.ports.is_empty() { "Not chosen yet: asked for when games are added".to_string() } else { o.ports.display().to_string() }, right);
                    let mut x = b.right() - 22.0;
                    for (label, act) in l.into_iter().rev() {
                        x -= btn_width(ui, label, 30.0);
                        if W::new(ui, t).btn(pos2(x, b.center().y - 15.0), 30.0, Id::new(("ports", label)), None, label, 0).0.clicked() { self.acts.push(act); }
                        x -= 8.0;
                    }
                    let (most, at) = (Machine::get().games(), self.sliding.unwrap_or(self.saved.at_once()));
                    let b = line(ui, "Games at once", &format!("Up to {most} on this PC: {}", Machine::get().about()), 270.0);
                    ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
                    text(ui.painter(), pos2(b.right() - 22.0, b.center().y), Align2::RIGHT_CENTER, &at.to_string(), HEAD, 16.0, 0.3, t.text, 40.0);
                    if most > 1 {
                        let steps = (most - 1) as f32;
                        let r = Rect::from_min_size(pos2(b.right() - 272.0, b.center().y - 15.0), vec2(200.0, 30.0));
                        if let Some((v, done)) = W::new(ui, t).slider(r, Id::new("at-once"), (at - 1) as f32 / steps) {
                            let n = 1 + (v * steps).round() as usize;
                            self.sliding = (!done).then_some(n);
                            if done { self.acts.push(Act::AtOnce(n)); }
                        }
                    }
                    for (label, hint, on, act) in [
                        ("Name the program after the game", "Off: GenesisPort.exe, the name PortBox knows Genesis ports by. On: \"Columns.exe\", which PortBox takes for a PC game", o.game_exe, Act::GameExe),
                        ("Look in subfolders", "When a folder of games is dropped or chosen", o.subfolders, Act::Subfolders),
                    ] {
                        let b = line(ui, label, hint, 60.0);
                        ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
                        if W::new(ui, t).switch(Rect::from_center_size(pos2(b.right() - 44.0, b.center().y), vec2(44.0, 24.0)), Id::new(label), on) { self.acts.push(act); }
                    }
                    let w = btn_width(ui, "Edit…", 30.0);
                    let b = line(ui, "settings.ini", &format!("All of these settings, to edit by hand · {}", saved::file().display()), w + 8.0);
                    ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
                    if W::new(ui, t).btn(pos2(b.right() - 22.0 - w, b.center().y - 15.0), 30.0, Id::new("edit-ini"), None, "Edit…", 0).0.clicked() { self.acts.push(Act::EditIni); }
                });
                titled(ui, t, "Appearance", |ui| { note(ui, "The same themes as PortBox's.", t); self.themes(ui); });
                titled(ui, t, "About", |ui| note(ui, "NativeMD carries **segagenesisrecomp**'s recompiler, console and player, **SDL3**, and the part of **GCC** that builds a port. It needs nothing installed and downloads nothing. While it works it uses a folder under %TEMP%, removed when it closes.\nA port holds your game, so it is for your own use.", t));
            });
        });
    }
    /// PortBox's theme cards (its settings.rs, Appearance).
    fn themes(&mut self, ui: &mut Ui) {
        let t = self.t;
        let wd = ui.available_width() - 44.0;
        let cols = ((wd + 16.0) / 206.0).floor().max(1.0);
        let cw = (wd - 16.0 * (cols - 1.0)) / cols;
        let all = theme::all();
        let rows = (all.len() as f32 / cols).ceil();
        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows * 148.0 + 12.0), Sense::hover());
        for (i, s) in all.into_iter().enumerate() {
            let (cx, cy) = (i as f32 % cols, (i as f32 / cols).floor());
            let r = Rect::from_min_size(b.min + vec2(22.0 + cx * (cw + 16.0), 4.0 + cy * 148.0), vec2(cw, 132.0));
            let q = ui.interact(r, Id::new(("theme", s.name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = s.name == t.name;
            let p = ui.painter();
            if on { shadow(p, r, 8, 0, 18, alpha(t.accent, 0.35)); }
            p.rect_filled(r, 8, t.panel);
            let pic = r.with_max_y(r.top() + 92.0);
            let top = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
            p.rect_filled(pic, top, s.bg);
            p.rect_filled(pic.with_max_y(r.top() + 22.0), top, s.bar_top);
            p.rect_stroke(Rect::from_center_size(r.min + vec2(15.0, 11.0), Vec2::splat(10.0)), 3, Stroke::new(2.0, s.accent), StrokeKind::Inside);
            for k in 0..3 { p.rect_filled(Rect::from_min_size(r.min + vec2(28.0 + 32.0 * k as f32, 9.0), vec2(26.0, 4.0)), 2, if k == 0 { s.text } else { s.text3 }); }
            p.rect_filled(Rect::from_min_size(r.min + vec2(29.0, 15.0), vec2(24.0, 2.0)), 1, s.accent);
            let tw = (cw - 32.0) / 3.0;
            for k in 0..3 {
                let c = Rect::from_min_size(r.min + vec2(9.0 + k as f32 * (tw + 7.0), 32.0), vec2(tw, 50.0));
                if k == 0 { p.rect_filled(c.expand(2.0), 4, s.accent); }
                p.rect_filled(c, 3, s.panel);
            }
            p.circle_filled(pos2(r.left() + 19.0, r.bottom() - 20.0), 5.0, s.accent);
            text(p, pos2(r.left() + 32.0, r.bottom() - 20.0), Align2::LEFT_CENTER, &s.name.to_uppercase(), HEAD, 13.0, 1.0, t.text, 120.0);
            if on { text(p, pos2(r.right() - 12.0, r.bottom() - 20.0), Align2::RIGHT_CENTER, "IN USE", HEAD, 10.5, 1.2, t.accent2, 99.0); }
            p.rect_stroke(r, 8, Stroke::new(2.0, if on { t.accent } else if q.hovered() { t.raise4 } else { t.raise3 }), StrokeKind::Inside);
            if q.clicked() { self.acts.push(Act::Theme(s.name)); }
        }
    }

    /// The first games ask where ports go (PortBox's question box).
    fn ask_ports(&mut self, ctx: &Context, full: Rect) {
        if self.pending.is_empty() { return }
        let t = self.t;
        let layer = LayerId::new(Order::Foreground, Id::new("where"));
        let here = home().join(saved::PORTS);
        let body = format!("Each game gets a folder of its own there. Choose a folder, or use **{}**.\n\nThis is asked once. It is kept in settings.ini beside NativeMD and can be changed there or in Settings.", here.display());
        Area::new(layer.id).order(Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
            ui.allocate_rect(full, Sense::click());
            let p = ui.painter().clone();
            p.rect_filled(full, 0, Color32::from_black_alpha(178));
            let h = para(&p.with_clip_rect(Rect::NOTHING), pos2(0.0, 0.0), &body, 14.0, t.text2, t.text, 512.0);
            let b = Rect::from_center_size(full.center(), vec2(560.0, h + 140.0));
            shadow(&p, b, 8, 10, 40, Color32::from_black_alpha(160));
            p.rect(b, 8, t.panel, Stroke::new(1.0, t.raise3b), StrokeKind::Inside);
            text(&p, b.min + vec2(24.0, 34.0), Align2::LEFT_CENTER, "Where should finished ports go?", HEAD, 18.0, 0.3, t.text, 512.0);
            para(&p, b.min + vec2(24.0, 56.0), &body, 14.0, t.text2, t.text, 512.0);
            let mut x = b.left() + 24.0;
            for (label, kind, act) in [("Choose a folder…", 1, Act::PickPorts), ("Use Ports", 0, Act::DefaultPorts), ("Cancel", 0, Act::Forget)] {
                let (q, w) = W::new(ui, t).btn(pos2(x, b.bottom() - 58.0), 36.0, layer.id.with(label), None, label, kind);
                x += w + 10.0;
                if q.clicked() { self.acts.push(act); }
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) { self.acts.push(Act::Forget); }
    }

    fn overlays(&mut self, ctx: &Context, full: Rect) {
        let t = self.t;
        self.ask_ports(ctx, full);
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop")));
            p.rect_filled(full, 0, Color32::from_black_alpha(190));
            p.rect_stroke(full.shrink(24.0), 12, Stroke::new(2.0, t.accent), StrokeKind::Inside);
            text(&p, full.center(), Align2::CENTER_CENTER, "Drop Mega Drive games or folders of them to recompile", HEAD, 22.0, 0.5, t.text, 900.0);
        }
        let now = ctx.input(|i| i.time);
        let on = self.toast.as_ref().is_some_and(|x| x.until > now);
        let a = ctx.animate_bool_with_time(Id::new("toast"), on, 0.25);
        if let (Some(m), true) = (&self.toast, a > 0.0) {
            let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("toast")));
            let g = p.layout(m.text.clone(), font(UI, 14.0), t.text, (full.width() - 120.0).min(760.0));
            let size = g.size() + vec2(39.0, 22.0);
            let b = Rect::from_min_size(pos2(full.center().x - size.x / 2.0, full.bottom() - 26.0 - size.y + 20.0 * (1.0 - a)), size);
            p.multiply_opacity(a);
            shadow(&p, b, 6, 10, 30, Color32::from_black_alpha(128));
            p.rect(b, 6, t.panel2, Stroke::new(1.0, t.raise3b), StrokeKind::Inside);
            p.rect_filled(b.with_max_x(b.left() + 3.0), CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, if m.err { RED } else { t.accent });
            p.galley(b.min + vec2(21.0, 11.0), g, t.text);
            if on { ctx.request_repaint_after(Duration::from_secs_f64((m.until - now).max(0.02))); }
        }
    }

    fn app_bar(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let ctx = ui.ctx().clone();
        let bar = ui.interact(r, Id::new("bar"), Sense::click_and_drag());
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if bar.double_clicked() { ctx.send_viewport_cmd(ViewportCommand::Maximized(!max)); }
        else if bar.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        let mut w = W::new(ui, t);
        shadow(&w.p, r, 0, 4, 18, Color32::from_black_alpha(115));
        vgrad(&w.p, r, t.bar_top, t.bar_bottom);
        w.p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::BLACK));
        w.p.hline(r.x_range(), r.bottom() + 0.5, Stroke::new(1.0, t.raise2));
        let cy = r.center().y;
        let logo = Rect::from_center_size(pos2(r.left() + 33.0, cy), Vec2::splat(30.0));
        w.p.rect(logo, 6, Color32::from_gray(24), Stroke::new(1.5, t.accent), StrokeKind::Inside);
        text(&w.p, logo.center() - vec2(0.0, 1.5), Align2::CENTER_CENTER, "NM", HEAD, 13.5, 0.0, Color32::WHITE, 30.0);
        w.p.rect_filled(Rect::from_min_max(logo.min + vec2(6.5, 22.5), logo.min + vec2(23.5, 24.5)), 0, t.accent);
        let brand = text(&w.p, pos2(r.left() + 60.0, cy), Align2::LEFT_CENTER, "NativeMD", HEAD, 19.0, 0.4, Color32::WHITE, 200.0);

        let mut x = r.right();
        for (id, ic) in [("close", 0), ("max", 1), ("min", 2)] {
            let b = Rect::from_min_max(pos2(x - 46.0, r.top()), pos2(x, r.bottom() - 1.0));
            x -= 46.0;
            let q = w.ui.interact(b, Id::new(id), Sense::click());
            if q.hovered() { w.p.rect_filled(b, 0, if ic == 0 { Color32::from_rgb(196, 43, 28) } else { t.raise2 }); }
            let s = Stroke::new(1.1, if q.hovered() { Color32::WHITE } else { t.text2 });
            let c = b.center();
            match ic {
                0 => { w.p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s); w.p.line_segment([c + vec2(4.5, -4.5), c + vec2(-4.5, 4.5)], s); }
                1 if max => { w.p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(8.0)), 0, s, StrokeKind::Middle);
                    w.p.line(vec![c + vec2(-3.0, -5.0), c + vec2(5.0, -5.0), c + vec2(5.0, 3.0)], s); }
                1 => { w.p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 0, s, StrokeKind::Middle); }
                _ => { w.p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s); }
            }
            if q.clicked() {
                ctx.send_viewport_cmd(match ic { 0 => ViewportCommand::Close, 1 => ViewportCommand::Maximized(!max), _ => ViewportCommand::Minimized(true) });
            }
        }
        x -= 10.0;
        let folder = Rect::from_center_size(pos2(x - 18.0, cy), Vec2::splat(36.0));
        if w.icon_btn(folder, Id::new("folder"), FOLDER, 18.0, false, "Open the ports folder") { self.acts.push(Act::OpenPorts); }
        let add = folder.translate(vec2(-40.0, 0.0));
        let q = w.ui.interact(add, Id::new("add"), Sense::click());
        if q.hovered() { w.p.rect_filled(add, 6, t.raise2); }
        icon(&w.p, ADD, add.center(), 18.0, if q.hovered() { Color32::WHITE } else { t.text2 });
        Popup::menu(&q).align(RectAlign::BOTTOM_END).gap(4.0).width(290.0).frame(pop_frame(t)).show(|ui| {
            if pop_item(ui, t, 280.0, "Games…", "One or more .bin, .md, .gen, .smd or .zip files", false) { self.acts.push(Act::AddGames); }
            if pop_item(ui, t, 280.0, "Folder of games…", "Every Mega Drive game in it goes in the queue", false) { self.acts.push(Act::AddFolder); }
        });

        let left = w.ui.is_enabled().then(|| self.q().list().items.iter().filter(|i| !i.state.over()).count()).unwrap_or(0);
        let mut tx = brand.right() + 26.0;
        for (name, n, set) in [("Queue", left, false), ("Settings", 0, true)] {
            if set { tx += 10.0; w.p.vline(tx - 8.0, r.top() + 18.0..=r.bottom() - 18.0, Stroke::new(1.0, t.raise3)); }
            let meas = |s: &str, size: f32, sp: f32| {
                let mut f = TextFormat::simple(font(HEAD, size), t.text);
                f.extra_letter_spacing = sp;
                w.p.layout_job(text::LayoutJob::single_section(s.into(), f)).size().x
            };
            let up = name.to_uppercase();
            let width = 36.0 + meas(&up, 13.0, 1.6) + if n > 0 { 7.0 + meas(&n.to_string(), 11.0, 0.5) } else { 0.0 };
            let b = Rect::from_min_size(pos2(tx, r.top()), vec2(width, r.height()));
            tx = b.right() + 6.0;
            let q = w.ui.interact(b, Id::new(("tab", name)), Sense::click());
            if q.clicked() { self.acts.push(Act::View(set)); }
            let on = self.settings == set;
            let e = text(&w.p, pos2(b.left() + 18.0, cy), Align2::LEFT_CENTER, &up, HEAD, 13.0, 1.6, if on || q.hovered() { Color32::WHITE } else { t.text2 }, f32::INFINITY);
            if n > 0 { text(&w.p, pos2(e.right() + 6.0, cy + 1.0), Align2::LEFT_CENTER, &n.to_string(), HEAD, 11.0, 0.5, t.text3, f32::INFINITY); }
            if on {
                let u = Rect::from_min_max(pos2(b.left() + 12.0, r.bottom() - 4.0), pos2(b.right() - 12.0, r.bottom() - 1.0));
                shadow(&w.p, u, 2, 0, 12, alpha(t.accent, 0.7));
                w.p.rect_filled(u, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, t.accent);
            }
        }
    }

    /// The window has no frame of its own, so its edges resize it here (as PortBox's).
    fn edges(&self, ctx: &Context, r: Rect) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return }
        let Some(m) = ctx.pointer_hover_pos() else { return };
        let (e, w, n, s) = (m.x > r.right() - 5.0, m.x < r.left() + 5.0, m.y < r.top() + 4.0, m.y > r.bottom() - 5.0);
        use ResizeDirection as D;
        let (d, c) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe), (true, _, _, true) => (D::NorthEast, CursorIcon::ResizeNeSw),
            (_, true, true, _) => (D::SouthWest, CursorIcon::ResizeNeSw), (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
            (true, ..) => (D::North, CursorIcon::ResizeVertical), (_, true, ..) => (D::South, CursorIcon::ResizeVertical),
            (_, _, true, _) => (D::West, CursorIcon::ResizeHorizontal), (_, _, _, true) => (D::East, CursorIcon::ResizeHorizontal),
            _ => return,
        };
        ctx.set_cursor_icon(c);
        if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { self.t.bg.to_normalized_gamma_f32() }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.reread(&ctx);
        while let Ok(p) = self.rx.try_recv() {
            match p {
                Picked::Games(l) => self.add(l),
                Picked::Ports(p) => if let Some(p) = p { self.set_ports(&ctx, p.display().to_string()) },
            }
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        self.add(dropped);
        let said = std::mem::take(&mut self.q().list().said);
        if !said.is_empty() {
            let err = said.iter().any(|s| s.1);
            self.say(&ctx, said.into_iter().map(|s| s.0).collect::<Vec<_>>().join("\n"), err);
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0, self.t.bg);
        self.edges(&ctx, full);
        let body = full.with_min_y(full.top() + BAR);
        let mut c = ui.new_child(UiBuilder::new().id_salt("body").max_rect(body));
        c.set_clip_rect(body);
        if self.settings { self.settings_view(&mut c) } else { self.queue_view(&mut c, body) }
        self.app_bar(ui, full.with_max_y(full.top() + BAR));
        self.overlays(&ctx, full);
        for a in std::mem::take(&mut self.acts) { self.act(&ctx, frame, a); ctx.request_repaint(); }
    }
    /// The games being made are stopped, and the work folder removed.
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { self.queue = None; }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The Settings page as it is drawn, clicked at heights from the top down: both searches are there, before anything of the Ports card.
    #[test]
    fn discovery_comes_first_and_can_be_clicked() {
        let ctx = Context::default();
        fonts(&ctx);
        let saved = Saved::default();
        let (tx, rx) = mpsc::channel();
        let mut a = App { t: theme::by_name(&saved.theme), queue: Some(Queue::new(saved.options(), || {})), saved, stamp: saved::stamp(&saved::file()), pending: vec![], acts: vec![], settings: true, toast: None, sliding: None, tx, rx };
        style(&ctx, a.t);
        let mut draw = |events: Vec<Event>| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 700.0))), events, ..Default::default() };
            #[allow(deprecated)]
            let _ = ctx.run_ui(input, |ui| a.settings_view(ui));
            a.acts.drain(..).map(|x| match x { Act::Find(d) => d.name(), _ => "other" }).collect::<Vec<_>>()
        };
        for _ in 0..3 { draw(vec![]); }
        let mut met = vec![];
        for y in (30..600).step_by(10) {
            let pos = pos2(300.0, y as f32);
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            draw(vec![Event::PointerMoved(pos)]);
            draw(vec![button(true)]);
            met.extend(draw(vec![button(false)]));
            draw(vec![]);
        }
        met.dedup();
        assert_eq!(met[..2], ["Default", "Thorough"], "{met:?}");
        assert!(met[2..].iter().all(|m| *m == "other"), "{met:?}");
    }
}
