//! The PDF thread: it owns PDFium and the open document. The window sends it
//! commands and lists the pages it wants drawn; it answers with messages.

use crate::names::{self, Format, Scope};
use crate::pdfium::{self, Doc, Field, OpenError, TChar};
use anyhow::{Result, bail};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};

/// A change to the document. Each one can be undone.
#[derive(Clone, Debug)]
pub enum Edit {
    Rotate { page: usize, quarters: i32 },
    Delete { page: usize },
    Move { from: usize, to: usize },
    Merge { path: PathBuf },
    Toggle { page: usize, u: f32, v: f32 },
    FieldText { page: usize, u: f32, v: f32, text: String },
    Choose { page: usize, u: f32, v: f32, index: usize },
    Note { page: usize, u: f32, v: f32, text: String, size: f32 },
    Ink { page: usize, strokes: Vec<Vec<(f32, f32)>>, width: f32 },
}

/// PNG exports: sharp enough to print or read small type, not huge.
pub const PNG_DPI: f32 = 150.0;

/// Writes a file that must not exist yet, so an export never replaces anything.
fn write_new(p: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(p)?;
    f.write_all(bytes)?;
    Ok(())
}

pub const NOTE_RGB: [u8; 3] = [17, 20, 28];
pub const INK_RGB: [u8; 3] = [24, 44, 120];

/// The open document plus its undo history. Everything here runs on the PDF thread.
pub struct Editor {
    pub doc: Doc,
    undo: Vec<Vec<u8>>,
    undo_bytes: usize,
    /// Edits applied minus edits undone, so the window can tell whether
    /// what it shows differs from what was last saved.
    pub edits: i64,
}

const UNDO_BUDGET: usize = 384 << 20;

