//! PDFium, through its C API. nbpdf.exe carries pdfium.dll inside it (see
//! build.rs); the first run unpacks it to %LOCALAPPDATA%\NoBSPdf\pdfium and
//! loads it from there. PDFium is not thread-safe: the app calls it from one
//! thread only (doc.rs), and the tests take [`lock`].

#![allow(non_snake_case, clippy::too_many_arguments)]

use anyhow::{Context, Result, anyhow, bail};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use std::path::PathBuf;
#[cfg(test)]
use std::sync::{Mutex, MutexGuard};
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/pdfium_meta.rs"));
static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pdfium.dll.deflate"));
/// The licences of PDFium and what it is built from, shipped inside the exe.
pub static LICENSES: &str = include_str!(concat!(env!("OUT_DIR"), "/pdfium-licenses.txt"));

type H = *mut c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RectF {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

#[repr(C)]
#[derive(Default)]
struct SizeF {
    width: f32,
    height: f32,
}

macro_rules! api {
    ($($name:ident : fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        // A table of entry points; a few are only used by the tests.
        #[allow(dead_code)]
        struct Api {
            _lib: libloading::Library,
            $($name: unsafe extern "C" fn($($a),*) $(-> $r)?,)*
        }
        impl Api {
            unsafe fn load(lib: libloading::Library) -> Result<Api> {
                $(
                    let $name = unsafe {
                        *lib.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>(concat!(stringify!($name), "\0").as_bytes())
                            .map_err(|e| anyhow!("pdfium.dll has no {}: {e}", stringify!($name)))?
                    };
                )*
                Ok(Api { _lib: lib, $($name,)* })
            }
        }
    };
}

api! {
    FPDF_InitLibrary: fn();
    FPDF_GetLastError: fn() -> c_ulong;
    FPDF_CreateNewDocument: fn() -> H;
    FPDF_LoadMemDocument64: fn(*const c_void, usize, *const c_char) -> H;
    FPDF_CloseDocument: fn(H);
    FPDF_GetPageCount: fn(H) -> c_int;
    FPDF_GetPageSizeByIndexF: fn(H, c_int, *mut SizeF) -> c_int;
    FPDF_LoadPage: fn(H, c_int) -> H;
    FPDF_ClosePage: fn(H);
    FPDF_GetPageWidthF: fn(H) -> f32;
    FPDF_GetPageHeightF: fn(H) -> f32;
    FPDF_DeviceToPage: fn(H, c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut f64, *mut f64) -> c_int;
    FPDF_RenderPageBitmap: fn(H, H, c_int, c_int, c_int, c_int, c_int, c_int);
    FPDF_FFLDraw: fn(H, H, H, c_int, c_int, c_int, c_int, c_int, c_int);
    FPDFBitmap_CreateEx: fn(c_int, c_int, c_int, *mut c_void, c_int) -> H;
    FPDFBitmap_FillRect: fn(H, c_int, c_int, c_int, c_int, c_ulong) -> c_int;
    FPDFBitmap_GetBuffer: fn(H) -> *mut u8;
    FPDFBitmap_GetStride: fn(H) -> c_int;
    FPDFBitmap_Destroy: fn(H);
    FPDFText_LoadPage: fn(H) -> H;
    FPDFText_ClosePage: fn(H);
    FPDFText_CountChars: fn(H) -> c_int;
    FPDFText_GetUnicode: fn(H, c_int) -> c_uint;
    FPDFText_GetLooseCharBox: fn(H, c_int, *mut RectF) -> c_int;
    FPDFDOC_InitFormFillEnvironment: fn(H, *mut c_void) -> H;
    FPDFDOC_ExitFormFillEnvironment: fn(H);
    FORM_OnAfterLoadPage: fn(H, H);
    FORM_OnBeforeClosePage: fn(H, H);
    FORM_OnLButtonDown: fn(H, H, c_int, f64, f64) -> c_int;
    FORM_OnLButtonUp: fn(H, H, c_int, f64, f64) -> c_int;
    FORM_SelectAllText: fn(H, H) -> c_int;
    FORM_ReplaceSelection: fn(H, H, *const u16);
    FORM_SetIndexSelected: fn(H, H, c_int, c_int) -> c_int;
    FORM_ForceToKillFocus: fn(H) -> c_int;
    FPDFPage_GetAnnotCount: fn(H) -> c_int;
    FPDFPage_GetAnnot: fn(H, c_int) -> H;
    FPDFPage_CloseAnnot: fn(H);
    FPDFAnnot_GetSubtype: fn(H) -> c_int;
    FPDFAnnot_GetRect: fn(H, *mut RectF) -> c_int;
    FPDFAnnot_GetFormFieldType: fn(H, H) -> c_int;
    FPDFAnnot_GetFormFieldFlags: fn(H, H) -> c_int;
    FPDFAnnot_GetFormFieldValue: fn(H, H, *mut u16, c_ulong) -> c_ulong;
    FPDFAnnot_GetOptionCount: fn(H, H) -> c_int;
    FPDFAnnot_GetOptionLabel: fn(H, H, c_int, *mut u16, c_ulong) -> c_ulong;
    FPDFPage_GetRotation: fn(H) -> c_int;
    FPDFPage_SetRotation: fn(H, c_int);
    FPDFPage_Delete: fn(H, c_int);
    FPDFPage_New: fn(H, c_int, f64, f64) -> H;
    FPDF_MovePages: fn(H, *const c_int, c_ulong, c_int) -> c_int;
    FPDF_ImportPages: fn(H, H, *const c_char, c_int) -> c_int;
    FPDF_SaveAsCopy: fn(H, *mut FileWrite, c_ulong) -> c_int;
    FPDFPageObj_NewTextObj: fn(H, *const c_char, f32) -> H;
    FPDFPageObj_CreateTextObj: fn(H, H, f32) -> H;
    FPDFText_LoadFont: fn(H, *const u8, u32, c_int, c_int) -> H;
    FPDFFont_Close: fn(H);
    FPDFText_SetText: fn(H, *const u16) -> c_int;
    FPDFPageObj_Transform: fn(H, f64, f64, f64, f64, f64, f64);
    FPDFPageObj_SetFillColor: fn(H, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_SetStrokeColor: fn(H, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_SetStrokeWidth: fn(H, f32) -> c_int;
    FPDFPageObj_SetLineJoin: fn(H, c_int) -> c_int;
    FPDFPageObj_SetLineCap: fn(H, c_int) -> c_int;
    FPDFPageObj_CreateNewPath: fn(f32, f32) -> H;
    FPDFPath_LineTo: fn(H, f32, f32) -> c_int;
    FPDFPath_SetDrawMode: fn(H, c_int, c_int) -> c_int;
    FPDFPage_InsertObject: fn(H, H);
    FPDFPage_GenerateContent: fn(H) -> c_int;
}

const FPDF_ANNOT: c_int = 0x01;
const FPDF_REVERSE_BYTE_ORDER: c_int = 0x10;
const FPDF_NO_INCREMENTAL: c_ulong = 1 << 1;
const FPDF_ERR_PASSWORD: c_ulong = 4;
const FPDF_ANNOT_WIDGET: c_int = 20;
const FPDF_FONT_TRUETYPE: c_int = 2;

static API: OnceLock<Result<Api, String>> = OnceLock::new();
#[cfg(test)]
static LOCK: Mutex<()> = Mutex::new(());

/// Serializes PDFium calls for code that is not on the app's PDF thread (tests).
#[cfg(test)]
pub fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn api() -> Result<&'static Api> {
    API.get_or_init(|| init().map_err(|e| format!("{e:#}"))).as_ref().map_err(|e| anyhow!("{e}"))
}

/// Loads PDFium now, so a problem shows up before the first file.
pub fn ensure() -> Result<()> {
    api().map(|_| ())
}

fn init() -> Result<Api> {
    let path = unpack()?;
    let lib = unsafe { libloading::Library::new(&path) }.with_context(|| format!("loading {}", path.display()))?;
    let api = unsafe { Api::load(lib)? };
    unsafe { (api.FPDF_InitLibrary)() };
    Ok(api)
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("NoBSPdf").join("pdfium")
}

/// The unpacked pdfium.dll for this build, written on first use.
fn unpack() -> Result<PathBuf> {
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let dir = cache_dir().join(format!("{PDFIUM_BUILD}-{arch}-{PDFIUM_FNV:016x}"));
    let dll = dir.join("pdfium.dll");
    if let Ok(b) = std::fs::read(&dll) {
        if b.len() == PDFIUM_LEN && fnv(&b) == PDFIUM_FNV {
            return Ok(dll);
        }
    }
    let bytes = miniz_oxide::inflate::decompress_to_vec(PACKED).map_err(|e| anyhow!("unpacking pdfium: {e:?}"))?;
    if bytes.len() != PDFIUM_LEN || fnv(&bytes) != PDFIUM_FNV {
        bail!("the PDFium inside nbpdf.exe is damaged");
    }
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    // Write beside it and rename, so another nbpdf starting at the same moment
    // never loads a half-written file.
    let tmp = dir.join(format!("pdfium.{}.tmp", std::process::id()));
    std::fs::write(&tmp, &bytes).with_context(|| format!("writing {}", tmp.display()))?;
    if std::fs::rename(&tmp, &dll).is_err() {
        let _ = std::fs::remove_file(&tmp);
        // Another instance won the race (and may have the file loaded already).
        let ok = std::fs::read(&dll).map(|b| b.len() == PDFIUM_LEN && fnv(&b) == PDFIUM_FNV).unwrap_or(false);
        if !ok {
            bail!("could not write {}", dll.display());
        }
    }
    Ok(dll)
}

fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a UTF-16 string from a PDFium "ask for the length, then fill" call.
fn read_wide(f: impl Fn(*mut u16, c_ulong) -> c_ulong) -> String {
    let n = f(std::ptr::null_mut(), 0) as usize;
    if n < 2 {
        return String::new();
    }
    let mut buf = vec![0u16; n / 2];
    f(buf.as_mut_ptr(), n as c_ulong);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf16_lossy(&buf)
}

#[repr(C)]
pub struct FileWrite {
    version: c_int,
    write_block: unsafe extern "C" fn(*mut FileWrite, *const c_void, c_ulong) -> c_int,
    out: Vec<u8>,
}

unsafe extern "C" fn write_block(this: *mut FileWrite, data: *const c_void, size: c_ulong) -> c_int {
    unsafe {
        let s = std::slice::from_raw_parts(data as *const u8, size as usize);
        (*this).out.extend_from_slice(s);
    }
    1
}

/// Why a file did not open.
#[derive(Debug)]
pub enum OpenError {
    Password,
    Other(String),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            OpenError::Password => write!(f, "This PDF needs a password"),
            OpenError::Other(s) => write!(f, "{s}"),
        }
    }
}

/// An open document, with PDFium's form-filling turned on.
pub struct Doc {
    doc: H,
    form: H,
    _form_info: Box<[usize; 64]>,
    _data: Vec<u8>,
    font: std::cell::Cell<H>,
}

/// Maps the page as shown (u, v from 0 to 1, left to right and top to bottom,
/// rotation applied) to PDF page space: p = o + u * du + v * dv.
#[derive(Clone, Copy, Debug, Default)]
pub struct Geom {
    pub o: (f64, f64),
    pub du: (f64, f64),
    pub dv: (f64, f64),
}

impl Geom {
    pub fn to_page(&self, u: f32, v: f32) -> (f64, f64) {
        let (u, v) = (u as f64, v as f64);
        (self.o.0 + u * self.du.0 + v * self.dv.0, self.o.1 + u * self.du.1 + v * self.dv.1)
    }
    pub fn to_view(&self, x: f64, y: f64) -> (f32, f32) {
        let (px, py) = (x - self.o.0, y - self.o.1);
        let det = self.du.0 * self.dv.1 - self.du.1 * self.dv.0;
        if det.abs() < 1e-9 {
            return (0.0, 0.0);
        }
        let u = (px * self.dv.1 - py * self.dv.0) / det;
        let v = (self.du.0 * py - self.du.1 * px) / det;
        (u as f32, v as f32)
    }
    /// A page-space rectangle as a view rectangle [u0, v0, u1, v1].
    fn rect_to_view(&self, r: RectF) -> [f32; 4] {
        let pts = [
            self.to_view(r.left as f64, r.top as f64),
            self.to_view(r.right as f64, r.top as f64),
            self.to_view(r.left as f64, r.bottom as f64),
            self.to_view(r.right as f64, r.bottom as f64),
        ];
        let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (u, v) in pts {
            u0 = u0.min(u);
            v0 = v0.min(v);
            u1 = u1.max(u);
            v1 = v1.max(v);
        }
        [u0, v0, u1, v1]
    }
    /// One point of page space as a length along the view axes (u, v).
    fn unit(&self) -> ((f64, f64), (f64, f64)) {
        let lu = (self.du.0.hypot(self.du.1)).max(1e-9);
        let lv = (self.dv.0.hypot(self.dv.1)).max(1e-9);
        ((self.du.0 / lu, self.du.1 / lu), (self.dv.0 / lv, self.dv.1 / lv))
    }
}

/// A character on a page, with its box in view coordinates [u0, v0, u1, v1]
/// (empty for the spaces and line breaks PDFium adds between words and lines).
#[derive(Clone, Debug)]
pub struct TChar {
    pub c: char,
    pub r: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text { multiline: bool, password: bool },
    Check,
    Radio,
    Choice,
    Other,
}

/// A form field's widget on a page.
#[derive(Clone, Debug)]
pub struct Field {
    pub kind: FieldKind,
    pub r: [f32; 4],
    pub value: String,
    pub options: Vec<String>,
    pub read_only: bool,
}

impl Doc {
    pub fn open(data: Vec<u8>, password: Option<&str>) -> Result<Doc, OpenError> {
        let a = api().map_err(|e| OpenError::Other(format!("{e:#}")))?;
        let pw = password.map(|p| std::ffi::CString::new(p).unwrap_or_default());
        let doc = unsafe {
            (a.FPDF_LoadMemDocument64)(
                data.as_ptr() as *const c_void,
                data.len(),
                pw.as_ref().map(|p| p.as_ptr()).unwrap_or(std::ptr::null()),
            )
        };
        if doc.is_null() {
            let e = unsafe { (a.FPDF_GetLastError)() };
            return Err(if e == FPDF_ERR_PASSWORD {
                OpenError::Password
            } else {
                OpenError::Other(
                    match e {
                        2 => "The file wasn't found",
                        3 => "This isn't a PDF, or it is damaged",
                        6 => "This PDF uses a security handler that isn't supported",
                        _ => "This PDF couldn't be opened",
                    }
                    .into(),
                )
            });
        }
        Ok(Doc::wrap(a, doc, data))
    }

    /// A new, empty document (for tests).
    #[cfg(test)]
    pub fn new_empty() -> Result<Doc> {
        let a = api()?;
        let doc = unsafe { (a.FPDF_CreateNewDocument)() };
        if doc.is_null() {
            bail!("could not create a document");
        }
        Ok(Doc::wrap(a, doc, Vec::new()))
    }

    fn wrap(a: &Api, doc: H, data: Vec<u8>) -> Doc {
        // FPDF_FORMFILLINFO, version 1, with no callbacks: PDFium checks each
        // callback for null before it calls it.
        let mut info: Box<[usize; 64]> = Box::new([0; 64]);
        info[0] = 1;
        let form = unsafe { (a.FPDFDOC_InitFormFillEnvironment)(doc, info.as_mut_ptr() as *mut c_void) };
        Doc { doc, form, _form_info: info, _data: data, font: std::cell::Cell::new(std::ptr::null_mut()) }
    }

    fn a(&self) -> &'static Api {
        api().expect("PDFium is loaded while a document is open")
    }

    pub fn page_count(&self) -> usize {
        unsafe { (self.a().FPDF_GetPageCount)(self.doc).max(0) as usize }
    }

    /// The size of a page as shown, in points (rotation applied).
    pub fn page_size(&self, i: usize) -> (f32, f32) {
        let mut s = SizeF::default();
        unsafe { (self.a().FPDF_GetPageSizeByIndexF)(self.doc, i as c_int, &mut s) };
        (s.width.max(1.0), s.height.max(1.0))
    }

    pub fn page(&self, i: usize) -> Result<Page<'_>> {
        let a = self.a();
        if i >= self.page_count() {
            bail!("no page {}", i + 1);
        }
        let p = unsafe { (a.FPDF_LoadPage)(self.doc, i as c_int) };
        if p.is_null() {
            bail!("page {} couldn't be read", i + 1);
        }
        if !self.form.is_null() {
            unsafe { (a.FORM_OnAfterLoadPage)(p, self.form) };
        }
        Ok(Page { doc: self, p })
    }

    /// The whole document as a new PDF file.
    pub fn save(&self) -> Result<Vec<u8>> {
        if !self.form.is_null() {
            unsafe { (self.a().FORM_ForceToKillFocus)(self.form) };
        }
        let mut w = FileWrite { version: 1, write_block, out: Vec::new() };
        let ok = unsafe { (self.a().FPDF_SaveAsCopy)(self.doc, &mut w, FPDF_NO_INCREMENTAL) };
        if ok == 0 {
            bail!("PDFium couldn't write the document");
        }
        Ok(w.out)
    }

    /// Turns page `i` by `quarters` quarter turns clockwise.
    pub fn rotate(&self, i: usize, quarters: i32) -> Result<()> {
        let p = self.page(i)?;
        let a = self.a();
        unsafe {
            let r = (a.FPDFPage_GetRotation)(p.p);
            (a.FPDFPage_SetRotation)(p.p, (r + quarters).rem_euclid(4));
        }
        Ok(())
    }

    pub fn delete(&self, i: usize) -> Result<()> {
        let n = self.page_count();
        if i >= n {
            bail!("no page {}", i + 1);
        }
        if n == 1 {
            bail!("A PDF needs at least one page");
        }
        unsafe { (self.a().FPDFPage_Delete)(self.doc, i as c_int) };
        Ok(())
    }

    /// Moves page `from` so that it ends up at index `to`.
    pub fn move_page(&self, from: usize, to: usize) -> Result<()> {
        let n = self.page_count();
        if from >= n || to >= n {
            bail!("no such page");
        }
        let idx = [from as c_int];
        if unsafe { (self.a().FPDF_MovePages)(self.doc, idx.as_ptr(), 1, to as c_int) } == 0 {
            bail!("PDFium couldn't move the page");
        }
        Ok(())
    }

    /// Adds every page of `other` at the end.
    pub fn append(&self, other: &Doc) -> Result<()> {
        let at = self.page_count() as c_int;
        if unsafe { (self.a().FPDF_ImportPages)(self.doc, other.doc, std::ptr::null(), at) } == 0 {
            bail!("PDFium couldn't copy those pages");
        }
        Ok(())
    }

    /// Adds a blank page at the end (for tests).
    #[cfg(test)]
    pub fn add_blank_page(&self, w: f64, h: f64) -> Result<()> {
        let at = self.page_count() as c_int;
        let p = unsafe { (self.a().FPDFPage_New)(self.doc, at, w, h) };
        if p.is_null() {
            bail!("could not add a page");
        }
        unsafe { (self.a().FPDF_ClosePage)(p) };
        Ok(())
    }

    /// A Unicode font for notes that Helvetica can't show, embedded once per document.
    fn unicode_font(&self) -> Option<H> {
        if !self.font.get().is_null() {
            return Some(self.font.get());
        }
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let data = ["arial.ttf", "segoeui.ttf"]
            .iter()
            .find_map(|f| std::fs::read(PathBuf::from(&windir).join("Fonts").join(f)).ok())?;
        let f = unsafe { (self.a().FPDFText_LoadFont)(self.doc, data.as_ptr(), data.len() as u32, FPDF_FONT_TRUETYPE, 1) };
        if f.is_null() {
            return None;
        }
        self.font.set(f);
        Some(f)
    }
}

