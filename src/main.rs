#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NoBSPdf (`nbpdf`): read a PDF, fill it in, sign it, fix its pages, save a copy.

mod app;
mod appicon;
mod doc;
mod names;
mod pdfium;
mod recent;
mod register;
mod reveal;
mod single;
mod titlebar;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first() {
        if first.starts_with("--") || first == "-h" || first == "/?" {
            attach_console();
            std::process::exit(cli(&args));
        }
    }
    let path = args.first().map(PathBuf::from);
    // The snapshot test hook always gets a window of its own.
    let snapshot = std::env::var_os("NBPDF_SNAPSHOT").is_some();
    if let (Some(p), false) = (&path, snapshot) {
        if single::send(p) {
            return; // an open window took it
        }
    }
    if let Err(e) = app::run(path) {
        eprintln!("{e}");
    }
}

fn cli(args: &[String]) -> i32 {
    match args[0].as_str() {
        "--register" => report(register::register()),
        "--unregister" => report(register::unregister()),
        "--licenses" | "--licences" => {
            println!("{}", pdfium::LICENSES);
            0
        }
        "--version" => {
            println!("NoBSPdf {}", env!("CARGO_PKG_VERSION"));
            0
        }
        _ => {
            println!(
                "nbpdf file.pdf                 open\n\
                 nbpdf --register | --unregister\n\
                 nbpdf --licenses               third-party licences (PDFium and its parts)"
            );
            0
        }
    }
}

fn report(r: anyhow::Result<String>) -> i32 {
    match r {
        Ok(m) => {
            println!("{m}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// The release build has no console window; borrow the parent's for CLI output.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