impl Editor {
    pub fn open(path: &Path, password: Option<&str>) -> Result<Editor, OpenError> {
        let data = std::fs::read(path).map_err(|e| OpenError::Other(format!("Can't read the file: {e}")))?;
        Ok(Editor { doc: Doc::open(data, password)?, undo: Vec::new(), undo_bytes: 0, edits: 0 })
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn apply(&mut self, e: &Edit) -> Result<()> {
        let before = self.doc.save()?;
        self.apply_inner(e)?;
        self.undo_bytes += before.len();
        self.undo.push(before);
        self.edits += 1;
        while self.undo_bytes > UNDO_BUDGET && self.undo.len() > 1 {
            let old = self.undo.remove(0);
            self.undo_bytes -= old.len();
        }
        Ok(())
    }

    fn apply_inner(&mut self, e: &Edit) -> Result<()> {
        let d = &self.doc;
        match e {
            Edit::Rotate { page, quarters } => d.rotate(*page, *quarters),
            Edit::Delete { page } => d.delete(*page),
            Edit::Move { from, to } => d.move_page(*from, *to),
            Edit::Merge { path } => {
                let data = std::fs::read(path)?;
                let other = match Doc::open(data, None) {
                    Ok(o) => o,
                    Err(OpenError::Password) => bail!("{} needs a password; open it and save a copy first", crate::names::file_name(path)),
                    Err(OpenError::Other(s)) => bail!("{s}"),
                };
                d.append(&other)
            }
            Edit::Toggle { page, u, v } => {
                d.page(*page)?.toggle_field(*u, *v);
                Ok(())
            }
            Edit::FieldText { page, u, v, text } => {
                d.page(*page)?.set_text_field(*u, *v, text);
                Ok(())
            }
            Edit::Choose { page, u, v, index } => {
                d.page(*page)?.choose_field(*u, *v, *index);
                Ok(())
            }
            Edit::Note { page, u, v, text, size } => d.page(*page)?.add_text(*u, *v, text, *size, NOTE_RGB),
            Edit::Ink { page, strokes, width } => d.page(*page)?.add_ink(strokes, *width, INK_RGB),
        }
    }

    pub fn undo(&mut self) -> Result<()> {
        let Some(prev) = self.undo.pop() else { return Ok(()) };
        self.undo_bytes -= prev.len();
        self.doc = Doc::open(prev, None).map_err(|e| anyhow::anyhow!("{e}"))?;
        self.edits -= 1;
        Ok(())
    }

    /// Writes the document to `dest`, through a temporary file so a failed
    /// write never leaves half a PDF behind.
    pub fn save_to(&self, dest: &Path) -> Result<()> {
        let bytes = self.doc.save()?;
        let tmp = dest.with_extension("pdf.nbpdf-tmp");
        std::fs::write(&tmp, &bytes)?;
        if let Err(e) = std::fs::rename(&tmp, dest) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }

    /// Exports what is shown now, edits included, next to `src`. Never
    /// replaces a file: a taken name gets the next free number. Returns
    /// where it wrote (a folder for all pages as PNG).
    pub fn export(&self, src: &Path, scope: Scope, fmt: Format) -> Result<PathBuf> {
        let n = self.doc.page_count();
        if let Scope::Page(i) = scope {
            if i >= n {
                bail!("no page {}", i + 1);
            }
        }
        let base = names::export_name(src, scope, fmt);
        match (scope, fmt) {
            (Scope::All, Format::Pdf) => {
                let dest = names::free_name(&base);
                self.save_to(&dest)?;
                Ok(dest)
            }
            (Scope::Page(i), Format::Pdf) => {
                // A copy of the whole document cut down to one page keeps its
                // form fields and fonts working.
                let copy = Doc::open(self.doc.save()?, None).map_err(|e| anyhow::anyhow!("{e}"))?;
                for k in (0..n).rev() {
                    if k != i {
                        copy.delete(k)?;
                    }
                }
                let dest = names::free_name(&base);
                write_new(&dest, &copy.save()?)?;
                Ok(dest)
            }
            (Scope::Page(i), Format::Png) => {
                let dest = names::free_name(&base);
                write_new(&dest, &self.png(i)?)?;
                Ok(dest)
            }
            (Scope::All, Format::Png) => {
                let dir = names::free_dir(&base);
                std::fs::create_dir(&dir)?;
                for i in 0..n {
                    write_new(&dir.join(names::png_page_name(i, n)), &self.png(i)?)?;
                }
                Ok(dir)
            }
            (Scope::Page(i), Format::Text) => {
                let dest = names::free_name(&base);
                write_new(&dest, self.text(i)?.as_bytes())?;
                Ok(dest)
            }
            (Scope::All, Format::Text) => {
                let mut all = String::new();
                for i in 0..n {
                    if i > 0 {
                        // A form feed between pages, on a line of its own.
                        all.push_str("\n\u{c}\n");
                    }
                    all.push_str(&self.text(i)?);
                }
                let dest = names::free_name(&base);
                write_new(&dest, all.as_bytes())?;
                Ok(dest)
            }
        }
    }

    /// Page `i` as a PNG at [`PNG_DPI`].
    pub fn png(&self, i: usize) -> Result<Vec<u8>> {
        let (w, h) = self.doc.page_size(i);
        let k = PNG_DPI / 72.0;
        let (pw, ph) = (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
        let rgba = self.doc.page(i)?.render(pw, ph)?;
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, pw, ph);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_pixel_dims(Some(png::PixelDimensions {
                xppu: (PNG_DPI / 0.0254).round() as u32,
                yppu: (PNG_DPI / 0.0254).round() as u32,
                unit: png::Unit::Meter,
            }));
            let mut wr = enc.write_header()?;
            wr.write_image_data(&rgba)?;
        }
        Ok(out)
    }

    /// The text of page `i`, with plain newlines.
    pub fn text(&self, i: usize) -> Result<String> {
        let chars = self.doc.page(i)?.chars();
        Ok(if chars.is_empty() { String::new() } else { text_of(&chars, 0, chars.len() - 1) })
    }

    pub fn info(&self, rev: u64) -> DocInfo {
        let n = self.doc.page_count();
        DocInfo { rev, sizes: (0..n).map(|i| self.doc.page_size(i)).collect(), can_undo: self.can_undo(), edits: self.edits }
    }
}

