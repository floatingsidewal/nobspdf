//! Remembers the last page read in each file, and the window's few settings,
//! in %APPDATA%\NoBSPdf.

use std::path::{Path, PathBuf};

const KEEP: usize = 500;

fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("NoBSPdf"))
}

fn key(p: &Path) -> String {
    let full = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = full.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_lowercase()
}

#[derive(Default)]
pub struct Recent {
    /// (file, page), most recent first.
    pages: Vec<(String, usize)>,
    pub sidebar: bool,
}

impl Recent {
    pub fn load() -> Recent {
        let mut r = Recent { pages: Vec::new(), sidebar: true };
        let Some(d) = dir() else { return r };
        if let Ok(s) = std::fs::read_to_string(d.join("settings.txt")) {
            for l in s.lines() {
                if let Some(v) = l.strip_prefix("sidebar=") {
                    r.sidebar = v.trim() != "0";
                }
            }
        }
        if let Ok(s) = std::fs::read_to_string(d.join("pages.txt")) {
            for l in s.lines() {
                if let Some((n, p)) = l.split_once('\t') {
                    if let Ok(n) = n.parse() {
                        r.pages.push((p.to_string(), n));
                    }
                }
            }
        }
        r
    }

    pub fn page(&self, p: &Path) -> Option<usize> {
        let k = key(p);
        self.pages.iter().find(|(q, _)| *q == k).map(|(_, n)| *n)
    }

    pub fn set_page(&mut self, p: &Path, page: usize) {
        let k = key(p);
        self.pages.retain(|(q, _)| *q != k);
        self.pages.insert(0, (k, page));
        self.pages.truncate(KEEP);
    }

    pub fn save(&self) {
        let Some(d) = dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("settings.txt"), format!("sidebar={}\n", self.sidebar as u8));
        let body: String = self.pages.iter().map(|(p, n)| format!("{n}\t{p}\n")).collect();
        let _ = std::fs::write(d.join("pages.txt"), body);
    }
}
