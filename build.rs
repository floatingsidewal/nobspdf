// Embeds the app icon and version info into nbpdf.exe on Windows, and packs
// PDFium (vendor\pdfium-<arch>\bin\pdfium.dll, from fetch-pdfium.ps1) into the
// exe, deflated, so nbpdf.exe stays one file. src/pdfium.rs unpacks it on first run.
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/nbpdf.ico");
    #[cfg(windows)]
    {
        if std::path::Path::new("assets/nbpdf.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/nbpdf.ico");
            res.set("ProductName", "NoBSPdf");
            res.set("FileDescription", "NoBSPdf");
            if let Err(e) = res.compile() {
                println!("cargo:warning=icon not embedded: {e}");
            }
        }
    }

    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default().as_str() {
        "aarch64" => "arm64",
        _ => "x64",
    };
    let dll = PathBuf::from(format!("vendor/pdfium-{arch}/bin/pdfium.dll"));
    let stamp = PathBuf::from(format!("vendor/pdfium-{arch}/BUILD"));
    println!("cargo:rerun-if-changed={}", dll.display());
    println!("cargo:rerun-if-changed={}", stamp.display());
    let Ok(bytes) = std::fs::read(&dll) else {
        panic!("{} is missing: run `pwsh ./fetch-pdfium.ps1 -Arch {arch}` first", dll.display());
    };
    let build = std::fs::read_to_string(&stamp).unwrap_or_default();
    let tag = build.split_whitespace().next().unwrap_or("unknown").replace('/', "-");
    let packed = miniz_oxide::deflate::compress_to_vec(&bytes, 9);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("pdfium.dll.deflate"), packed).unwrap();
    // The unpacked copy is named after the build and its hash, so a new PDFium
    // never loads an old copy and a damaged copy is noticed.
    std::fs::write(
        out.join("pdfium_meta.rs"),
        format!(
            "pub const PDFIUM_BUILD: &str = {tag:?};\npub const PDFIUM_LEN: usize = {};\npub const PDFIUM_FNV: u64 = {:#x};\n",
            bytes.len(),
            fnv(&bytes)
        ),
    )
    .unwrap();

    // PDFium's licence and those of the libraries built into it, shipped in the exe.
    let lic_dir = PathBuf::from(format!("vendor/pdfium-{arch}/licenses"));
    let mut names: Vec<PathBuf> = std::fs::read_dir(&lic_dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    names.sort();
    let mut text = format!("PDFium {tag}, built by https://github.com/bblanchon/pdfium-binaries\n");
    for p in names {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let body = std::fs::read_to_string(&p).unwrap_or_default();
        text.push_str(&format!("\n\n==================== {name} ====================\n\n{body}"));
    }
    std::fs::write(out.join("pdfium-licenses.txt"), text).unwrap();
}

/// FNV-1a; src/pdfium.rs computes the same over the unpacked file.
fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
