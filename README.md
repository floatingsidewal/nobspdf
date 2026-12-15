![NoBSPdf](assets/brand/nobs-pdf-banner.png)

# NoBSPdf

**Double-click a PDF. It opens. That's it.**

I hate bloatware. PDF readers are some of the worst: accounts, cloud upsells,
AI assistants, "tools" panes, ads for the paid version, and a splash screen
before the page you asked for. Most of the time I just want to read the thing,
fill in a form, sign it, and maybe turn or drop a page.

So I made my own. NoBSPdf is built for me, for my own use, and it does only
what I need. If you want the same thing, you're welcome to it.

## What it does

**Reading**

- **Opens fast and draws sharp**: Chromium's PDF engine (PDFium), drawn at your
  screen's real resolution.
- **Scroll, zoom, fit to width or fit to page**, with page thumbnails and a page
  number you can type into.
- **Find text** (Ctrl+F), and **select and copy** it (drag, then Ctrl+C).
- **Remembers where you were** in each file.
- **Open from anywhere**: the command line, the Open dialog, or drag and drop.
  One window: open another PDF and it shows up in the window you already have.

**Editing** (just the essentials)

- **Fill in forms**: text boxes, check boxes, radio buttons and lists.
- **Write on a page** (Text) and **sign or draw freehand** (Sign).
- **Rotate, move and delete pages**, and **add the pages of another PDF**.
- **Undo** (Ctrl+Z).
- **Save copy** writes `<name> (edited).pdf` next to the original. The original
  is never changed, and it asks before it replaces anything. When it's saved,
  **Show in folder** takes you there.

**Export**

- **This page or all pages**, as **PDF**, **PNG** (150 dpi) or **text**, with
  your edits, next to the original. It never replaces a file: a taken name gets
  a number, `(1)`, `(2)`...

| Export | This page | All pages |
|---|---|---|
| PDF | `<name> (page 3).pdf` | `<name> (edited).pdf` |
| PNG | `<name> (page 3).png` | folder `<name> (pages)` with `page 001.png`... |
| Text | `<name> (page 3).txt` | `<name>.txt`, pages split by a form feed |

That's the whole list.

## What it doesn't do

No accounts. No ads. No telemetry. No cloud. No AI. No updater running in the
background. No tray icon. No startup entry. It doesn't change your settings
until you ask it to.

## Screenshots

![Reading a PDF](docs/screenshots/reader.png)

![Find](docs/screenshots/find.png)

![A form filled in and signed, ready to save a copy](docs/screenshots/edited.png)

![Saved](docs/screenshots/saved.png)

![Nothing open yet](docs/screenshots/empty.png)

## Install

**Windows**: download `nbpdf-<version>-windows-x64.exe` (Intel and AMD PCs) or
`nbpdf-<version>-windows-arm64.exe` (ARM PCs, such as Snapdragon laptops) from
[Releases](https://github.com/floatingsidewal/nobspdf/releases) and run it from
anywhere. It's one file. It isn't code-signed yet, so the first time,
SmartScreen asks: click **More info > Run anyway**. It isn't on winget yet.

To make it your PDF reader, open **••• > Register locally** in the app (or run
`nbpdf --register`), then click **Set default** in the Settings page that opens.
Windows doesn't let apps make themselves the default, which is fine by me.
Registering copies the exe to `%LOCALAPPDATA%\Programs\NoBSPdf` (the previous
copy is kept as `nbpdf.exe.old`). **Unregister** undoes it.

PDFium travels inside the exe. The first time it runs, it unpacks
`pdfium.dll` to `%LOCALAPPDATA%\NoBSPdf\pdfium\` and loads it from there.

## Keys

| Key | Does |
|---|---|
| Ctrl+O | Open |
| Ctrl+F, Enter / F3, Shift+F3 | Find, next, previous |
| Drag, Ctrl+C (or right-click) | Select and copy text |
| Ctrl+A | Select the text of this page |
| Ctrl+G | Go to page |
| Ctrl+wheel, Ctrl+plus / minus | Zoom |
| Ctrl+0 | Fit width |
| Page Up / Page Down, Space, Home / End | Move through the document |
| Ctrl+Z | Undo |
| Ctrl+S | Save copy |
| Esc | Back to Select; close Find |

## Command line

```
nbpdf file.pdf                 open
nbpdf --register | --unregister
nbpdf --licenses               third-party licences (PDFium and its parts)
```

## Build

Needs Rust (MSVC toolchain) and the VS 2022 C++ Build Tools.

```
pwsh ./build.ps1               # dist\nbpdf-x64.exe or dist\nbpdf-arm64.exe, for this PC
pwsh ./build.ps1 -Arch arm64   # cross-build for ARM64 (needs the VS ARM64 build tools)
cargo test --release           # needs vendor\pdfium-<arch> (fetch-pdfium.ps1)
```

`build.ps1` first runs [fetch-pdfium.ps1](fetch-pdfium.ps1), which downloads the
pinned PDFium from its official releases
([bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) and
checks it against the SHA-256 GitHub publishes for it. `build.rs` packs it into
the exe. Releases are built by GitHub Actions; see [RELEASING.md](RELEASING.md).

## Known gaps

- Windows only for now (x64 and ARM64).
- Text and signatures are written into the page itself, so other apps can't
  move them later. Undo works until you save.
- Notes use Helvetica, or an embedded Arial for other scripts.
- Selecting text works within one page at a time.
- No XFA forms and no JavaScript (PDFium is built without them).
- The exe isn't code-signed yet.

## Licence

My code is MIT. PDFium is BSD-3-Clause and is built from a few other open
source libraries; details are in [THIRD-PARTY.md](THIRD-PARTY.md).

Part of the No BS family, with
[NoBSPhotos](https://github.com/floatingsidewal/nobsphotos),
[NoBSVideo](https://github.com/floatingsidewal/nobsvideo) and
[NoBSSounds](https://github.com/floatingsidewal/nobssounds).