impl Drop for Doc {
    fn drop(&mut self) {
        let a = self.a();
        unsafe {
            if !self.font.get().is_null() {
                (a.FPDFFont_Close)(self.font.get());
            }
            if !self.form.is_null() {
                (a.FPDFDOC_ExitFormFillEnvironment)(self.form);
            }
            (a.FPDF_CloseDocument)(self.doc);
        }
    }
}

pub struct Page<'a> {
    doc: &'a Doc,
    p: H,
}

impl Page<'_> {
    fn a(&self) -> &'static Api {
        self.doc.a()
    }

    /// Size as shown, in points.
    pub fn size(&self) -> (f32, f32) {
        unsafe { ((self.a().FPDF_GetPageWidthF)(self.p), (self.a().FPDF_GetPageHeightF)(self.p)) }
    }

    pub fn geom(&self) -> Geom {
        let (w, h) = self.size();
        // A large device so the integer device coordinates lose nothing that matters.
        let (sx, sy) = (((w * 16.0).round() as c_int).max(16), ((h * 16.0).round() as c_int).max(16));
        let pt = |dx: c_int, dy: c_int| {
            let (mut x, mut y) = (0.0, 0.0);
            unsafe { (self.a().FPDF_DeviceToPage)(self.p, 0, 0, sx, sy, 0, dx, dy, &mut x, &mut y) };
            (x, y)
        };
        let o = pt(0, 0);
        let pu = pt(sx, 0);
        let pv = pt(0, sy);
        Geom { o, du: (pu.0 - o.0, pu.1 - o.1), dv: (pv.0 - o.0, pv.1 - o.1) }
    }

    /// Renders the page, with its annotations and form fields, at `w` x `h`
    /// pixels onto white. Returns RGBA.
    pub fn render(&self, w: u32, h: u32) -> Result<Vec<u8>> {
        let a = self.a();
        let (w, h) = (w.max(1) as c_int, h.max(1) as c_int);
        unsafe {
            let bmp = (a.FPDFBitmap_CreateEx)(w, h, 4, std::ptr::null_mut(), 0);
            if bmp.is_null() {
                bail!("not enough memory for a {w} x {h} page");
            }
            (a.FPDFBitmap_FillRect)(bmp, 0, 0, w, h, 0xFFFF_FFFF);
            let flags = FPDF_ANNOT | FPDF_REVERSE_BYTE_ORDER;
            (a.FPDF_RenderPageBitmap)(bmp, self.p, 0, 0, w, h, 0, flags);
            if !self.doc.form.is_null() {
                (a.FPDF_FFLDraw)(self.doc.form, bmp, self.p, 0, 0, w, h, 0, flags);
            }
            let stride = (a.FPDFBitmap_GetStride)(bmp) as usize;
            let buf = (a.FPDFBitmap_GetBuffer)(bmp);
            let row = w as usize * 4;
            let mut out = Vec::with_capacity(row * h as usize);
            for y in 0..h as usize {
                out.extend_from_slice(std::slice::from_raw_parts(buf.add(y * stride), row));
            }
            (a.FPDFBitmap_Destroy)(bmp);
            // Pages are opaque; make sure egui sees them that way.
            for px in out.chunks_exact_mut(4) {
                px[3] = 255;
            }
            Ok(out)
        }
    }

    /// Every character on the page, in reading order as PDFium sees it.
    pub fn chars(&self) -> Vec<TChar> {
        let a = self.a();
        let g = self.geom();
        let mut v = Vec::new();
        unsafe {
            let tp = (a.FPDFText_LoadPage)(self.p);
            if tp.is_null() {
                return v;
            }
            let n = (a.FPDFText_CountChars)(tp).max(0);
            v.reserve(n as usize);
            for i in 0..n {
                let c = char::from_u32((a.FPDFText_GetUnicode)(tp, i)).unwrap_or('\u{FFFD}');
                let mut r = RectF::default();
                let has = (a.FPDFText_GetLooseCharBox)(tp, i, &mut r) != 0 && (r.right - r.left).abs() > 0.01;
                let r = if has { g.rect_to_view(r) } else { [0.0; 4] };
                v.push(TChar { c, r });
            }
            (a.FPDFText_ClosePage)(tp);
        }
        v
    }

    /// The form fields on the page.
    pub fn fields(&self) -> Vec<Field> {
        let a = self.a();
        let form = self.doc.form;
        let mut v = Vec::new();
        if form.is_null() {
            return v;
        }
        let g = self.geom();
        unsafe {
            let n = (a.FPDFPage_GetAnnotCount)(self.p);
            for i in 0..n {
                let an = (a.FPDFPage_GetAnnot)(self.p, i);
                if an.is_null() {
                    continue;
                }
                if (a.FPDFAnnot_GetSubtype)(an) == FPDF_ANNOT_WIDGET {
                    let mut r = RectF::default();
                    (a.FPDFAnnot_GetRect)(an, &mut r);
                    let flags = (a.FPDFAnnot_GetFormFieldFlags)(form, an);
                    let kind = match (a.FPDFAnnot_GetFormFieldType)(form, an) {
                        2 => FieldKind::Check,
                        3 => FieldKind::Radio,
                        4 | 5 => FieldKind::Choice,
                        6 => FieldKind::Text { multiline: flags & (1 << 12) != 0, password: flags & (1 << 13) != 0 },
                        _ => FieldKind::Other,
                    };
                    let value = read_wide(|b, l| (a.FPDFAnnot_GetFormFieldValue)(form, an, b, l));
                    let mut options = Vec::new();
                    if kind == FieldKind::Choice {
                        let k = (a.FPDFAnnot_GetOptionCount)(form, an);
                        for j in 0..k.max(0) {
                            options.push(read_wide(|b, l| (a.FPDFAnnot_GetOptionLabel)(form, an, j, b, l)));
                        }
                    }
                    // PDF rectangles may come with top and bottom swapped.
                    let r = RectF { left: r.left, right: r.right, top: r.top.max(r.bottom), bottom: r.top.min(r.bottom) };
                    v.push(Field { kind, r: g.rect_to_view(r), value, options, read_only: flags & 1 != 0 });
                }
                (a.FPDFPage_CloseAnnot)(an);
            }
        }
        v
    }

    fn click(&self, x: f64, y: f64) {
        let a = self.a();
        unsafe {
            (a.FORM_OnLButtonDown)(self.doc.form, self.p, 0, x, y);
            (a.FORM_OnLButtonUp)(self.doc.form, self.p, 0, x, y);
        }
    }

    /// Clicks the field at (u, v): ticks a check box or picks a radio button.
    pub fn toggle_field(&self, u: f32, v: f32) {
        let (x, y) = self.doc_point(u, v);
        self.click(x, y);
        unsafe { (self.a().FORM_ForceToKillFocus)(self.doc.form) };
    }

    /// Types `text` into the text field at (u, v), replacing what was there.
    pub fn set_text_field(&self, u: f32, v: f32, text: &str) {
        let (x, y) = self.doc_point(u, v);
        let a = self.a();
        self.click(x, y);
        let w = wide(text);
        unsafe {
            (a.FORM_SelectAllText)(self.doc.form, self.p);
            (a.FORM_ReplaceSelection)(self.doc.form, self.p, w.as_ptr());
            (a.FORM_ForceToKillFocus)(self.doc.form);
        }
    }

    /// Picks option `index` in the list or combo box at (u, v).
    pub fn choose_field(&self, u: f32, v: f32, index: usize) {
        let (x, y) = self.doc_point(u, v);
        let a = self.a();
        self.click(x, y);
        unsafe {
            (a.FORM_SetIndexSelected)(self.doc.form, self.p, index as c_int, 1);
            (a.FORM_ForceToKillFocus)(self.doc.form);
        }
    }

    fn doc_point(&self, u: f32, v: f32) -> (f64, f64) {
        self.geom().to_page(u, v)
    }

    /// Writes `text` onto the page with its top left at (u, v), upright as the
    /// page is shown, `size` points high.
    pub fn add_text(&self, u: f32, v: f32, text: &str, size: f32, rgb: [u8; 3]) -> Result<()> {
        let a = self.a();
        let g = self.geom();
        let (ux, vx) = g.unit();
        let latin = text.chars().all(|c| (c as u32) < 0x100);
        let font = if latin { None } else { self.doc.unicode_font() };
        let (mut x, mut y) = g.to_page(u, v);
        // From the top of the line down to the baseline.
        x += vx.0 * size as f64 * 0.8;
        y += vx.1 * size as f64 * 0.8;
        for line in text.lines() {
            if !line.trim().is_empty() {
                unsafe {
                    let obj = match font {
                        Some(f) => (a.FPDFPageObj_CreateTextObj)(self.doc.doc, f, size),
                        None => (a.FPDFPageObj_NewTextObj)(self.doc.doc, c"Helvetica".as_ptr(), size),
                    };
                    if obj.is_null() {
                        bail!("PDFium couldn't make a text object");
                    }
                    let w = wide(line);
                    (a.FPDFText_SetText)(obj, w.as_ptr());
                    (a.FPDFPageObj_SetFillColor)(obj, rgb[0] as c_uint, rgb[1] as c_uint, rgb[2] as c_uint, 255);
                    // Baseline along the view's x axis, "up" against the view's y axis.
                    (a.FPDFPageObj_Transform)(obj, ux.0, ux.1, -vx.0, -vx.1, x, y);
                    (a.FPDFPage_InsertObject)(self.p, obj);
                }
            }
            x += vx.0 * size as f64 * 1.25;
            y += vx.1 * size as f64 * 1.25;
        }
        self.commit()
    }

    /// Draws freehand strokes (points in view coordinates) as lines `width` points wide.
    pub fn add_ink(&self, strokes: &[Vec<(f32, f32)>], width: f32, rgb: [u8; 3]) -> Result<()> {
        let a = self.a();
        let g = self.geom();
        for s in strokes {
            let Some(&(u0, v0)) = s.first() else { continue };
            let (x0, y0) = g.to_page(u0, v0);
            unsafe {
                let path = (a.FPDFPageObj_CreateNewPath)(x0 as f32, y0 as f32);
                if path.is_null() {
                    bail!("PDFium couldn't make a path");
                }
                if s.len() == 1 {
                    // A dot.
                    (a.FPDFPath_LineTo)(path, x0 as f32 + 0.1, y0 as f32);
                }
                for &(u, v) in &s[1..] {
                    let (x, y) = g.to_page(u, v);
                    (a.FPDFPath_LineTo)(path, x as f32, y as f32);
                }
                (a.FPDFPath_SetDrawMode)(path, 0, 1);
                (a.FPDFPageObj_SetStrokeColor)(path, rgb[0] as c_uint, rgb[1] as c_uint, rgb[2] as c_uint, 255);
                (a.FPDFPageObj_SetStrokeWidth)(path, width);
                (a.FPDFPageObj_SetLineJoin)(path, 1);
                (a.FPDFPageObj_SetLineCap)(path, 1);
                (a.FPDFPage_InsertObject)(self.p, path);
            }
        }
        self.commit()
    }

    fn commit(&self) -> Result<()> {
        if unsafe { (self.a().FPDFPage_GenerateContent)(self.p) } == 0 {
            bail!("PDFium couldn't write the page");
        }
        Ok(())
    }

    /// The page's /Rotate, in quarter turns.
    #[cfg(test)]
    pub fn rotation(&self) -> i32 {
        unsafe { (self.a().FPDFPage_GetRotation)(self.p) }
    }
}

impl Drop for Page<'_> {
    fn drop(&mut self) {
        let a = self.a();
        unsafe {
            if !self.doc.form.is_null() {
                (a.FORM_OnBeforeClosePage)(self.p, self.doc.form);
            }
            (a.FPDF_ClosePage)(self.p);
        }
    }
}
