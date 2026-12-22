![NoBSPdf: Read a PDF. Fill it, sign it, save a copy.](assets/brand/nobs-pdf-banner.png)

# NoBSPdf

**Double-click a PDF. It opens. That's it.**

Read it. Fill in the form. Sign it. Turn a page, drop a page, add a page. Save a
copy and get on with your day. NoBSPdf is a small, free, open source PDF reader
for Windows, with the few edits people actually need and nothing else.

**[Download NoBSPdf for Windows](https://github.com/floatingsidewal/nobspdf/releases/latest)**

It's one file, with nothing to install. Take the `x64` one for Intel and AMD
PCs, or `arm64` for ARM PCs such as Snapdragon laptops. It isn't code-signed
yet, so the first time, SmartScreen asks: click **More info > Run anyway**.
[More about installing](#install).

Like it? [Buy me a coffee](https://buymeacoffee.com/floatingsidewalk). The app
will never ask you to.

## See it

![A form filled in and signed, ready to save a copy](docs/screenshots/edited.png)
*Filled in, signed, ready to save. The bar at the bottom only shows up when there's something to say.*

| | |
|---|---|
| ![Reading a PDF, with page thumbnails on the left](docs/screenshots/reader.png) | ![Find, with the match highlighted on the page](docs/screenshots/find.png) |
| *Reading* | *Finding a word* |
| ![Saved, with a Show in folder button](docs/screenshots/saved.png) | ![Nothing open yet: drop a PDF here](docs/screenshots/empty.png) |
| *Saved, and one click from the folder* | *Nothing open yet* |

## What it does

### Read

- **Sharp pages.** Drawn by PDFium, the PDF engine in Chromium, at your screen's
  real resolution.
- **Scroll and zoom your way**: fit to width, fit to page, or anything from 10%
  to 800%. Drag an empty part of the page to move around.
- **Page thumbnails** down the side, or hidden if you'd rather have the room.
- **Jump to a page** by typing its number.
- **Find text** as you type. Every match is highlighted and counted, and
  capitals don't matter.
- **Select and copy text.**
- **Picks up where you left off**: each file reopens at the page you were on.
- **Opens password-protected PDFs**, if you know the password.
- **One window.** Open another PDF and it shows up in the window you already have.
- **Open it how you like**: double-click, drag and drop, the Open button or the
  command line.

### Fill in and sign

- **Fill in forms**: text boxes, check boxes, radio buttons and drop-down lists.
  The boxes you can fill in are tinted, so you can see what's left.
- **Write anywhere on a page**, form or no form, from 6 to 72 point.
- **Sign it**, or draw anything else, freehand in blue ink.

### Fix the pages

- **Rotate** a page left or right.
- **Move** a page earlier or later.
- **Delete** the pages you don't want.
- **Add another PDF's pages** to the end.
- **Right-click a thumbnail** to do any of that to that page.

### Save without worry

- **Undo**, one step at a time.
- **Save copy** writes `<name> (edited).pdf` next to the original and leaves the
  original alone.
- **It asks before it replaces a file**, and offers to keep both.
- **It asks before you lose edits** by closing the window or opening something else.
- **Show in folder** takes you straight to the file you just saved.

### Export

This page or all of them, edits included, saved next to the original. An export
never replaces a file: if the name is taken, it gets a number, `(1)`, `(2)`...

| Export | This page | All pages |
|---|---|---|
| PDF | `<name> (page 3).pdf` | `<name> (edited).pdf` |
| PNG, at 150 dpi | `<name> (page 3).png` | a folder, `<name> (pages)`, with `page 001.png`... |
| Text | `<name> (page 3).txt` | `<name>.txt`, pages split by a form feed |

That's the whole list.

### What it doesn't do

No accounts. No ads. No upsells. No telemetry. No cloud. No AI. No updater
running in the background. No tray icon. No startup entry. Your PDFs stay on
your PC, and it doesn't change your settings until you ask it to.

## Why I built it

I hate bloatware, and PDF readers are some of the worst. Most of the time I just
want to read the thing, fill in a form, sign it, and maybe turn or drop a page.
What you get instead is accounts, cloud upsells, limits, panels of tools nobody
asked for, ads for the paid version, and a splash screen before the page.

A PDF is a page. Reading one shouldn't come with a sales pitch, and signing one
shouldn't come with a limit.

So I made my own. NoBSPdf is built for me, for my own use, and it does only what
I need. If you want the same thing, you're welcome to it.

## Make it yours

Please do. My code is [MIT licensed](LICENSE), so fork it, change it, rename it,
ship it, or take the one piece you need and build your own thing around it. You
don't have to ask. Just keep the licence notice with it.

Missing a feature I'd never want? Good. Add it to yours. That's the point. It's
a small Rust project with a one-line [build](#build), so it's a friendly place
to start, whether you write the code yourself or have an AI help.

One thing to know: the exe carries other people's work too, PDFium above all, and
those parts keep their own licences. If you pass on a build, pass those along
with it. [THIRD-PARTY.md](THIRD-PARTY.md) has the list.

## Thanks

This little app stands on a lot of other people's work.

Thank you to the [PDFium](https://pdfium.googlesource.com/pdfium/) project, which
does the truly hard part: turning a PDF into a page you can read. Thank you to
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) for building it
for the rest of us, and to [egui](https://github.com/emilk/egui) for the window
it all sits in.

And thank you to [PowerToys](https://github.com/microsoft/PowerToys) and the
generations of small Windows utilities around it. They're great. They showed that
people could make Windows fit the way they work, and they gave the results away.
They blazed this trail, and I'm grateful to everyone who did.

Tools that serve everybody get big, and they carry their years with them. That's
what being useful to so many people for so long looks like. But something has
changed. It's now easy enough to make software that you don't have to bend
yourself around one big tool that suits everyone. You can have a small one that
suits you. NoBSPdf is mine. I hope it nudges you to make yours.

## The No BS family

Same idea, same mark: each one does its job and nothing else.

- **[NoBSPhotos](https://github.com/floatingsidewal/nobsphotos)**: view, edit and
  convert photos.
- **[NoBSVideo](https://github.com/floatingsidewal/nobsvideo)**: double-click a
  video. It plays.
- **[NoBSSounds](https://github.com/floatingsidewal/nobssounds)**: play a sound,
  or convert it in one click.
- **NoBSPdf**: you're here.

---

# The details

## Install

1. Get `nbpdf-<version>-windows-x64.exe` (Intel and AMD PCs) or
   `nbpdf-<version>-windows-arm64.exe` (ARM PCs) from
   [Releases](https://github.com/floatingsidewal/nobspdf/releases/latest).
   `SHA256SUMS.txt` is there too, if you like to check.
2. Run it from anywhere. The first time, SmartScreen asks, because the exe isn't
   code-signed yet: click **More info > Run anyway**.

It isn't on winget yet.

**To make it your PDF reader**, open **••• > Register locally** in the app (or
run `nbpdf --register`), then click **Set default** in the Settings page that
opens. Windows doesn't let apps make themselves the default, which is fine by me.

Registering copies the exe to `%LOCALAPPDATA%\Programs\NoBSPdf` (a previous copy
is kept as `nbpdf.exe.old`). **Unregister** takes NoBSPdf back out of Windows'
list of PDF apps. The copied exe stays in that folder until you delete it.

**What it keeps on your PC:**

- `%LOCALAPPDATA%\NoBSPdf\pdfium\`: PDFium, unpacked from the exe the first time
  it runs.
- `%APPDATA%\NoBSPdf\`: two small text files, with the page you were on in your
  last 500 PDFs and whether the thumbnails are showing.

## Keys

| Key | Does |
|---|---|
| Ctrl+O | Open |
| Ctrl+F | Find |
| Enter or F3, Shift+Enter or Shift+F3 | Next match, previous match |
| Drag, then Ctrl+C or right-click | Select and copy text |
| Ctrl+A | Select the text of this page |
| Ctrl+G | Go to page |
| Ctrl+wheel, Ctrl+plus / minus | Zoom |
| Ctrl+0 | Fit width |
| ↑ / ↓ | Scroll a little |
| Page Up / Page Down, Shift+Space / Space | Scroll a screenful |
| ← / → | Previous / next page, in Fit page |
| Home / End | First / last page |
| Ctrl+Enter | Add the text you're writing |
| Ctrl+Z | Undo |
| Ctrl+S | Save copy |
| Esc | Cancel what you're typing, go back to Select, close Find |

## Command line

```
nbpdf file.pdf                 open
nbpdf --register | --unregister
nbpdf --licenses               third-party licences (PDFium and its parts)
nbpdf --version
```

## Known gaps

- Windows only for now (x64 and ARM64).
- No printing, no clickable links and no outline panel.
- No XFA forms and no JavaScript (PDFium is built without them).
- Text and signatures are written into the page itself, so other apps can't move
  them later. Signing means drawing a signature, not a digital certificate.
- If the PDF you opened is already named `<name> (edited).pdf`, Save copy saves
  to that same file. It asks first, and **Keep both** gives you a new one.
- Undo lasts until you close the file or open another. In very large PDFs, the
  oldest steps are dropped.
- In a password-protected PDF, Undo and exporting a single page as PDF don't work
  yet. Copies you save keep the password.
- Text you add uses Helvetica, or an embedded Arial for other scripts.
- Selecting text works within one page at a time.
- The exe isn't code-signed yet.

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

## Licence

My code is [MIT](LICENSE). PDFium is BSD-3-Clause and is built from a few other
open source libraries; details are in [THIRD-PARTY.md](THIRD-PARTY.md).
