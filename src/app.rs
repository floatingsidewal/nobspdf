//! The window: pages in one scrolling column, thumbnails on the left, one row
//! of tools on top, and a bar at the bottom only when there is something to save.

use crate::doc::{self, Cmd, DocInfo, Edit, Hit, Job, Link, Msg, PageData};
use crate::names::{self, Format, Scope};
use crate::pdfium::FieldKind;
use crate::recent::Recent;
use crate::reveal::reveal;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Id, Key, Margin, Pos2, Rect,
    Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(17, 18, 23);
const DESK: Color32 = Color32::from_rgb(26, 27, 34);
const SURF: Color32 = Color32::from_rgb(31, 33, 41);
const SURF2: Color32 = Color32::from_rgb(43, 46, 57);
const LINE: Color32 = Color32::from_rgb(46, 49, 60);
const TEXT: Color32 = Color32::from_rgb(234, 235, 241);
const DIM: Color32 = Color32::from_rgb(146, 150, 165);
/// NoBSPdf violet (assets/brand/BRAND.md).
const ACCENT: Color32 = Color32::from_rgb(139, 124, 246);
const INK: Color32 = Color32::from_rgb(17, 20, 28);
const OK: Color32 = Color32::from_rgb(72, 210, 150);
const DANGER: Color32 = Color32::from_rgb(255, 110, 110);
const HIT: Color32 = Color32::from_rgba_premultiplied(120, 100, 0, 90);
const HIT_NOW: Color32 = Color32::from_rgba_premultiplied(160, 80, 0, 140);
const SIGN: Color32 = Color32::from_rgb(24, 44, 120);

/// Points on screen per PDF point at 100%: PDF points are 1/72 inch, egui's are 1/96.
const SCALE: f32 = 96.0 / 72.0;
const GAP: f32 = 14.0;
const PAD: f32 = 18.0;
const THUMB_W: f32 = 104.0;
const INK_WIDTH: f32 = 1.6;

pub fn run(path: Option<PathBuf>) -> eframe::Result<()> {
    let (icon, iw, ih) = crate::appicon::rgba(false);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NoBSPdf")
            .with_inner_size([1060.0, 820.0])
            .with_min_inner_size([560.0, 360.0])
            .with_icon(Arc::new(egui::IconData { rgba: icon, width: iw, height: ih }))
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("NoBSPdf", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, path)))))
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Width,
    Page,
    Manual,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Note,
    Draw,
}

struct Tex {
    tex: TextureHandle,
    w: u32,
    rev: u64,
}

struct Status {
    text: String,
    reveal: Option<PathBuf>,
    error: bool,
    at: Instant,
}

/// A question the bottom bar is asking.
enum Ask {
    /// The edited copy's name is taken.
    Overwrite(PathBuf),
    /// Opening another file would lose the edits.
    Discard(PathBuf),
    /// Closing the window would lose the edits.
    Close,
}

struct NoteDraft {
    page: usize,
    u: f32,
    v: f32,
    text: String,
    size: f32,
    focus: bool,
}

struct FieldEdit {
    page: usize,
    idx: usize,
    text: String,
    focus: bool,
}

struct Search {
    open: bool,
    focus: bool,
    query: String,
    sent: String,
    id: u64,
    hits: Vec<Hit>,
    cur: Option<usize>,
    done: bool,
}

/// Page positions at the current zoom, in content coordinates.
struct Lay {
    tops: Vec<f32>,
    sizes: Vec<Vec2>,
    width: f32,
    height: f32,
}

impl Lay {
    fn new(sizes: &[(f32, f32)], zoom: f32, min_w: f32) -> Lay {
        let mut tops = Vec::with_capacity(sizes.len());
        let mut ss = Vec::with_capacity(sizes.len());
        let mut y = PAD;
        let mut w: f32 = 0.0;
        for &(pw, ph) in sizes {
            let s = vec2(pw * SCALE * zoom, ph * SCALE * zoom);
            tops.push(y);
            ss.push(s);
            y += s.y + GAP;
            w = w.max(s.x);
        }
        Lay { tops, sizes: ss, width: (w + 2.0 * PAD).max(min_w), height: y - GAP + PAD }
    }

    fn rect(&self, i: usize) -> Rect {
        let s = self.sizes[i];
        Rect::from_min_size(pos2(((self.width - s.x) / 2.0).max(PAD), self.tops[i]), s)
    }

    /// The page at content height `y` (or the nearest one).
    fn at(&self, y: f32) -> usize {
        match self.tops.binary_search_by(|t| t.partial_cmp(&y).unwrap()) {
            Ok(i) => i,
            Err(0) => 0,
            Err(i) => i - 1,
        }
    }
}

struct App {
    ctx: egui::Context,
    link: Link,
    pipe: std::sync::mpsc::Receiver<PathBuf>,
    recent: Recent,

    path: Option<PathBuf>,
    loading: Option<PathBuf>,
    info: Option<DocInfo>,
    saved_edits: i64,
    password: Option<(PathBuf, String, bool)>,
    error: Option<String>,

    zoom: f32,
    fit: Fit,
    offset: Vec2,
    view: Vec2,
    scroll_to: Option<f32>,
    /// Keep this page and fraction of it at the top after a zoom.
    anchor: Option<(usize, f32)>,
    current: usize,
    page_box: String,
    page_box_focus: bool,

    tex: HashMap<usize, Tex>,
    thumbs: HashMap<usize, Tex>,
    requested: HashMap<(bool, usize), (u32, u64)>,
    seq: u64,
    data: HashMap<usize, Arc<PageData>>,
    data_asked: HashMap<usize, u64>,

    sel: Option<(usize, usize, usize)>,
    selecting: bool,
    panning: bool,
    search: Search,
    tool: Tool,
    note: Option<NoteDraft>,
    note_size: f32,
    field: Option<FieldEdit>,
    choice: Option<(usize, usize)>,
    stroke: Option<(usize, Vec<(f32, f32)>)>,
    /// Strokes sent but not yet in a fresh render of their page.
    inked: Vec<(usize, Vec<(f32, f32)>, u64)>,
    structural: bool,

    sidebar: bool,
    export_all: bool,
    status: Option<Status>,
    ask: Option<Ask>,
    closing: bool,
    mark: Option<TextureHandle>,
}

impl App {
    fn new(cc: &eframe::CreationContext, path: Option<PathBuf>) -> App {
        setup_style(&cc.egui_ctx);
        crate::titlebar::dark(cc);
        let c = cc.egui_ctx.clone();
        let link = doc::start(move || c.request_repaint());
        let (tx, pipe) = std::sync::mpsc::channel();
        let c = cc.egui_ctx.clone();
        crate::single::listen(tx, move || {
            c.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            c.send_viewport_cmd(egui::ViewportCommand::Focus);
            c.request_repaint();
        });
        let mut app = App::with(cc.egui_ctx.clone(), link, pipe, Recent::load());
        if let Some(p) = path {
            app.open(p, None);
        }
        app
    }

    fn with(ctx: egui::Context, link: Link, pipe: std::sync::mpsc::Receiver<PathBuf>, recent: Recent) -> App {
        App {
            ctx,
            link,
            pipe,
            sidebar: recent.sidebar,
            recent,
            path: None,
            loading: None,
            info: None,
            saved_edits: 0,
            password: None,
            error: None,
            zoom: 1.0,
            fit: Fit::Width,
            offset: Vec2::ZERO,
            view: Vec2::ZERO,
            scroll_to: None,
            anchor: None,
            current: 0,
            page_box: String::new(),
            page_box_focus: false,
            tex: HashMap::new(),
            thumbs: HashMap::new(),
            requested: HashMap::new(),
            seq: 0,
            data: HashMap::new(),
            data_asked: HashMap::new(),
            sel: None,
            selecting: false,
            panning: false,
            search: Search { open: false, focus: false, query: String::new(), sent: String::new(), id: 0, hits: vec![], cur: None, done: true },
            tool: Tool::Select,
            note: None,
            note_size: 12.0,
            field: None,
            choice: None,
            stroke: None,
            inked: Vec::new(),
            structural: false,
            export_all: false,
            status: None,
            ask: None,
            closing: false,
            mark: None,
        }
    }

    fn rev(&self) -> u64 {
        self.info.as_ref().map(|i| i.rev).unwrap_or(0)
    }

    fn dirty(&self) -> bool {
        self.info.as_ref().map(|i| i.edits != self.saved_edits).unwrap_or(false)
    }

