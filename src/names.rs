//! File names: where an edited copy goes, and free names.

use std::path::{Path, PathBuf};

const EDITED: &str = " (edited)";

pub fn is_pdf(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false)
}

/// Where "Save copy" writes: `report.pdf` -> `report (edited).pdf`, next to
/// the original. A file that is already an edited copy is saved as itself,
/// which the app only does after asking.
pub fn edited_name(src: &Path) -> PathBuf {
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    if stem.ends_with(EDITED) {
        return src.with_extension("pdf");
    }
    src.with_file_name(format!("{stem}{EDITED}.pdf"))
}

/// `a.pdf` if free, else `a (1).pdf`, `a (2).pdf`...
pub fn free_name(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.to_path_buf();
    }
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("pdf");
    (1..)
        .map(|i| p.with_file_name(format!("{stem} ({i}).{ext}")))
        .find(|c| !c.exists())
        .unwrap()
}

/// A folder name: `a (pages)` if free, else `a (pages) (1)`... (no extension
/// to keep, even when the name has a dot in it).
pub fn free_dir(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.to_path_buf();
    }
    let name = file_name(p);
    (1..).map(|i| p.with_file_name(format!("{name} ({i})"))).find(|c| !c.exists()).unwrap()
}

fn stem(src: &Path) -> &str {
    src.file_stem().and_then(|s| s.to_str()).unwrap_or("document")
}

/// What an export is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// One page, counted from 0.
    Page(usize),
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Png,
    Text,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Png => "png",
            Format::Text => "txt",
        }
    }
}

/// Where an export of `src` goes, before free-name numbering:
/// one page is `<name> (page N).<ext>`; all pages are `<name> (edited).pdf`,
/// a folder `<name> (pages)` of PNGs, or `<name>.txt`.
pub fn export_name(src: &Path, scope: Scope, fmt: Format) -> PathBuf {
    let stem = stem(src);
    match (scope, fmt) {
        (Scope::Page(n), f) => src.with_file_name(format!("{stem} (page {}).{}", n + 1, f.ext())),
        (Scope::All, Format::Pdf) => edited_name(src),
        (Scope::All, Format::Png) => src.with_file_name(format!("{stem} (pages)")),
        (Scope::All, Format::Text) => src.with_file_name(format!("{stem}.txt")),
    }
}

/// `page 001.png` inside the PNG folder; wider numbers past 999 pages.
pub fn png_page_name(i: usize, count: usize) -> String {
    let w = count.to_string().len().max(3);
    format!("page {:0w$}.png", i + 1)
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edited_copy_goes_next_to_the_original() {
        assert_eq!(edited_name(Path::new(r"C:\docs\Tax form.pdf")), Path::new(r"C:\docs\Tax form (edited).pdf"));
        assert_eq!(edited_name(Path::new("a.b.PDF")), Path::new("a.b (edited).pdf"));
        assert_eq!(edited_name(Path::new("noext")), Path::new("noext (edited).pdf"));
    }

    #[test]
    fn an_edited_copy_is_saved_as_itself() {
        let p = Path::new(r"C:\docs\Tax form (edited).pdf");
        assert_eq!(edited_name(p), p);
    }

    #[test]
    fn free_name_counts_up() {
        let dir = std::env::temp_dir().join(format!("nbpdf-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x (edited).pdf");
        assert_eq!(free_name(&p), p);
        std::fs::write(&p, b"1").unwrap();
        assert_eq!(free_name(&p), dir.join("x (edited) (1).pdf"));
        std::fs::write(dir.join("x (edited) (1).pdf"), b"1").unwrap();
        assert_eq!(free_name(&p), dir.join("x (edited) (2).pdf"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_names() {
        let src = Path::new(r"C:\docs\Tax form.pdf");
        let n = |s, f| export_name(src, s, f);
        assert_eq!(n(Scope::Page(2), Format::Pdf), Path::new(r"C:\docs\Tax form (page 3).pdf"));
        assert_eq!(n(Scope::Page(0), Format::Png), Path::new(r"C:\docs\Tax form (page 1).png"));
        assert_eq!(n(Scope::Page(9), Format::Text), Path::new(r"C:\docs\Tax form (page 10).txt"));
        assert_eq!(n(Scope::All, Format::Pdf), Path::new(r"C:\docs\Tax form (edited).pdf"));
        assert_eq!(n(Scope::All, Format::Png), Path::new(r"C:\docs\Tax form (pages)"));
        assert_eq!(n(Scope::All, Format::Text), Path::new(r"C:\docs\Tax form.txt"));
        assert_eq!(png_page_name(0, 12), "page 001.png");
        assert_eq!(png_page_name(41, 1200), "page 0042.png");
    }

    #[test]
    fn free_dir_counts_up_and_keeps_dots() {
        let dir = std::env::temp_dir().join(format!("nbpdf-dirs-{}", std::process::id()));
        let p = dir.join("v1.2 (pages)");
        std::fs::create_dir_all(&p).unwrap();
        assert_eq!(free_dir(&p), dir.join("v1.2 (pages) (1)"));
        assert_eq!(free_dir(&dir.join("other (pages)")), dir.join("other (pages)"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_extension() {
        assert!(is_pdf(Path::new("a.PDF")));
        assert!(!is_pdf(Path::new("a.txt")));
    }
}