#[derive(Clone, Debug)]
pub struct DocInfo {
    /// Goes up with every change; answers about an older revision are stale.
    pub rev: u64,
    /// Page sizes as shown, in points.
    pub sizes: Vec<(f32, f32)>,
    pub can_undo: bool,
    pub edits: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Job {
    pub thumb: bool,
    pub page: usize,
    pub w: u32,
    pub h: u32,
    pub seq: u64,
    pub rev: u64,
}

pub struct PageData {
    pub chars: Vec<TChar>,
    pub fields: Vec<Field>,
}

pub struct Hit {
    pub page: usize,
    pub rects: Vec<[f32; 4]>,
}

pub enum Cmd {
    Open { path: PathBuf, password: Option<String> },
    PageData { page: usize, rev: u64 },
    Search { id: u64, query: String },
    Edit(Edit),
    Undo,
    Save { dest: PathBuf },
    Export { src: PathBuf, scope: Scope, fmt: Format },
    /// The want list changed.
    Wake,
}

pub enum Msg {
    Opened { path: PathBuf, info: DocInfo },
    OpenFailed { path: PathBuf, error: String, password: bool },
    Rendered { job: Job, rgba: Vec<u8> },
    PageData { rev: u64, page: usize, data: Arc<PageData> },
    Hits { id: u64, hits: Vec<Hit>, done: bool },
    Changed { info: DocInfo },
    Failed(String),
    Saved(Result<PathBuf, String>),
    Exported(Result<PathBuf, String>),
}

struct Search {
    id: u64,
    query: Vec<char>,
    next: usize,
}

struct Worker {
    ed: Option<Editor>,
    rev: u64,
    want: Arc<Mutex<Vec<Job>>>,
    done: HashSet<u64>,
    text: HashMap<usize, Arc<PageData>>,
    search: Option<Search>,
    wake: Box<dyn Fn() + Send>,
    out: Option<Sender<Msg>>,
}

/// The window's end of the PDF thread.
pub struct Link {
    pub tx: Sender<Cmd>,
    pub rx: Receiver<Msg>,
    pub want: Arc<Mutex<Vec<Job>>>,
}

/// Starts the PDF thread. The window puts the pages it wants drawn, most
/// wanted first, in `want`; `wake` asks it to repaint.
pub fn start(wake: impl Fn() + Send + 'static) -> Link {
    let want = Arc::new(Mutex::new(Vec::new()));
    let (mtx, mrx) = channel();
    let (tx, rx) = channel();
    let w = want.clone();
    std::thread::Builder::new()
        .name("pdf".into())
        .spawn(move || {
            let mut wk = Worker::new(w, Box::new(wake));
            wk.out = Some(mtx);
            wk.run(rx)
        })
        .expect("start the PDF thread");
    Link { tx, rx: mrx, want }
}

impl Worker {
    fn new(want: Arc<Mutex<Vec<Job>>>, wake: Box<dyn Fn() + Send>) -> Worker {
        Worker { ed: None, rev: 0, want, done: HashSet::new(), text: HashMap::new(), search: None, wake, out: None }
    }

    fn send(&self, m: Msg) {
        if let Some(o) = &self.out {
            let _ = o.send(m);
            (self.wake)();
        }
    }

    fn run(&mut self, rx: Receiver<Cmd>) {
        if let Err(e) = pdfium::ensure() {
            self.send(Msg::Failed(format!("PDFium didn't load: {e:#}")));
        }
        loop {
            let busy = self.has_job() || self.search.is_some();
            let cmd = if busy {
                match rx.try_recv() {
                    Ok(c) => Some(c),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => return,
                }
            } else {
                match rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => return,
                }
            };
            match cmd {
                Some(c) => self.handle(c),
                None => {
                    if !self.render_one() {
                        self.search_step();
                    }
                }
            }
        }
    }

    fn changed(&mut self) {
        self.rev += 1;
        self.text.clear();
        self.done.clear();
        if let Some(ed) = &self.ed {
            let info = ed.info(self.rev);
            self.send(Msg::Changed { info });
        }
    }

    fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::Open { path, password } => match Editor::open(&path, password.as_deref()) {
                Ok(ed) => {
                    self.ed = Some(ed);
                    self.search = None;
                    self.rev += 1;
                    self.text.clear();
                    self.done.clear();
                    let info = self.ed.as_ref().unwrap().info(self.rev);
                    self.send(Msg::Opened { path, info });
                }
                Err(e) => {
                    let password = matches!(e, OpenError::Password);
                    self.send(Msg::OpenFailed { path, error: e.to_string(), password });
                }
            },
            Cmd::PageData { page, rev } => {
                if rev == self.rev {
                    if let Some(d) = self.page_data(page) {
                        self.send(Msg::PageData { rev, page, data: d });
                    }
                }
            }
            Cmd::Search { id, query } => {
                let q: Vec<char> = query.chars().map(fold).collect();
                self.search = if q.is_empty() || self.ed.is_none() { None } else { Some(Search { id, query: q, next: 0 }) };
                if self.search.is_none() {
                    self.send(Msg::Hits { id, hits: vec![], done: true });
                }
            }
            Cmd::Edit(e) => {
                let Some(ed) = self.ed.as_mut() else { return };
                match ed.apply(&e) {
                    Ok(()) => self.changed(),
                    Err(err) => self.send(Msg::Failed(format!("{err:#}"))),
                }
            }
            Cmd::Undo => {
                let Some(ed) = self.ed.as_mut() else { return };
                match ed.undo() {
                    Ok(()) => self.changed(),
                    Err(err) => self.send(Msg::Failed(format!("Undo failed: {err:#}"))),
                }
            }
            Cmd::Save { dest } => {
                let Some(ed) = self.ed.as_ref() else { return };
                let r = ed.save_to(&dest).map(|_| dest).map_err(|e| format!("{e:#}"));
                self.send(Msg::Saved(r));
            }
            Cmd::Export { src, scope, fmt } => {
                let Some(ed) = self.ed.as_ref() else { return };
                let r = ed.export(&src, scope, fmt).map_err(|e| format!("{e:#}"));
                self.send(Msg::Exported(r));
            }
            Cmd::Wake => {}
        }
    }

    fn page_data(&mut self, page: usize) -> Option<Arc<PageData>> {
        if let Some(d) = self.text.get(&page) {
            return Some(d.clone());
        }
        let ed = self.ed.as_ref()?;
        let p = ed.doc.page(page).ok()?;
        let d = Arc::new(PageData { chars: p.chars(), fields: p.fields() });
        self.text.insert(page, d.clone());
        Some(d)
    }

    fn has_job(&self) -> bool {
        let w = self.want.lock().unwrap();
        w.iter().any(|j| j.rev == self.rev && !self.done.contains(&j.seq))
    }

    /// Draws the most wanted page that isn't drawn yet. False if there was none.
    fn render_one(&mut self) -> bool {
        let job = {
            let w = self.want.lock().unwrap();
            w.iter().find(|j| j.rev == self.rev && !self.done.contains(&j.seq)).copied()
        };
        let Some(job) = job else { return false };
        self.done.insert(job.seq);
        if self.done.len() > 20_000 {
            self.done.clear();
            self.done.insert(job.seq);
        }
        let Some(ed) = self.ed.as_ref() else { return true };
        let r = ed.doc.page(job.page).and_then(|p| p.render(job.w, job.h));
        match r {
            Ok(rgba) => self.send(Msg::Rendered { job, rgba }),
            Err(e) => self.send(Msg::Failed(format!("Page {}: {e:#}", job.page + 1))),
        }
        true
    }

    /// Searches one more page.
    fn search_step(&mut self) {
        let Some(s) = self.search.take() else { return };
        let n = self.ed.as_ref().map(|e| e.doc.page_count()).unwrap_or(0);
        if s.next >= n {
            self.send(Msg::Hits { id: s.id, hits: vec![], done: true });
            return;
        }
        let page = s.next;
        let mut hits = Vec::new();
        if let Some(d) = self.page_data(page) {
            for start in find_all(&d.chars, &s.query) {
                hits.push(Hit { page, rects: line_rects(&d.chars[start..start + s.query.len()]) });
            }
        }
        let done = page + 1 >= n;
        self.send(Msg::Hits { id: s.id, hits, done });
        if !done {
            self.search = Some(Search { next: page + 1, ..s });
        }
    }
}

/// Case-folds for search; PDFium's line breaks count as spaces.
fn fold(c: char) -> char {
    match c {
        '\r' | '\n' | '\t' | '\u{a0}' => ' ',
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201c}' | '\u{201d}' => '"',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Where `q` (already folded) starts in `chars`.
pub fn find_all(chars: &[TChar], q: &[char]) -> Vec<usize> {
    if q.is_empty() || chars.len() < q.len() {
        return vec![];
    }
    let t: Vec<char> = chars.iter().map(|c| fold(c.c)).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= t.len() {
        if t[i..i + q.len()] == *q {
            out.push(i);
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The boxes of a run of characters, merged into one box per line.
pub fn line_rects(chars: &[TChar]) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    for c in chars {
        let r = c.r;
        if r[2] <= r[0] {
            continue;
        }
        if let Some(l) = out.last_mut() {
            let mid = (r[1] + r[3]) / 2.0;
            if mid > l[1] && mid < l[3] {
                l[0] = l[0].min(r[0]);
                l[1] = l[1].min(r[1]);
                l[2] = l[2].max(r[2]);
                l[3] = l[3].max(r[3]);
                continue;
            }
        }
        out.push(r);
    }
    out
}

/// The text of chars[a..=b], with PDFium's CR LF line breaks as plain newlines.
pub fn text_of(chars: &[TChar], a: usize, b: usize) -> String {
    let (a, b) = (a.min(b), a.max(b));
    let s: String = chars.iter().skip(a).take(b + 1 - a).map(|c| c.c).collect();
    s.replace("\r\n", "\n").replace('\r', "\n").replace('\u{2}', "-").replace('\u{fffe}', "")
}
