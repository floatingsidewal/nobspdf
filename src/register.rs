//! "Register locally": install a copy of nbpdf and offer it as the PDF reader.
//! Everything is per-user (HKCU); Unregister removes it again.

use anyhow::Result;

#[cfg(windows)]
pub use win::{register, unregister};

#[cfg(not(windows))]
pub fn register() -> Result<String> {
    anyhow::bail!("Registering is supported on Windows")
}
#[cfg(not(windows))]
pub fn unregister() -> Result<String> {
    anyhow::bail!("Registering is supported on Windows")
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::path::PathBuf;
    use winreg::RegKey;
    use winreg::enums::*;

    const PROGID: &str = "NoBSPdf.Document";
    const APP: &str = "NoBSPdf";
    const EXE: &str = "nbpdf.exe";

    fn install_dir() -> Result<PathBuf> {
        Ok(PathBuf::from(std::env::var("LOCALAPPDATA")?).join("Programs").join("NoBSPdf"))
    }

    /// Copies a downloaded nbpdf into the user's Programs folder. A winget copy
    /// is registered where it is, so `winget upgrade` keeps the registered app current.
    fn install() -> Result<PathBuf> {
        let src = std::env::current_exe()?;
        if src.to_string_lossy().to_lowercase().contains("\\winget\\") {
            return Ok(src);
        }
        let dir = install_dir()?;
        std::fs::create_dir_all(&dir)?;
        let exe = dir.join(EXE);
        if std::fs::canonicalize(&src).ok() == std::fs::canonicalize(&exe).ok() {
            return Ok(exe);
        }
        if exe.exists() {
            // A running exe can be renamed but not overwritten.
            let old = dir.join(format!("{EXE}.old"));
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(&exe, &old);
        }
        std::fs::copy(&src, &exe)?;
        Ok(exe)
    }

    pub fn register() -> Result<String> {
        let exe = install()?;
        let ico = exe.with_file_name("nbpdf.ico");
        std::fs::write(&ico, crate::appicon::ICO)?;
        let exe_s = exe.display().to_string();
        let ico_s = ico.display().to_string();
        let open_cmd = format!("\"{exe_s}\" \"%1\"");

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (classes, _) = hkcu.create_subkey("Software\\Classes")?;

        let (pk, _) = classes.create_subkey(PROGID)?;
        pk.set_value("", &"PDF document (NoBSPdf)")?;
        pk.set_value("FriendlyTypeName", &"PDF document")?;
        pk.create_subkey("DefaultIcon")?.0.set_value("", &ico_s)?;
        pk.create_subkey("shell\\open\\command")?.0.set_value("", &open_cmd)?;

        let (app, _) = classes.create_subkey(format!("Applications\\{EXE}"))?;
        app.set_value("FriendlyAppName", &APP)?;
        app.create_subkey("DefaultIcon")?.0.set_value("", &ico_s)?;
        app.create_subkey("shell\\open\\command")?.0.set_value("", &open_cmd)?;
        app.create_subkey("SupportedTypes")?.0.set_value(".pdf", &"")?;

        let (cap, _) = hkcu.create_subkey("Software\\NoBSPdf\\Capabilities")?;
        cap.set_value("ApplicationName", &APP)?;
        cap.set_value("ApplicationDescription", &"A PDF reader with the few edits you need.")?;
        cap.set_value("ApplicationIcon", &ico_s)?;
        cap.create_subkey("FileAssociations")?.0.set_value(".pdf", &PROGID)?;

        classes.create_subkey(".pdf\\OpenWithProgids")?.0.set_value(PROGID, &"")?;
        hkcu.create_subkey("Software\\RegisteredApplications")?
            .0
            .set_value(APP, &"Software\\NoBSPdf\\Capabilities")?;

        notify();
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:defaultapps?registeredAppUser=NoBSPdf")
            .spawn();
        Ok(format!(
            "Installed to {exe_s}. Settings is open: click \"Set default\" there to make NoBSPdf your PDF reader."
        ))
    }

    pub fn unregister() -> Result<String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let classes = hkcu.open_subkey_with_flags("Software\\Classes", KEY_ALL_ACCESS)?;
        for k in [PROGID.to_string(), format!("Applications\\{EXE}")] {
            let _ = classes.delete_subkey_all(k);
        }
        if let Ok(k) = classes.open_subkey_with_flags(".pdf\\OpenWithProgids", KEY_ALL_ACCESS) {
            let _ = k.delete_value(PROGID);
        }
        let _ = hkcu.delete_subkey_all("Software\\NoBSPdf");
        if let Ok(k) = hkcu.open_subkey_with_flags("Software\\RegisteredApplications", KEY_ALL_ACCESS) {
            let _ = k.delete_value(APP);
        }
        notify();
        Ok("NoBSPdf is no longer registered. The installed copy stays in your local Programs folder.".into())
    }

    fn notify() {
        use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}
