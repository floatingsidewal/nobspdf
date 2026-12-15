# Third-party code

NoBSPdf is MIT (see [LICENSE](LICENSE)).

## PDFium (inside nbpdf.exe)

nbpdf.exe carries [PDFium](https://pdfium.googlesource.com/pdfium/), the PDF
engine of Chromium, as a compressed copy of `pdfium.dll`. On first run it is
unpacked to `%LOCALAPPDATA%\NoBSPdf\pdfium\` and loaded from there.

The DLL is the prebuilt release from
[bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)
(`chromium/8206`, PDFium 161.0.8206.0, without V8 or XFA), downloaded by
[fetch-pdfium.ps1](fetch-pdfium.ps1) and checked against the SHA-256 that GitHub
publishes for the release asset. It imports only Windows system DLLs
(KERNEL32, ADVAPI32, GDI32, USER32): no VC++ runtime.

| Component | Licence |
|---|---|
| PDFium | BSD-3-Clause (with Apache-2.0 parts) |
| FreeType | FreeType License (FTL) |
| HarfBuzz | MIT ("Old MIT") |
| ICU | Unicode License v3 |
| libjpeg-turbo | IJG + BSD-3-Clause + zlib |
| OpenJPEG | BSD-2-Clause |
| libpng | libpng License |
| zlib | zlib |
| Little CMS (lcms2) | MIT |
| Abseil | Apache-2.0 |
| AGG 2.3 | AGG License (permissive) |
| Highway | Apache-2.0 / BSD-3-Clause |
| fast_float, simdutf | MIT / Apache-2.0 |
| dragonbox | Apache-2.0 with LLVM exception / Boost |
| LLVM libc parts | Apache-2.0 with LLVM exception |
| pdfium-binaries build scripts | MIT |

The full texts ship inside the exe: `nbpdf --licenses` prints them, and
**••• > Third-party licences** in the app opens them.

## Rust crates (statically linked)

| Component | Used for | Licence |
|---|---|---|
| [egui / eframe](https://github.com/emilk/egui) | The window | MIT / Apache-2.0 |
| [libloading](https://github.com/nagisa/rust_libloading) | Loading pdfium.dll | ISC |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide) | Unpacking pdfium.dll | MIT / Zlib / Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd) | Open dialogs | MIT |
| [png](https://github.com/image-rs/image-png) | The app icon | MIT / Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) / [winreg](https://github.com/gentoo90/winreg-rs) | Windows APIs, registering | MIT / Apache-2.0, MIT |
| [anyhow](https://github.com/dtolnay/anyhow) | Errors | MIT / Apache-2.0 |

The No BS brand art in `assets/brand/` is part of this project (MIT).
