//! Round trips through PDFium: these need the real pdfium.dll (fetch-pdfium.ps1).

use crate::doc::{Edit, Editor};
use crate::pdfium::{self, Doc};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nbpdf-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A PDF with `n` blank pages, `w` x `h` points.
fn sample(dir: &std::path::Path, name: &str, n: usize, w: f64, h: f64) -> PathBuf {
    let d = Doc::new_empty().unwrap();
    for _ in 0..n {
        d.add_blank_page(w, h).unwrap();
    }
    let p = dir.join(name);
    std::fs::write(&p, d.save().unwrap()).unwrap();
    p
}

#[test]
fn open_rotate_save_reopen() {
    let _g = pdfium::lock();
    let dir = scratch("rotate");
    let src = sample(&dir, "letter.pdf", 2, 612.0, 792.0);

    let mut ed = Editor::open(&src, None).unwrap();
    assert_eq!(ed.doc.page_count(), 2);
    assert_eq!(ed.doc.page_size(0), (612.0, 792.0));
    ed.apply(&Edit::Rotate { page: 0, quarters: 1 }).unwrap();
    assert_eq!(ed.doc.page_size(0), (792.0, 612.0), "rotation turns the page as shown");

    let dest = crate::names::edited_name(&src);
    assert_eq!(dest.file_name().unwrap(), "letter (edited).pdf");
    ed.save_to(&dest).unwrap();
    drop(ed);

    let again = Editor::open(&dest, None).unwrap();
    assert_eq!(again.doc.page_count(), 2);
    assert_eq!(again.doc.page(0).unwrap().rotation(), 1);
    assert_eq!(again.doc.page_size(0), (792.0, 612.0));
    assert_eq!(again.doc.page_size(1), (612.0, 792.0));
    // The original is untouched.
    let orig = Editor::open(&src, None).unwrap();
    assert_eq!(orig.doc.page(0).unwrap().rotation(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pages_delete_move_merge_and_undo() {
    let _g = pdfium::lock();
    let dir = scratch("pages");
    let a = sample(&dir, "a.pdf", 3, 300.0, 400.0);
    let b = sample(&dir, "b.pdf", 2, 500.0, 200.0);
    let mut ed = Editor::open(&a, None).unwrap();
    ed.apply(&Edit::Merge { path: b }).unwrap();
    assert_eq!(ed.doc.page_count(), 5);
    assert_eq!(ed.doc.page_size(4), (500.0, 200.0));
    ed.apply(&Edit::Move { from: 4, to: 0 }).unwrap();
    assert_eq!(ed.doc.page_size(0), (500.0, 200.0));
    ed.apply(&Edit::Delete { page: 0 }).unwrap();
    assert_eq!(ed.doc.page_count(), 4);
    assert_eq!(ed.edits, 3);
    ed.undo().unwrap();
    assert_eq!(ed.doc.page_count(), 5);
    ed.undo().unwrap();
    ed.undo().unwrap();
    assert_eq!(ed.doc.page_count(), 3);
    assert_eq!(ed.edits, 0);
    assert!(!ed.can_undo());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn note_and_ink_render_and_survive_a_save() {
    let _g = pdfium::lock();
    let dir = scratch("ink");
    let src = sample(&dir, "blank.pdf", 1, 200.0, 200.0);
    let mut ed = Editor::open(&src, None).unwrap();
    ed.apply(&Edit::Note { page: 0, u: 0.1, v: 0.1, text: "Hello No BS".into(), size: 14.0 }).unwrap();
    ed.apply(&Edit::Ink { page: 0, strokes: vec![vec![(0.1, 0.8), (0.9, 0.8)]], width: 4.0 }).unwrap();
    let dest = dir.join("out.pdf");
    ed.save_to(&dest).unwrap();
    let again = Editor::open(&dest, None).unwrap();
    let page = again.doc.page(0).unwrap();
    let text: String = page.chars().iter().map(|c| c.c).collect();
    assert!(text.contains("Hello No BS"), "note text is real text: {text:?}");
    // The ink line crosses the middle of the page at v = 0.8.
    let px = page.render(200, 200).unwrap();
    let at = |x: usize, y: usize| &px[(y * 200 + x) * 4..(y * 200 + x) * 4 + 3];
    assert!(at(100, 160).iter().all(|&c| c < 200), "ink is drawn: {:?}", at(100, 160));
    assert!(at(100, 100).iter().all(|&c| c > 250), "the rest stays white");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A one-page PDF with a line of text, a text field and a check box.
fn form_pdf() -> Vec<u8> {
    let content = "BT /F1 24 Tf 72 700 Td (Hello from NoBSPdf) Tj ET\nBT /F1 12 Tf 72 636 Td (Name:) Tj ET\n";
    let check = "q 0 g BT /ZaDb 14 Tf 2 3 Td (4) Tj ET Q\n";
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R /ZaDb 8 0 R >> >> >> >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 7 0 R >> >> /Annots [5 0 R 6 0 R] >>".into(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [120 630 400 652] /F 4 /P 3 0 R /DA (/Helv 12 Tf 0 g) /MK << /BG [1 1 1] /BC [0 0 0] >> >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /Rect [72 590 90 608] /F 4 /P 3 0 R /V /Off /AS /Off /DA (/ZaDb 0 Tf 0 g) /MK << /CA (4) /BC [0 0 0] >> /AP << /N << /Yes 9 0 R /Off 10 0 R >> >> >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /ZapfDingbats >>".into(),
        format!("<< /Type /XObject /Subtype /Form /BBox [0 0 18 18] /Resources << /Font << /ZaDb 8 0 R >> >> /Length {} >>\nstream\n{check}endstream", check.len()),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 18 18] /Length 0 >>\nstream\nendstream".into(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    out
}

#[test]
fn fill_a_form_save_and_reopen() {
    let _g = pdfium::lock();
    let dir = scratch("form");
    let src = dir.join("form.pdf");
    std::fs::write(&src, form_pdf()).unwrap();
    let mut ed = Editor::open(&src, None).unwrap();
    let page = ed.doc.page(0).unwrap();
    let text: String = page.chars().iter().map(|c| c.c).collect();
    assert!(text.contains("Hello from NoBSPdf"), "{text:?}");
    let fields = page.fields();
    drop(page);
    assert_eq!(fields.len(), 2);
    let centre = |r: [f32; 4]| ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let (tu, tv) = centre(fields.iter().find(|f| matches!(f.kind, crate::pdfium::FieldKind::Text { .. })).unwrap().r);
    let (cu, cv) = centre(fields.iter().find(|f| f.kind == crate::pdfium::FieldKind::Check).unwrap().r);
    ed.apply(&Edit::FieldText { page: 0, u: tu, v: tv, text: "Ada Lovelace".into() }).unwrap();
    ed.apply(&Edit::Toggle { page: 0, u: cu, v: cv }).unwrap();
    let dest = dir.join("form (edited).pdf");
    ed.save_to(&dest).unwrap();
    drop(ed);

    let again = Editor::open(&dest, None).unwrap();
    let f = again.doc.page(0).unwrap().fields();
    let name = f.iter().find(|f| matches!(f.kind, crate::pdfium::FieldKind::Text { .. })).unwrap();
    assert_eq!(name.value, "Ada Lovelace");
    let agree = f.iter().find(|f| f.kind == crate::pdfium::FieldKind::Check).unwrap();
    assert_eq!(agree.value, "Yes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn search_finds_words_across_case() {
    let _g = pdfium::lock();
    let doc = Doc::open(form_pdf(), None).unwrap();
    let chars = doc.page(0).unwrap().chars();
    let q: Vec<char> = "hello FROM".to_lowercase().chars().collect();
    let hits = crate::doc::find_all(&chars, &q);
    assert_eq!(hits.len(), 1);
    let rects = crate::doc::line_rects(&chars[hits[0]..hits[0] + q.len()]);
    assert_eq!(rects.len(), 1, "one line, one box");
    let r = rects[0];
    assert!(r[0] > 0.1 && r[0] < 0.15 && r[1] > 0.08 && r[3] < 0.15, "{r:?}");
    assert_eq!(crate::doc::text_of(&chars, hits[0], hits[0] + 4), "Hello");
}


/// Exports: three pages of different sizes, with an unsaved rotation of page 2.
fn export_fixture(name: &str) -> (PathBuf, PathBuf, Editor) {
    let dir = scratch(name);
    let d = Doc::new_empty().unwrap();
    for (w, h) in [(612.0, 792.0), (300.0, 400.0), (200.0, 100.0)] {
        d.add_blank_page(w, h).unwrap();
    }
    let src = dir.join("report.pdf");
    std::fs::write(&src, d.save().unwrap()).unwrap();
    drop(d);
    let mut ed = Editor::open(&src, None).unwrap();
    ed.apply(&Edit::Rotate { page: 1, quarters: 1 }).unwrap();
    ed.apply(&Edit::Note { page: 1, u: 0.1, v: 0.1, text: "second page".into(), size: 10.0 }).unwrap();
    (dir, src, ed)
}

#[test]
fn export_pdf_page_and_all() {
    use crate::names::{Format, Scope};
    let _g = pdfium::lock();
    let (dir, src, ed) = export_fixture("export-pdf");
    let one = ed.export(&src, Scope::Page(1), Format::Pdf).unwrap();
    assert_eq!(one, dir.join("report (page 2).pdf"));
    let back = Editor::open(&one, None).unwrap();
    assert_eq!(back.doc.page_count(), 1);
    assert_eq!(back.doc.page_size(0), (400.0, 300.0), "the unsaved rotation is in the export");
    assert!(back.text(0).unwrap().contains("second page"));
    // Never overwrites: a second export gets the next free name.
    assert_eq!(ed.export(&src, Scope::Page(1), Format::Pdf).unwrap(), dir.join("report (page 2) (1).pdf"));
    let all = ed.export(&src, Scope::All, Format::Pdf).unwrap();
    assert_eq!(all, dir.join("report (edited).pdf"));
    let back = Editor::open(&all, None).unwrap();
    assert_eq!(back.doc.page_count(), 3);
    assert_eq!(back.doc.page_size(1), (400.0, 300.0));
    let _ = std::fs::remove_dir_all(&dir);
}

fn png_size(p: &std::path::Path) -> (u32, u32) {
    let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(p).unwrap()));
    let r = d.read_info().unwrap();
    (r.info().width, r.info().height)
}

#[test]
fn export_png_page_and_all() {
    use crate::names::{Format, Scope};
    let _g = pdfium::lock();
    let (dir, src, ed) = export_fixture("export-png");
    let one = ed.export(&src, Scope::Page(0), Format::Png).unwrap();
    assert_eq!(one, dir.join("report (page 1).png"));
    // Letter at 150 dpi.
    assert_eq!(png_size(&one), (1275, 1650));
    let folder = ed.export(&src, Scope::All, Format::Png).unwrap();
    assert_eq!(folder, dir.join("report (pages)"));
    let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    names.sort();
    assert_eq!(names, ["page 001.png", "page 002.png", "page 003.png"]);
    assert_eq!(png_size(&folder.join("page 002.png")), (833, 625), "rotated page is landscape");
    assert_eq!(ed.export(&src, Scope::All, Format::Png).unwrap(), dir.join("report (pages) (1)"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_text_page_and_all() {
    use crate::names::{Format, Scope};
    let _g = pdfium::lock();
    let dir = scratch("export-text");
    let src = dir.join("form.pdf");
    std::fs::write(&src, form_pdf()).unwrap();
    let mut ed = Editor::open(&src, None).unwrap();
    ed.doc.add_blank_page(300.0, 300.0).unwrap();
    ed.apply(&Edit::Note { page: 1, u: 0.1, v: 0.1, text: "Page two note".into(), size: 12.0 }).unwrap();
    let one = ed.export(&src, Scope::Page(0), Format::Text).unwrap();
    assert_eq!(one, dir.join("form (page 1).txt"));
    let t = std::fs::read_to_string(&one).unwrap();
    assert!(t.contains("Hello from NoBSPdf") && !t.contains("Page two"), "{t:?}");
    let all = ed.export(&src, Scope::All, Format::Text).unwrap();
    assert_eq!(all, dir.join("form.txt"));
    let t = std::fs::read_to_string(&all).unwrap();
    let pages: Vec<&str> = t.split("\n\u{c}\n").collect();
    assert_eq!(pages.len(), 2, "{t:?}");
    assert!(pages[0].contains("Hello from NoBSPdf"));
    assert!(pages[1].contains("Page two note"));
    assert_eq!(ed.export(&src, Scope::All, Format::Text).unwrap(), dir.join("form (1).txt"));
    let _ = std::fs::remove_dir_all(&dir);
}