    fn pages(&self) -> usize {
        self.info.as_ref().map(|i| i.sizes.len()).unwrap_or(0)
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status { text: text.into(), reveal: None, error, at: Instant::now() });
    }

    // ------------------------------------------------------------------ files

    /// Opens `p`, first asking if that would lose edits.
    fn request_open(&mut self, p: PathBuf) {
        if self.dirty() {
            self.ask = Some(Ask::Discard(p));
        } else {
            self.open(p, None);
        }
    }

    fn open(&mut self, p: PathBuf, password: Option<String>) {
        self.remember_page();
        self.loading = Some(p.clone());
        self.error = None;
        let _ = self.link.tx.send(Cmd::Open { path: p, password });
    }

    fn pick(&mut self) {
        let mut d = rfd::FileDialog::new().add_filter("PDF", &["pdf"]);
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            self.request_open(p);
        }
    }

    fn pick_merge(&mut self) {
        let mut d = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_title("Add the pages of another PDF at the end");
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            self.edit(Edit::Merge { path: p });
        }
    }

    fn remember_page(&mut self) {
        if let Some(p) = &self.path {
            self.recent.set_page(p, self.current);
            self.recent.save();
        }
    }

    fn edit(&mut self, e: Edit) {
        if matches!(e, Edit::Delete { .. } | Edit::Move { .. } | Edit::Merge { .. }) {
            self.structural = true;
        }
        self.sel = None;
        let _ = self.link.tx.send(Cmd::Edit(e));
    }

    fn undo(&mut self) {
        if self.info.as_ref().map(|i| i.can_undo).unwrap_or(false) {
            self.structural = true;
            self.sel = None;
            let _ = self.link.tx.send(Cmd::Undo);
        }
    }

    /// "Save copy": `<name> (edited).pdf` beside the original, asking before
    /// it replaces anything.
    fn save(&mut self, overwrite: bool, keep_both: bool) {
        let Some(src) = self.path.clone() else { return };
        let mut dest = names::edited_name(&src);
        if dest.exists() && !overwrite {
            if keep_both {
                dest = names::free_name(&dest);
            } else {
                self.ask = Some(Ask::Overwrite(dest));
                return;
            }
        }
        self.ask = None;
        self.commit_field();
        let _ = self.link.tx.send(Cmd::Save { dest });
    }

    // ------------------------------------------------------------------ messages

    fn poll(&mut self) {
        while let Ok(p) = self.pipe.try_recv() {
            self.request_open(p);
        }
        while let Ok(m) = self.link.rx.try_recv() {
            match m {
                Msg::Opened { path, info } => {
                    self.loading = None;
                    self.password = None;
                    self.reset_view();
                    let n = info.sizes.len();
                    let page = self.recent.page(&path).filter(|&p| p < n).unwrap_or(0);
                    self.saved_edits = info.edits;
                    self.info = Some(info);
                    self.current = page;
                    self.anchor = Some((page, 0.0));
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} - NoBSPdf", names::file_name(&path))));
                    self.path = Some(path);
                    self.remember_page();
                }
                Msg::OpenFailed { path, error, password } => {
                    self.loading = None;
                    if password {
                        let wrong = self.password.as_ref().map(|(p, _, _)| *p == path).unwrap_or(false);
                        self.password = Some((path, String::new(), wrong));
                    } else {
                        self.password = None;
                        if self.path.is_some() {
                            self.say(format!("{}: {error}", names::file_name(&path)), true);
                        } else {
                            self.error = Some(format!("{}\n{error}", names::file_name(&path)));
                        }
                    }
                }
                Msg::Rendered { job, rgba } => self.rendered(job, rgba),
                Msg::PageData { rev, page, data } => {
                    if rev == self.rev() {
                        self.data.insert(page, data);
                    }
                }
                Msg::Hits { id, hits, done } => {
                    if id == self.search.id {
                        let first = self.search.hits.is_empty() && !hits.is_empty();
                        self.search.hits.extend(hits);
                        self.search.done = done;
                        if first {
                            self.goto_hit(self.first_hit_from(self.current));
                        }
                    }
                }
                Msg::Changed { info } => self.changed(info),
                Msg::Failed(e) => self.say(e, true),
                Msg::Exported(r) => match r {
                    Ok(p) => {
                        self.status = Some(Status {
                            text: format!("Exported {}", names::file_name(&p)),
                            reveal: Some(p),
                            error: false,
                            at: Instant::now(),
                        });
                    }
                    Err(e) => self.say(format!("Export failed: {e}"), true),
                },
                Msg::Saved(r) => match r {
                    Ok(p) => {
                        self.saved_edits = self.info.as_ref().map(|i| i.edits).unwrap_or(0);
                        self.status = Some(Status {
                            text: format!("Saved {}", names::file_name(&p)),
                            reveal: Some(p.clone()),
                            error: false,
                            at: Instant::now(),
                        });
                        self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} - NoBSPdf", names::file_name(&p))));
                        self.path = Some(p);
                        self.remember_page();
                        if self.closing {
                            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Err(e) => {
                        self.closing = false;
                        self.say(format!("Save failed: {e}"), true);
                    }
                },
            }
        }
    }

    fn reset_view(&mut self) {
        self.tex.clear();
        self.thumbs.clear();
        self.requested.clear();
        self.data.clear();
        self.data_asked.clear();
        self.sel = None;
        self.note = None;
        self.field = None;
        self.choice = None;
        self.stroke = None;
        self.inked.clear();
        self.ask = None;
        self.status = None;
        self.search.hits.clear();
        self.search.cur = None;
        self.search.sent.clear();
        self.tool = Tool::Select;
    }

    fn changed(&mut self, info: DocInfo) {
        let old = self.info.take();
        let same_count = old.as_ref().map(|o| o.sizes.len() == info.sizes.len()).unwrap_or(false);
        if self.structural || !same_count {
            self.tex.clear();
            self.thumbs.clear();
        } else if let Some(o) = &old {
            for (i, (a, b)) in o.sizes.iter().zip(&info.sizes).enumerate() {
                if a != b {
                    self.tex.remove(&i);
                    self.thumbs.remove(&i);
                }
            }
        }
        self.structural = false;
        self.requested.clear();
        self.data.clear();
        self.data_asked.clear();
        self.field = None;
        self.choice = None;
        self.current = self.current.min(info.sizes.len().saturating_sub(1));
        self.info = Some(info);
        if self.search.open && !self.search.sent.is_empty() {
            let q = self.search.sent.clone();
            self.start_search(q);
        }
        let title = self.path.as_ref().map(|p| names::file_name(p)).unwrap_or_default();
        let mark = if self.dirty() { " (edited)" } else { "" };
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{title}{mark} - NoBSPdf")));
    }

    fn rendered(&mut self, job: Job, rgba: Vec<u8>) {
        if job.rev != self.rev() {
            return;
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([job.w as usize, job.h as usize], &rgba);
        let name = format!("{}{}", if job.thumb { "t" } else { "p" }, job.page);
        let tex = self.ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        let t = Tex { tex, w: job.w, rev: job.rev };
        if job.thumb {
            self.thumbs.insert(job.page, t);
        } else {
            self.tex.insert(job.page, t);
            self.inked.retain(|(p, _, r)| !(*p == job.page && *r < job.rev));
        }
    }

    // ------------------------------------------------------------------ search

    fn start_search(&mut self, q: String) {
        self.search.id += 1;
        self.search.hits.clear();
        self.search.cur = None;
        self.search.done = q.is_empty();
        self.search.sent = q.clone();
        let _ = self.link.tx.send(Cmd::Search { id: self.search.id, query: q });
    }

    fn first_hit_from(&self, page: usize) -> usize {
        self.search.hits.iter().position(|h| h.page >= page).unwrap_or(0)
    }

    fn goto_hit(&mut self, i: usize) {
        let Some(h) = self.search.hits.get(i) else { return };
        self.search.cur = Some(i);
        let (page, r) = (h.page, h.rects.first().copied().unwrap_or([0.0; 4]));
        self.show_spot(page, r[1]);
    }

    fn step_hit(&mut self, d: isize) {
        let n = self.search.hits.len();
        if n == 0 {
            return;
        }
        let i = match self.search.cur {
            Some(c) => (c as isize + d).rem_euclid(n as isize) as usize,
            None => self.first_hit_from(self.current),
        };
        self.goto_hit(i);
    }

    /// Scrolls so that height `v` (0..1) of `page` is a third of the way down the view.
    fn show_spot(&mut self, page: usize, v: f32) {
        self.anchor = Some((page, v));
        self.scroll_to = Some(f32::NAN); // resolved against the layout in `pages`
    }

    fn jump(&mut self, page: usize) {
        let n = self.pages();
        if n == 0 {
            return;
        }
        self.anchor = Some((page.min(n - 1), 0.0));
        self.scroll_to = None;
    }

    // ------------------------------------------------------------------ input

    fn keys(&mut self) {
        let typing = self.ctx.egui_wants_keyboard_input();
        let (ctrl, shift) = self.ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let ctx = self.ctx.clone();
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if ctrl && pressed(Key::O) {
            self.pick();
        }
        if self.info.is_none() {
            return;
        }
        if ctrl && pressed(Key::F) {
            self.search.open = true;
            self.search.focus = true;
        }
        if ctrl && pressed(Key::S) && self.dirty() {
            self.save(false, false);
        }
        if ctrl && pressed(Key::G) {
            self.page_box_focus = true;
        }
        if pressed(Key::F3) {
            self.step_hit(if shift { -1 } else { 1 });
        }
        if pressed(Key::Escape) {
            if self.note.is_some() || self.field.is_some() || self.choice.is_some() {
                self.note = None;
                self.field = None;
                self.choice = None;
            } else if self.tool != Tool::Select {
                self.tool = Tool::Select;
            } else if self.search.open {
                self.search.open = false;
            } else {
                self.sel = None;
            }
        }
        if typing {
            return;
        }
        if ctrl && pressed(Key::Z) {
            self.undo();
        }
        // Ctrl+C arrives as a copy event, never as a key press.
        if self.ctx.input(|i| i.events.contains(&egui::Event::Copy)) {
            self.copy();
        }
        if ctrl && pressed(Key::A) {
            if let Some(d) = self.data.get(&self.current) {
                if !d.chars.is_empty() {
                    self.sel = Some((self.current, 0, d.chars.len() - 1));
                }
            }
        }
        let zoom_in = self.ctx.input(|i| i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals));
        if ctrl && zoom_in {
            self.set_zoom(self.zoom * 1.2);
        }
        if ctrl && pressed(Key::Minus) {
            self.set_zoom(self.zoom / 1.2);
        }
        if ctrl && pressed(Key::Num0) {
            self.set_fit(Fit::Width);
        }
        let page = |d: f32| d * (self.view.y - 40.0).max(40.0);
        let mut dy = 0.0;
        if pressed(Key::ArrowDown) {
            dy += 60.0;
        }
        if pressed(Key::ArrowUp) {
            dy -= 60.0;
        }
        if pressed(Key::PageDown) || (pressed(Key::Space) && !shift) {
            dy += page(1.0);
        }
        if pressed(Key::PageUp) || (pressed(Key::Space) && shift) {
            dy -= page(1.0);
        }
        if dy != 0.0 {
            self.scroll_to = Some(self.offset.y + dy);
        }
        if pressed(Key::Home) {
            self.jump(0);
        }
        if pressed(Key::End) {
            self.jump(self.pages().saturating_sub(1));
        }
        if pressed(Key::ArrowRight) && self.fit == Fit::Page {
            self.jump(self.current + 1);
        }
        if pressed(Key::ArrowLeft) && self.fit == Fit::Page {
            self.jump(self.current.saturating_sub(1));
        }
    }

    fn copy(&mut self) {
        let Some((page, a, b)) = self.sel else { return };
        if let Some(d) = self.data.get(&page) {
            let t = doc::text_of(&d.chars, a, b);
            if !t.is_empty() {
                self.ctx.copy_text(t);
            }
        }
    }

    fn drops(&mut self) {
        let files: Vec<PathBuf> = self.ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = files.into_iter().find(|p| names::is_pdf(p)) {
            self.request_open(p);
        }
    }

    fn set_zoom(&mut self, z: f32) {
        self.keep_place();
        self.zoom = z.clamp(0.1, 8.0);
        self.fit = Fit::Manual;
    }

    fn set_fit(&mut self, f: Fit) {
        self.keep_place();
        self.fit = f;
    }

    /// Remembers what is at the top of the view, so a zoom keeps it there.
    fn keep_place(&mut self) {
        let Some(info) = &self.info else { return };
        let lay = Lay::new(&info.sizes, self.zoom, self.view.x);
        if lay.tops.is_empty() {
            return;
        }
        let i = lay.at(self.offset.y + PAD);
        let f = ((self.offset.y - lay.tops[i]) / lay.sizes[i].y.max(1.0)).clamp(-0.5, 1.0);
        self.anchor = Some((i, f));
        self.scroll_to = None;
    }

    fn fit_zoom(&self, avail: Vec2) -> f32 {
        let Some(info) = &self.info else { return self.zoom };
        let w = info.sizes.iter().map(|s| s.0).fold(1.0, f32::max);
        let zw = (avail.x - 2.0 * PAD - 14.0) / (w * SCALE);
        match self.fit {
            Fit::Manual => self.zoom,
            Fit::Width => zw.clamp(0.1, 8.0),
            Fit::Page => {
                let (pw, ph) = info.sizes.get(self.current).copied().unwrap_or((w, w));
                let zh = (avail.y - 2.0 * PAD) / (ph * SCALE);
                let zw = (avail.x - 2.0 * PAD - 14.0) / (pw * SCALE);
                zw.min(zh).clamp(0.1, 8.0)
            }
        }
    }

    // ------------------------------------------------------------------ rendering requests

    /// The pixel size to draw a page shown at `s` points.
    fn px(&self, s: Vec2, max_side: usize) -> (u32, u32) {
        let ppp = self.ctx.pixels_per_point();
        let (mut w, mut h) = (s.x * ppp, s.y * ppp);
        let cap = (max_side as f32).min(8192.0);
        let k = (cap / w.max(h)).min((40_000_000.0 / (w * h).max(1.0)).sqrt()).min(1.0);
        w *= k;
        h *= k;
        (w.round().max(1.0) as u32, h.round().max(1.0) as u32)
    }

    fn want(&mut self, jobs: &mut Vec<Job>, thumb: bool, page: usize, s: Vec2) {
        let max_side = self.ctx.input(|i| i.max_texture_side);
        let (w, h) = self.px(s, max_side);
        let rev = self.rev();
        let have = if thumb { self.thumbs.get(&page) } else { self.tex.get(&page) };
        if have.map(|t| t.rev == rev && t.w.abs_diff(w) <= 1).unwrap_or(false) {
            return;
        }
        let seq = match self.requested.get(&(thumb, page)) {
            Some(&(rw, seq)) if rw == w => seq,
            _ => {
                self.seq += 1;
                self.requested.insert((thumb, page), (w, self.seq));
                self.seq
            }
        };
        jobs.push(Job { thumb, page, w, h, seq, rev });
    }

    fn ask_data(&mut self, page: usize) {
        let rev = self.rev();
        if self.data.contains_key(&page) || self.data_asked.get(&page) == Some(&rev) {
            return;
        }
        self.data_asked.insert(page, rev);
        let _ = self.link.tx.send(Cmd::PageData { page, rev });
    }

    // ------------------------------------------------------------------ UI: top bar

    fn toolbar(&mut self, ui: &mut Ui) {
        let n = self.pages();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if toggle(ui, "Pages", self.sidebar).on_hover_text("Page thumbnails").clicked() {
                self.sidebar = !self.sidebar;
                self.recent.sidebar = self.sidebar;
            }
            if ui.button("Open").on_hover_text("Open a PDF (Ctrl+O)").clicked() {
                self.pick();
            }
            sep(ui);
            // Page number: type one and press Enter.
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.page_box)
                    .desired_width(38.0)
                    .align(Align2::CENTER_CENTER)
                    .font(egui::TextStyle::Body),
            );
            if self.page_box_focus {
                r.request_focus();
                self.page_box_focus = false;
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                if let Ok(p) = self.page_box.trim().parse::<usize>() {
                    self.jump(p.max(1) - 1);
                }
            }
            if !r.has_focus() {
                self.page_box = format!("{}", self.current + 1);
            }
            ui.label(egui::RichText::new(format!("of {n}")).color(DIM));
            sep(ui);
            if ui.button("−").on_hover_text("Zoom out (Ctrl+−)").clicked() {
                self.set_zoom(self.zoom / 1.2);
            }
            let zr = ui.add(egui::Button::new(format!("{:.0}%", self.zoom * 100.0)).min_size(vec2(54.0, 0.0)));
            egui::Popup::menu(&zr).show(|ui| {
                for z in [50, 75, 100, 125, 150, 200, 300, 400] {
                    if ui.button(format!("{z}%")).clicked() {
                        self.set_zoom(z as f32 / 100.0);
                    }
                }
            });
            if ui.button("+").on_hover_text("Zoom in (Ctrl++)").clicked() {
                self.set_zoom(self.zoom * 1.2);
            }
            if toggle(ui, "Fit width", self.fit == Fit::Width).on_hover_text("Ctrl+0").clicked() {
                self.set_fit(Fit::Width);
            }
            if toggle(ui, "Fit page", self.fit == Fit::Page).clicked() {
                self.set_fit(Fit::Page);
            }
            sep(ui);
            for (t, label, tip) in [
                (Tool::Select, "Select", "Select and copy text, fill in form fields"),
                (Tool::Note, "Text", "Click on a page to write on it"),
                (Tool::Draw, "Sign", "Draw a signature or anything else, freehand"),
            ] {
                if toggle(ui, label, self.tool == t).on_hover_text(tip).clicked() {
                    self.tool = t;
                    self.note = None;
                    self.field = None;
                }
            }
            let er = ui.button("Export ▾").on_hover_text("This page or all pages, as PDF, PNG or text, next to the original");
            egui::Popup::menu(&er).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(230.0);
                self.export_menu(ui);
            });
            let pr = ui.button("Page ▾").on_hover_text("Rotate, move or delete this page; add another PDF");
            let cur = self.current;
            egui::Popup::menu(&pr).show(|ui| {
                ui.set_min_width(210.0);
                self.page_menu(ui, cur);
            });

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                self.menu(ui);
                self.search_box(ui);
            });
        });
    }

    fn export_menu(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.export_all, false, format!("This page ({})", self.current + 1));
            ui.selectable_value(&mut self.export_all, true, "All pages");
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            for (fmt, label, tip) in [
                (Format::Pdf, "PDF", "A PDF, with your edits"),
                (Format::Png, "PNG", "A picture at 150 dpi (all pages: a folder of pictures)"),
                (Format::Text, "Text", "The text, as a .txt file"),
            ] {
                let b = egui::Button::new(egui::RichText::new(label).font(bold(13.0))).min_size(vec2(60.0, 28.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    self.export(fmt);
                    ui.close();
                }
            }
        });
        ui.label(egui::RichText::new("Saved next to the original. Nothing is replaced.").size(11.5).color(DIM));
    }

    fn export(&mut self, fmt: Format) {
        let Some(src) = self.path.clone() else { return };
        self.commit_field();
        let scope = if self.export_all { Scope::All } else { Scope::Page(self.current) };
        self.say("Exporting…", false);
        let _ = self.link.tx.send(Cmd::Export { src, scope, fmt });
    }

    fn page_menu(&mut self, ui: &mut Ui, page: usize) {
        let n = self.pages();
        ui.label(egui::RichText::new(format!("Page {}", page + 1)).color(DIM).size(12.0));
        if ui.button("Rotate right").clicked() {
            self.edit(Edit::Rotate { page, quarters: 1 });
        }
        if ui.button("Rotate left").clicked() {
            self.edit(Edit::Rotate { page, quarters: -1 });
        }
        if ui.add_enabled(page > 0, egui::Button::new("Move earlier")).clicked() {
            self.edit(Edit::Move { from: page, to: page - 1 });
            self.jump(page - 1);
        }
        if ui.add_enabled(page + 1 < n, egui::Button::new("Move later")).clicked() {
            self.edit(Edit::Move { from: page, to: page + 1 });
            self.jump(page + 1);
        }
        if ui.add_enabled(n > 1, egui::Button::new(egui::RichText::new("Delete page").color(DANGER))).clicked() {
            self.edit(Edit::Delete { page });
        }
        ui.separator();
        if ui.button("Add pages from another PDF…").clicked() {
            self.pick_merge();
        }
    }

    fn search_box(&mut self, ui: &mut Ui) {
        if !self.search.open {
            if ui.button("Find").on_hover_text("Find text (Ctrl+F)").clicked() {
                self.search.open = true;
                self.search.focus = true;
            }
            return;
        }
        if ui.small_button("✕").on_hover_text("Close (Esc)").clicked() {
            self.search.open = false;
            self.search.hits.clear();
            self.search.cur = None;
            self.search.sent.clear();
            return;
        }
        if ui.small_button("▼").on_hover_text("Next (Enter, F3)").clicked() {
            self.step_hit(1);
        }
        if ui.small_button("▲").on_hover_text("Previous (Shift+Enter, Shift+F3)").clicked() {
            self.step_hit(-1);
        }
        let count = if self.search.sent.is_empty() {
            String::new()
        } else if self.search.hits.is_empty() {
            if self.search.done { "none".into() } else { "…".into() }
        } else {
            let more = if self.search.done { "" } else { "+" };
            match self.search.cur {
                Some(c) => format!("{} of {}{more}", c + 1, self.search.hits.len()),
                None => format!("{}{more}", self.search.hits.len()),
            }
        };
        ui.label(egui::RichText::new(count).size(12.0).color(DIM));
        let r = ui.add(egui::TextEdit::singleline(&mut self.search.query).hint_text("Find").desired_width(170.0));
        if self.search.focus {
            r.request_focus();
            self.search.focus = false;
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            if self.search.query != self.search.sent {
                let q = self.search.query.clone();
                self.start_search(q);
            } else {
                let back = ui.input(|i| i.modifiers.shift);
                self.step_hit(if back { -1 } else { 1 });
            }
            r.request_focus();
        } else if r.changed() && self.search.query.chars().count() >= 2 {
            let q = self.search.query.clone();
            self.start_search(q);
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        let r = ui.button("•••");
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(240.0);
            if ui.button("Open…   Ctrl+O").clicked() {
                self.pick();
            }
            if let Some(p) = self.path.clone() {
                if ui.button("Show in folder").clicked() {
                    reveal(&p);
                }
            }
            ui.separator();
            #[cfg(windows)]
            {
                if ui.button("Register locally (offer as PDF reader)").clicked() {
                    match crate::register::register() {
                        Ok(m) => self.say(m, false),
                        Err(e) => self.say(format!("Register failed: {e}"), true),
                    }
                }
                if ui.button("Unregister").clicked() {
                    match crate::register::unregister() {
                        Ok(m) => self.say(m, false),
                        Err(e) => self.say(format!("Unregister failed: {e}"), true),
                    }
                }
                ui.separator();
            }
            if ui.button("Third-party licences").clicked() {
                let p = std::env::temp_dir().join("NoBSPdf third-party licences.txt");
                let text = format!("{}\n\n{}", include_str!("../THIRD-PARTY.md"), crate::pdfium::LICENSES);
                if std::fs::write(&p, text).is_ok() {
                    let _ = std::process::Command::new("explorer.exe").arg(&p).spawn();
                }
            }
            ui.label(
                egui::RichText::new(format!(
                    "NoBSPdf {}\nCtrl+F find · F3 next · Ctrl+C copy · Ctrl+G go to page\n\
                     Ctrl+wheel or Ctrl+± zoom · Ctrl+0 fit width\nCtrl+Z undo · Ctrl+S save a copy",
                    env!("CARGO_PKG_VERSION")
                ))
                .size(11.5)
                .color(DIM),
            );
        });
    }

    // ------------------------------------------------------------------ UI: thumbnails

    fn sidebar(&mut self, ui: &mut Ui) {
        let Some(info) = &self.info else { return };
        let sizes = info.sizes.clone();
        let mut tops = Vec::with_capacity(sizes.len());
        let mut y = 10.0;
        for &(w, h) in &sizes {
            tops.push(y);
            y += THUMB_W * h / w.max(1.0) + 30.0;
        }
        let total = y;
        let follow = self.scroll_to.is_some() || self.anchor.is_some();
        let mut sa = egui::ScrollArea::vertical().id_salt("thumbs").auto_shrink([false, false]);
        if follow {
            if let Some(&t) = tops.get(self.anchor.map(|a| a.0).unwrap_or(self.current)) {
                sa = sa.vertical_scroll_offset((t - 120.0).max(0.0));
            }
        }
        let mut jobs = Vec::new();
        let mut clicked = None;
        let mut menu_page = None;
        sa.show_viewport(ui, |ui, vp| {
            ui.set_min_size(vec2(ui.available_width(), total));
            let origin = ui.max_rect().min;
            let w = ui.available_width();
            for (i, &(pw, ph)) in sizes.iter().enumerate() {
                let th = THUMB_W * ph / pw.max(1.0);
                let r = Rect::from_min_size(pos2((w - THUMB_W) / 2.0, tops[i]), vec2(THUMB_W, th));
                if r.max.y + 30.0 < vp.min.y - 200.0 || r.min.y > vp.max.y + 200.0 {
                    continue;
                }
                let sr = r.translate(origin.to_vec2());
                let resp = ui.interact(sr.expand2(vec2(8.0, 4.0)), Id::unique(("thumb", i)), Sense::click());
                let p = ui.painter();
                if i == self.current {
                    p.rect_filled(sr.expand(5.0), CornerRadius::same(6), ACCENT.gamma_multiply(0.35));
                } else if resp.hovered() {
                    p.rect_filled(sr.expand(5.0), CornerRadius::same(6), SURF2);
                }
                match self.thumbs.get(&i) {
                    Some(t) => {
                        p.image(t.tex.id(), sr, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => {
                        p.rect_filled(sr, CornerRadius::ZERO, Color32::from_gray(235));
                    }
                }
                p.text(
                    pos2(sr.center().x, sr.max.y + 13.0),
                    Align2::CENTER_CENTER,
                    format!("{}", i + 1),
                    FontId::proportional(12.0),
                    if i == self.current { TEXT } else { DIM },
                );
                if r.max.y >= vp.min.y && r.min.y <= vp.max.y {
                    jobs.push((i, vec2(THUMB_W, th)));
                }
                if resp.clicked() {
                    clicked = Some(i);
                }
                resp.context_menu(|ui| {
                    ui.set_min_width(210.0);
                    menu_page = Some(i);
                    self.page_menu(ui, i);
                });
            }
        });
        let _ = menu_page;
        let mut list = std::mem::take(&mut *self.link.want.lock().unwrap());
        list.retain(|j| !j.thumb);
        for (i, s) in jobs {
            self.want(&mut list, true, i, s);
        }
        *self.link.want.lock().unwrap() = list;
        // Let go of thumbnails far from view.
        if self.thumbs.len() > 160 {
            let c = self.current;
            self.thumbs.retain(|&i, _| i.abs_diff(c) < 60);
            self.requested.retain(|&(t, i), _| !t || i.abs_diff(c) < 60);
        }
        if let Some(i) = clicked {
            self.jump(i);
        }
    }

    // ------------------------------------------------------------------ UI: pages

    fn pages_view(&mut self, ui: &mut Ui) {
        let Some(info) = self.info.clone() else { return };
        let avail = ui.available_size();
        self.view = avail;
        if self.fit != Fit::Manual {
            let z = self.fit_zoom(avail);
            if (z - self.zoom).abs() > 0.001 {
                if self.anchor.is_none() {
                    self.keep_place();
                }
                self.zoom = z;
            }
        }
        // Ctrl+wheel zooms the pages (not the window).
        let zd = ui.input(|i| i.zoom_delta());
        if zd != 1.0 && ui.rect_contains_pointer(ui.max_rect()) {
            self.set_zoom(self.zoom * zd);
        }
        let lay = Lay::new(&info.sizes, self.zoom, avail.x);
        let mut target = None;
        if let Some((page, f)) = self.anchor.take() {
            if page < lay.tops.len() {
                let y = lay.tops[page] + f * lay.sizes[page].y;
                target = Some(if self.scroll_to.take().is_some() { y - avail.y / 3.0 } else { y - PAD / 2.0 });
            }
        } else if let Some(y) = self.scroll_to.take() {
            if y.is_finite() {
                target = Some(y);
            }
        }
        let mut sa = egui::ScrollArea::both()
            .id_salt("pages")
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR | egui::scroll_area::ScrollSource::MOUSE_WHEEL);
        if let Some(y) = target {
            sa = sa.vertical_scroll_offset(y.clamp(0.0, (lay.height - avail.y).max(0.0)));
        }
        let out = sa.show_viewport(ui, |ui, vp| {
            ui.set_min_size(vec2(lay.width, lay.height));
            let origin = ui.max_rect().min.to_vec2();
            let resp = ui.interact(ui.clip_rect(), Id::unique("pages-input"), Sense::click_and_drag());
            let first = lay.at(vp.min.y);
            let last = lay.at(vp.max.y);
            self.current = lay.at(vp.min.y + vp.height() / 3.0);
            let mut jobs = Vec::new();
            let order: Vec<usize> = {
                let mut v: Vec<usize> = (first..=last).collect();
                v.sort_by_key(|&i| i.abs_diff(self.current));
                v.extend([first.checked_sub(1), Some(last + 1)].into_iter().flatten().filter(|&i| i < lay.tops.len()));
                v
            };
            for &i in &order {
                if i < lay.tops.len() {
                    jobs.push((i, lay.sizes[i]));
                }
            }
            for i in first..=last.min(lay.tops.len() - 1) {
                let r = lay.rect(i).translate(origin);
                self.ask_data(i);
                self.paint_page(ui, i, r);
            }
            self.page_input(ui, &resp, &lay, origin);
            (jobs, first, last)
        });
        self.offset = out.state.clamped_offset();
        let (jobs, first, last) = out.inner;
        let mut list: Vec<Job> = std::mem::take(&mut *self.link.want.lock().unwrap());
        let thumbs: Vec<Job> = list.drain(..).filter(|j| j.thumb).collect();
        for (i, s) in jobs {
            self.want(&mut list, false, i, s);
        }
        list.extend(thumbs);
        let changed = !list.is_empty();
        *self.link.want.lock().unwrap() = list;
        if changed {
            let _ = self.link.tx.send(Cmd::Wake);
        }
        // Let go of pages far from view.
        let (lo, hi) = (first.saturating_sub(4), last + 4);
        self.tex.retain(|&i, _| i >= lo && i <= hi);
        self.requested.retain(|&(t, i), _| t || (i >= lo && i <= hi));
    }

    fn paint_page(&mut self, ui: &mut Ui, i: usize, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r.translate(vec2(0.0, 2.0)).expand(1.0), CornerRadius::same(2), Color32::from_black_alpha(90));
        match self.tex.get(&i) {
            Some(t) => {
                p.image(t.tex.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.rect_filled(r, CornerRadius::ZERO, Color32::WHITE);
                if let Some(t) = self.thumbs.get(&i) {
                    p.image(t.tex.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
        }
        let at = |q: [f32; 4]| Rect::from_min_max(pos2(r.min.x + q[0] * r.width(), r.min.y + q[1] * r.height()), pos2(r.min.x + q[2] * r.width(), r.min.y + q[3] * r.height()));
        // Search hits.
        for (k, h) in self.search.hits.iter().enumerate() {
            if h.page == i {
                let col = if Some(k) == self.search.cur { HIT_NOW } else { HIT };
                for q in &h.rects {
                    p.rect_filled(at(*q).expand(1.0), CornerRadius::same(2), col);
                }
            }
        }
        // Form fields you can fill in.
        if let Some(d) = self.data.get(&i) {
            let hover = ui.ctx().pointer_hover_pos();
            for f in &d.fields {
                if f.read_only || f.kind == FieldKind::Other {
                    continue;
                }
                let fr = at(f.r);
                let over = hover.map(|h| fr.contains(h)).unwrap_or(false) && self.tool == Tool::Select;
                p.rect_filled(fr, CornerRadius::same(1), ACCENT.gamma_multiply(if over { 0.22 } else { 0.10 }));
                if over {
                    p.rect_stroke(fr, CornerRadius::same(1), Stroke::new(1.0, ACCENT), StrokeKind::Outside);
                }
            }
            // Selected text.
            if let Some((sp, a, b)) = self.sel {
                if sp == i {
                    let (a, b) = (a.min(b), a.max(b));
                    for c in d.chars.iter().skip(a).take(b + 1 - a) {
                        if c.r[2] > c.r[0] {
                            p.rect_filled(at(c.r), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(80, 110, 255, 80));
                        }
                    }
                }
            }
        }
        // Ink not yet in the page's picture.
        let w = INK_WIDTH * SCALE * self.zoom;
        let strokes = self.inked.iter().filter(|s| s.0 == i).map(|s| &s.1).chain(self.stroke.iter().filter(|s| s.0 == i).map(|s| &s.1));
        for s in strokes {
            let pts: Vec<Pos2> = s.iter().map(|&(u, v)| pos2(r.min.x + u * r.width(), r.min.y + v * r.height())).collect();
            if pts.len() == 1 {
                p.circle_filled(pts[0], w / 2.0, SIGN);
            } else {
                p.add(egui::Shape::line(pts, Stroke::new(w, SIGN)));
            }
        }
    }

    /// Where the pointer is: (page, u, v, page rect on screen).
    fn locate(lay: &Lay, origin: Vec2, pos: Pos2) -> Option<(usize, f32, f32, Rect)> {
        if lay.tops.is_empty() {
            return None;
        }
        let c = pos - origin;
        let i = lay.at(c.y);
        let r = lay.rect(i).translate(origin);
        let u = (pos.x - r.min.x) / r.width();
        let v = (pos.y - r.min.y) / r.height();
        Some((i, u, v, r))
    }

    fn page_input(&mut self, ui: &mut Ui, resp: &egui::Response, lay: &Lay, origin: Vec2) {
        let hover = resp.hover_pos();
        let press = ui.input(|i| i.pointer.press_origin());
        let on_page = |pos: Pos2| -> Option<(usize, f32, f32, Rect)> {
            let (i, u, v, r) = App::locate(lay, origin, pos)?;
            ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some((i, u, v, r))
        };
        match self.tool {
            Tool::Select => {
                if let Some(h) = hover {
                    if self.panning {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if let Some((i, u, v, r)) = on_page(h) {
                        if self.field_at(i, u, v).is_some() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        } else if self.char_near(i, u, v, r, 2.0).is_some() {
                            ui.ctx().set_cursor_icon(CursorIcon::Text);
                        }
                    }
                }
                if resp.drag_started() {
                    let start = press.and_then(on_page);
                    let near = start.and_then(|(i, u, v, r)| self.char_near(i, u, v, r, 14.0).map(|c| (i, c)));
                    match near {
                        Some((i, c)) => {
                            self.sel = Some((i, c, c));
                            self.selecting = true;
                            // A drag, unlike a click, leaves the search box
                            // focused, and Ctrl+C would go there.
                            ui.memory_mut(|m| {
                                if let Some(id) = m.focused() {
                                    m.surrender_focus(id);
                                }
                            });
                        }
                        None => {
                            self.panning = true;
                            self.sel = None;
                        }
                    }
                }
                if resp.dragged() {
                    if self.selecting {
                        if let (Some((sp, a, _)), Some(h)) = (self.sel, hover.or(ui.ctx().pointer_latest_pos())) {
                            let r = lay.rect(sp).translate(origin);
                            let (u, v) = ((h.x - r.min.x) / r.width(), (h.y - r.min.y) / r.height());
                            if let Some(b) = self.char_near(sp, u, v, r, f32::MAX) {
                                self.sel = Some((sp, a, b));
                            }
                        }
                    } else if self.panning {
                        let d = resp.drag_delta();
                        self.scroll_to = Some(self.offset.y - d.y);
                        ui.scroll_with_delta(vec2(d.x, 0.0));
                    }
                }
                if resp.drag_stopped() {
                    self.selecting = false;
                    self.panning = false;
                }
                if resp.clicked() {
                    self.sel = None;
                    self.commit_field();
                    if let Some((i, u, v, _)) = hover.and_then(on_page) {
                        self.click_field(i, u, v);
                    }
                }
                if resp.secondary_clicked() && self.sel.is_some() {
                    // Right-click on a selection: copy it.
                    self.copy();
                    self.say("Copied", false);
                }
            }
            Tool::Note => {
                if hover.and_then(on_page).is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::Text);
                }
                if resp.clicked() {
                    if let Some((page, u, v, _)) = hover.and_then(on_page) {
                        self.commit_note();
                        self.note = Some(NoteDraft { page, u, v, text: String::new(), size: self.note_size, focus: true });
                    }
                }
            }
            Tool::Draw => {
                if hover.and_then(on_page).is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }
                if resp.drag_started() {
                    if let Some((i, u, v, _)) = press.and_then(on_page) {
                        self.stroke = Some((i, vec![(u, v)]));
                    }
                }
                if resp.dragged() {
                    if let (Some((sp, pts)), Some(h)) = (self.stroke.as_mut(), ui.ctx().pointer_latest_pos()) {
                        let r = lay.rect(*sp).translate(origin);
                        let p = ((h.x - r.min.x) / r.width()).clamp(0.0, 1.0);
                        let q = ((h.y - r.min.y) / r.height()).clamp(0.0, 1.0);
                        let last = *pts.last().unwrap();
                        if ((p - last.0) * r.width()).hypot((q - last.1) * r.height()) >= 1.5 {
                            pts.push((p, q));
                        }
                    }
                }
                if resp.drag_stopped() {
                    if let Some((page, pts)) = self.stroke.take() {
                        self.inked.push((page, pts.clone(), self.rev()));
                        self.edit(Edit::Ink { page, strokes: vec![pts], width: INK_WIDTH });
                    }
                }
                if resp.clicked() {
                    if let Some((page, u, v, _)) = hover.and_then(on_page) {
                        self.inked.push((page, vec![(u, v)], self.rev()));
                        self.edit(Edit::Ink { page, strokes: vec![vec![(u, v)]], width: INK_WIDTH });
                    }
                }
            }
        }
        self.overlays(ui, lay, origin);
    }

    /// The character at or nearest to (u, v), if within `reach` points.
    fn char_near(&self, page: usize, u: f32, v: f32, r: Rect, reach: f32) -> Option<usize> {
        let d = self.data.get(&page)?;
        let (x, y) = (u * r.width(), v * r.height());
        let mut best = None;
        let mut bd = f32::MAX;
        for (k, c) in d.chars.iter().enumerate() {
            if c.r[2] <= c.r[0] {
                continue;
            }
            let (x0, y0, x1, y1) = (c.r[0] * r.width(), c.r[1] * r.height(), c.r[2] * r.width(), c.r[3] * r.height());
            let dx = if x < x0 { x0 - x } else if x > x1 { x - x1 } else { 0.0 };
            let dy = if y < y0 { y0 - y } else if y > y1 { y - y1 } else { 0.0 };
            // Lines matter more than columns when choosing.
            let dist = dx + dy * 3.0;
            if dist < bd {
                bd = dist;
                best = Some(k);
            }
        }
        (bd <= reach).then_some(best).flatten()
    }

    fn field_at(&self, page: usize, u: f32, v: f32) -> Option<usize> {
        let d = self.data.get(&page)?;
        d.fields.iter().position(|f| {
            !f.read_only && f.kind != FieldKind::Other && u >= f.r[0] && u <= f.r[2] && v >= f.r[1] && v <= f.r[3]
        })
    }

    fn click_field(&mut self, page: usize, u: f32, v: f32) {
        let Some(idx) = self.field_at(page, u, v) else { return };
        let f = self.data[&page].fields[idx].clone();
        let (cu, cv) = ((f.r[0] + f.r[2]) / 2.0, (f.r[1] + f.r[3]) / 2.0);
        match f.kind {
            FieldKind::Check | FieldKind::Radio => self.edit(Edit::Toggle { page, u: cu, v: cv }),
            FieldKind::Text { .. } => self.field = Some(FieldEdit { page, idx, text: f.value.clone(), focus: true }),
            FieldKind::Choice => self.choice = Some((page, idx)),
            FieldKind::Other => {}
        }
    }

    fn commit_field(&mut self) {
        let Some(fe) = self.field.take() else { return };
        let Some(f) = self.data.get(&fe.page).and_then(|d| d.fields.get(fe.idx)).cloned() else { return };
        if f.value != fe.text {
            let (u, v) = ((f.r[0] + f.r[2]) / 2.0, (f.r[1] + f.r[3]) / 2.0);
            self.edit(Edit::FieldText { page: fe.page, u, v, text: fe.text });
        }
    }

    fn commit_note(&mut self) {
        let Some(n) = self.note.take() else { return };
        if !n.text.trim().is_empty() {
            self.note_size = n.size;
            self.edit(Edit::Note { page: n.page, u: n.u, v: n.v, text: n.text, size: n.size });
        }
    }

    /// The text field being typed in, the list being chosen from, and the note being written.
    fn overlays(&mut self, ui: &mut Ui, lay: &Lay, origin: Vec2) {
        let zoom = self.zoom;
        if let Some(fe) = &mut self.field {
            let Some(f) = self.data.get(&fe.page).and_then(|d| d.fields.get(fe.idx)).cloned() else { return };
            let pr = lay.rect(fe.page).translate(origin);
            let fr = Rect::from_min_max(
                pos2(pr.min.x + f.r[0] * pr.width(), pr.min.y + f.r[1] * pr.height()),
                pos2(pr.min.x + f.r[2] * pr.width(), pr.min.y + f.r[3] * pr.height()),
            );
            let multiline = matches!(f.kind, FieldKind::Text { multiline: true, .. });
            let password = matches!(f.kind, FieldKind::Text { password: true, .. });
            let size = if multiline { 11.0 * SCALE * zoom } else { (fr.height() * 0.62).clamp(8.0, 40.0) };
            let mut done = None;
            egui::Area::new(Id::unique("field-edit")).fixed_pos(fr.min).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.5, ACCENT)).show(ui, |ui| {
                    ui.set_min_size(fr.size());
                    let te = if multiline { egui::TextEdit::multiline(&mut fe.text) } else { egui::TextEdit::singleline(&mut fe.text) };
                    let r = ui.add_sized(
                        fr.size(),
                        te.font(FontId::proportional(size)).text_color(INK).frame(egui::Frame::NONE).password(password).background_color(Color32::WHITE),
                    );
                    if fe.focus {
                        r.request_focus();
                        fe.focus = false;
                    } else if r.lost_focus() {
                        let esc = ui.input(|i| i.key_pressed(Key::Escape));
                        done = Some(!esc);
                    }
                });
            });
            match done {
                Some(true) => self.commit_field(),
                Some(false) => self.field = None,
                None => {}
            }
        }
        if let Some((page, idx)) = self.choice {
            let Some(f) = self.data.get(&page).and_then(|d| d.fields.get(idx)).cloned() else {
                self.choice = None;
                return;
            };
            let pr = lay.rect(page).translate(origin);
            let at = pos2(pr.min.x + f.r[0] * pr.width(), pr.min.y + f.r[3] * pr.height() + 2.0);
            let (cu, cv) = ((f.r[0] + f.r[2]) / 2.0, (f.r[1] + f.r[3]) / 2.0);
            let mut pick = None;
            let mut close = false;
            let area = egui::Area::new(Id::unique("choice")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(160.0);
                    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for (k, o) in f.options.iter().enumerate() {
                            if ui.selectable_label(*o == f.value, o).clicked() {
                                pick = Some(k);
                            }
                        }
                        if f.options.is_empty() {
                            ui.label(egui::RichText::new("No choices").color(DIM));
                        }
                    });
                });
            });
            if ui.input(|i| i.pointer.any_pressed()) && !area.response.hovered() && !area.response.contains_pointer() {
                close = true;
            }
            if let Some(k) = pick {
                self.choice = None;
                self.edit(Edit::Choose { page, u: cu, v: cv, index: k });
            } else if close {
                self.choice = None;
            }
        }
        if let Some(n) = &mut self.note {
            let pr = lay.rect(n.page).translate(origin);
            let at = pos2(pr.min.x + n.u * pr.width(), pr.min.y + n.v * pr.height());
            let font = FontId::proportional(n.size * SCALE * zoom);
            let mut act = None;
            egui::Area::new(Id::unique("note")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                let r = ui.add(
                    egui::TextEdit::multiline(&mut n.text)
                        .font(font)
                        .text_color(INK)
                        .desired_rows(1)
                        .desired_width((pr.max.x - at.x - 8.0).clamp(120.0, 520.0))
                        .background_color(Color32::from_rgba_unmultiplied(255, 255, 255, 235))
                        .hint_text("Type, then Ctrl+Enter"),
                );
                if n.focus {
                    r.request_focus();
                    n.focus = false;
                }
                if r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)) {
                    act = Some(true);
                }
                egui::Frame::popup(ui.style()).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("Add").color(INK)).fill(ACCENT)).clicked() {
                            act = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            act = Some(false);
                        }
                        ui.separator();
                        if ui.small_button("A−").clicked() {
                            n.size = (n.size - 2.0).max(6.0);
                        }
                        ui.label(egui::RichText::new(format!("{:.0} pt", n.size)).size(12.0).color(DIM));
                        if ui.small_button("A+").clicked() {
                            n.size = (n.size + 2.0).min(72.0);
                        }
                    });
                });
            });
            match act {
                Some(true) => self.commit_note(),
                Some(false) => self.note = None,
                None => {}
            }
        }
    }

    // ------------------------------------------------------------------ UI: bottom bar

    fn has_bar(&self) -> bool {
        self.dirty() || self.ask.is_some() || self.status.as_ref().map(|s| s.at.elapsed() < Duration::from_secs(if s.error { 12 } else { 10 })).unwrap_or(false)
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            match self.ask.take() {
                Some(Ask::Overwrite(dest)) => {
                    ui.label(egui::RichText::new(format!("{} already exists.", names::file_name(&dest))).color(TEXT));
                    if ui.add(egui::Button::new(egui::RichText::new("Overwrite").color(Color32::WHITE)).fill(DANGER.gamma_multiply(0.8))).clicked() {
                        self.save(true, false);
                    } else if ui.button("Keep both").clicked() {
                        self.save(false, true);
                    } else if ui.button("Cancel").clicked() {
                        self.closing = false;
                    } else {
                        self.ask = Some(Ask::Overwrite(dest));
                    }
                    return;
                }
                Some(Ask::Discard(p)) => {
                    ui.label(egui::RichText::new(format!("Open {} and lose your edits?", names::file_name(&p))).color(TEXT));
                    if ui.button("Save a copy first").clicked() {
                        self.save(false, false);
                    } else if ui.add(egui::Button::new(egui::RichText::new("Open, lose edits").color(Color32::WHITE)).fill(DANGER.gamma_multiply(0.8))).clicked() {
                        self.open(p, None);
                    } else if !ui.button("Cancel").clicked() {
                        self.ask = Some(Ask::Discard(p));
                    }
                    return;
                }
                Some(Ask::Close) => {
                    ui.label(egui::RichText::new("Close without saving your edits?").color(TEXT));
                    if ui.add(egui::Button::new(egui::RichText::new("Save a copy and close").color(INK)).fill(ACCENT)).clicked() {
                        self.closing = true;
                        self.save(false, false);
                    } else if ui.add(egui::Button::new(egui::RichText::new("Close, lose edits").color(Color32::WHITE)).fill(DANGER.gamma_multiply(0.8))).clicked() {
                        self.saved_edits = self.info.as_ref().map(|i| i.edits).unwrap_or(0);
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    } else if !ui.button("Cancel").clicked() {
                        self.ask = Some(Ask::Close);
                    }
                    return;
                }
                None => {}
            }
            if self.dirty() {
                let dest = self.path.as_ref().map(|p| names::file_name(&names::edited_name(p))).unwrap_or_default();
                if ui
                    .add(egui::Button::new(egui::RichText::new("Save copy").font(bold(13.5)).color(INK)).fill(ACCENT).min_size(vec2(96.0, 28.0)))
                    .on_hover_text(format!("Saves {dest} next to the original (Ctrl+S). The original is not changed."))
                    .clicked()
                {
                    self.save(false, false);
                }
                let can_undo = self.info.as_ref().map(|i| i.can_undo).unwrap_or(false);
                if ui.add_enabled(can_undo, egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                    self.undo();
                }
                ui.label(egui::RichText::new(format!("Edited · saves as {dest}")).size(12.0).color(DIM));
            }
            if let Some(s) = &self.status {
                if s.at.elapsed() < Duration::from_secs(if s.error { 12 } else { 10 }) {
                    ui.add_space(4.0);
                    let col = if s.error { DANGER } else { OK };
                    let reveal_path = s.reveal.clone();
                    ui.add(egui::Label::new(egui::RichText::new(&s.text).size(12.5).color(col)).truncate());
                    if let Some(p) = reveal_path {
                        if ui.button("Show in folder").clicked() {
                            reveal(&p);
                        }
                    }
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                }
            }
        });
    }

    // ------------------------------------------------------------------ UI: empty and errors

    fn empty(&mut self, ui: &mut Ui) {
        let mark = self
            .mark
            .get_or_insert_with(|| {
                let (px, w, h) = crate::appicon::rgba(true);
                let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                ui.ctx().load_texture("mark", img, egui::TextureOptions::LINEAR)
            })
            .clone();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 140.0).max(10.0));
            ui.add(egui::Image::new(&mark).fit_to_exact_size(vec2(96.0, 96.0)));
            ui.add_space(8.0);
            if let Some(p) = &self.loading {
                ui.label(egui::RichText::new(format!("Opening {}…", names::file_name(p))).font(bold(17.0)).color(TEXT));
                return;
            }
            if let Some((path, pw, wrong)) = &mut self.password {
                let name = names::file_name(path);
                ui.label(egui::RichText::new(format!("{name} needs a password")).font(bold(17.0)).color(TEXT));
                if *wrong {
                    ui.label(egui::RichText::new("That password didn't work").color(DANGER));
                }
                ui.add_space(6.0);
                let r = ui.add(egui::TextEdit::singleline(pw).password(true).desired_width(220.0));
                r.request_focus();
                let go = (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || ui.button("Open").clicked();
                if go {
                    let (p, w) = (path.clone(), pw.clone());
                    self.open(p, Some(w));
                }
                return;
            }
            ui.label(egui::RichText::new("Drop a PDF here").font(bold(17.0)).color(TEXT));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Read it, fill it in, sign it, fix its pages, save a copy").size(12.5).color(DIM));
            if let Some(e) = &self.error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(e).color(DANGER));
            }
            ui.add_space(10.0);
            if ui.add(egui::Button::new("Open a PDF…").min_size(vec2(140.0, 30.0))).clicked() {
                self.pick();
            }
        });
    }

    /// Test hook: NBPDF_SNAPSHOT=<file.png> captures the window once the pages are drawn, then quits.
    fn snapshot(&mut self) {
        let Ok(out) = std::env::var("NBPDF_SNAPSHOT") else { return };
        let frame = self.ctx.cumulative_frame_nr();
        // NBPDF_SNAPSHOT_SETUP picks a state to show: search, edited or saved.
        static SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if self.info.is_some() && frame > 10 && !SET.swap(true, std::sync::atomic::Ordering::Relaxed) {
            match std::env::var("NBPDF_SNAPSHOT_SETUP").unwrap_or_default().as_str() {
                "search" => {
                    self.search.open = true;
                    self.search.query = "lighthouse".into();
                    self.start_search("lighthouse".into());
                }
                "edited" => {
                    // Fills the sample's form (see the smoke test), writes a note and signs.
                    self.edit(Edit::FieldText { page: 0, u: 0.425, v: 0.19, text: "Ada Lovelace".into() });
                    self.edit(Edit::Toggle { page: 0, u: 0.132, v: 0.244 });
                    self.edit(Edit::Note { page: 0, u: 0.118, v: 0.585, text: "Signed:".into(), size: 13.0 });
                    let sig: Vec<(f32, f32)> = (0..80)
                        .map(|k| {
                            let t = k as f32 / 79.0;
                            (0.25 + 0.3 * t, 0.59 + 0.02 * (t * 20.0).sin() * (1.0 - t * 0.6) - 0.01 * t)
                        })
                        .collect();
                    self.edit(Edit::Ink { page: 0, strokes: vec![sig], width: INK_WIDTH });
                }
                "saved" => {
                    if let Some(p) = self.path.clone() {
                        let dest = names::edited_name(&p);
                        self.status = Some(Status { text: format!("Saved {}", names::file_name(&dest)), reveal: Some(dest), error: false, at: Instant::now() });
                    }
                }
                _ => {}
            }
        }
        let ready = self.info.is_some() && self.tex.contains_key(&self.current) && frame > 40 && (self.search.done || !self.search.open);
        static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if (ready || frame > 600) && !TAKEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let c2 = self.ctx.clone();
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Ok(f) = std::fs::File::create(&out) {
                    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.set_depth(png::BitDepth::Eight);
                    if let Ok(mut wr) = enc.write_header() {
                        let _ = wr.write_image_data(&bytes);
                    }
                }
                c2.send_viewport_cmd(egui::ViewportCommand::Close);
                c2.request_repaint();
            })));
        }
        self.ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll();
        self.drops();
        self.keys();
        if root.ctx().input(|i| i.viewport().close_requested()) {
            self.remember_page();
            // The snapshot test hook closes the window itself, edits or not.
            let snapshot = std::env::var_os("NBPDF_SNAPSHOT").is_some();
            if self.dirty() && !self.closing && !snapshot {
                root.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ask = Some(Ask::Close);
            }
        }
        let open = self.info.is_some();
        if open {
            egui::Panel::top("tools")
                .frame(egui::Frame::new().fill(SURF).inner_margin(Margin::symmetric(10, 6)).stroke(Stroke::new(1.0, LINE)))
                .exact_size(44.0)
                .show(root, |ui| self.toolbar(ui));
            if self.has_bar() {
                egui::Panel::bottom("save")
                    .frame(egui::Frame::new().fill(SURF).inner_margin(Margin::symmetric(12, 6)).stroke(Stroke::new(1.0, LINE)))
                    .exact_size(42.0)
                    .show(root, |ui| self.bottom_bar(ui));
            }
            if self.sidebar {
                egui::Panel::left("thumbs")
                    .frame(egui::Frame::new().fill(BG).stroke(Stroke::new(1.0, LINE)))
                    .exact_size(140.0)
                    .resizable(false)
                    .show(root, |ui| self.sidebar(ui));
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(if open { DESK } else { BG }).inner_margin(Margin::ZERO))
            .show(root, |ui| {
                if open {
                    self.pages_view(ui);
                } else {
                    self.empty(ui);
                }
            });
        self.snapshot();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.remember_page();
    }
}

// ------------------------------------------------------------------ widgets

fn toggle(ui: &mut Ui, text: &str, on: bool) -> egui::Response {
    let b = if on {
        egui::Button::new(egui::RichText::new(text).color(INK)).fill(ACCENT)
    } else {
        egui::Button::new(text)
    };
    ui.add(b)
}

fn sep(ui: &mut Ui) {
    ui.add_space(4.0);
    let r = ui.available_rect_before_wrap();
    let x = r.min.x;
    ui.painter().line_segment([pos2(x, r.center().y - 10.0), pos2(x, r.center().y + 10.0)], Stroke::new(1.0, LINE));
    ui.add_space(6.0);
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let ui_font = if cfg!(windows) { std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf").ok() } else { None };
    let ui_bold = if cfg!(windows) { std::fs::read("C:\\Windows\\Fonts\\seguisb.ttf").ok() } else { None };
    if let Some(b) = ui_font {
        fonts.font_data.insert("ui".into(), Arc::new(egui::FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into());
    }
    let mut fam = Vec::new();
    if let Some(b) = ui_bold {
        fonts.font_data.insert("ui-bold".into(), Arc::new(egui::FontData::from_owned(b)));
        fam.push("ui-bold".to_string());
    }
    fam.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("bold".into()), fam);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURF;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURF;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.7);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    let r = CornerRadius::same(8);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.bg_fill = SURF2;
    v.widgets.inactive.weak_bg_fill = SURF2;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.bg_fill = Color32::from_rgb(56, 60, 74);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(56, 60, 74);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.active.corner_radius = r;
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.open.corner_radius = r;
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        // No fade at the scroll edges: it greys the white pages.
        s.spacing.scroll.fade.strength = 0.0;
        use egui::TextStyle as T;
        s.text_styles.insert(T::Body, FontId::proportional(14.0));
        s.text_styles.insert(T::Button, FontId::proportional(13.5));
        s.text_styles.insert(T::Small, FontId::proportional(12.0));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdfium::TChar;
    use egui::{Event, Modifiers, OutputCommand, PointerButton, RawInput};
    use std::sync::mpsc::{Receiver, Sender, channel};

    /// The window without a window: one page reading "Hello", and no PDF thread.
    struct Rig {
        app: App,
        time: f64,
        _ends: (Receiver<Cmd>, Sender<Msg>, Sender<PathBuf>),
    }

    impl Rig {
        fn new() -> Rig {
            let ctx = egui::Context::default();
            setup_style(&ctx);
            let (tx, cmds) = channel();
            let (msgs, rx) = channel();
            let (paths, pipe) = channel();
            let mut app = App::with(ctx, Link { tx, rx, want: Default::default() }, pipe, Recent::default());
            app.info = Some(DocInfo { rev: 0, sizes: vec![(612.0, 792.0)], can_undo: false, edits: 0 });
            let chars = "Hello".chars().enumerate().map(|(i, c)| {
                let x = 0.2 + 0.1 * i as f32;
                TChar { c, r: [x, 0.1, x + 0.1, 0.15] }
            });
            app.data.insert(0, Arc::new(PageData { chars: chars.collect(), fields: vec![] }));
            let mut rig = Rig { app, time: 0.0, _ends: (cmds, msgs, paths) };
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        /// Runs one frame; returns the text it put on the clipboard.
        fn frame(&mut self, events: Vec<Event>) -> Vec<String> {
            self.time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let ctx = self.app.ctx.clone();
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(&mut self.app, ui, &mut frame));
            out.textures_delta.clear();
            let texts = out.platform_output.commands.into_iter().filter_map(|c| match c {
                OutputCommand::CopyText(t) => Some(t),
                _ => None,
            });
            texts.collect()
        }

        /// Drags with the mouse from the first letter to the last.
        fn drag_over_text(&mut self) {
            // The page's place on screen: under the 44-point toolbar.
            let lay = Lay::new(&[(612.0, 792.0)], self.app.zoom, self.app.view.x);
            let r = lay.rect(0).translate(vec2(0.0, 44.0) - self.app.offset);
            let at = |u: f32| pos2(r.min.x + u * r.width(), r.min.y + 0.125 * r.height());
            let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(at(0.22))]);
            self.frame(vec![button(at(0.22), true)]);
            self.frame(vec![Event::PointerMoved(at(0.5))]);
            self.frame(vec![Event::PointerMoved(at(0.68))]);
            self.frame(vec![button(at(0.68), false)]);
            assert_eq!(self.app.sel, Some((0, 0, 4)), "the drag selects the word");
        }

        fn focus_search(&mut self) {
            self.app.search.open = true;
            self.app.search.focus = true;
            self.frame(vec![]);
            self.frame(vec![]);
            assert!(self.app.ctx.text_edit_focused());
        }
    }

    // egui-winit sends Ctrl+C as Event::Copy, with no key event.

    #[test]
    fn copy_event_copies_the_selection() {
        let mut rig = Rig::new();
        rig.drag_over_text();
        assert_eq!(rig.frame(vec![Event::Copy]), ["Hello"]);
    }

    #[test]
    fn copy_event_belongs_to_a_focused_text_box() {
        let mut rig = Rig::new();
        rig.drag_over_text();
        rig.focus_search();
        assert!(rig.frame(vec![Event::Copy]).is_empty());
    }

    #[test]
    fn selecting_text_takes_the_keyboard_from_the_search_box() {
        let mut rig = Rig::new();
        rig.focus_search();
        rig.drag_over_text();
        assert_eq!(rig.frame(vec![Event::Copy]), ["Hello"]);
    }
}
