// SPDX-License-Identifier: GPL-3.0-or-later

//! What other programs do for us: the browser, the file manager, the
//! clipboard.

use std::path::Path;

/// Open a page in the browser. Many of the links come from lists other people
/// make: nothing but pages of the web.
pub fn web(url: &str) -> bool {
    let page = url.starts_with("https://") || url.starts_with("http://");
    if !page || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        log::warn!("not a web page: {url:?}");
        return false;
    }
    #[cfg(target_os = "android")]
    return crate::android::open_web(url);
    #[cfg(not(target_os = "android"))]
    open(url.as_ref())
}

/// Show a folder in the file manager.
pub fn folder(path: &Path) -> bool {
    path.is_dir() && !cfg!(target_os = "android") && open(path.as_ref())
}

fn open(what: &std::ffi::OsStr) -> bool {
    // (no shell in between: what it is called with is one argument)
    let (program, first): (&str, &[&str]) = match () {
        _ if cfg!(windows) => ("rundll32", &["url.dll,FileProtocolHandler"]),
        _ if cfg!(target_os = "macos") => ("open", &[]),
        _ => ("xdg-open", &[]),
    };
    let mut c = std::process::Command::new(program);
    c.args(first).arg(what).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    match c.spawn() {
        Ok(mut child) => {
            // somebody has to ask how it ended, or it stays in the list of processes
            _ = std::thread::Builder::new().name("opened".into()).spawn(move || child.wait());
            true
        }
        Err(e) => {
            log::warn!("{program}: {e}");
            false
        }
    }
}

/// The system's clipboard. It is kept: on some systems the text is gone with
/// the program that put it there.
#[cfg(not(target_os = "android"))]
fn clipboard<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
    use std::sync::Mutex;
    static KEPT: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_none() {
        *kept = arboard::Clipboard::new().inspect_err(|e| log::warn!("no clipboard: {e}")).ok();
    }
    f(kept.as_mut()?).inspect_err(|e| log::info!("clipboard: {e}")).ok()
}

/// What this program copied last, where there is no clipboard for us.
static OWN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn copy(text: &str) {
    *OWN.lock().unwrap_or_else(|e| e.into_inner()) = text.to_owned();
    #[cfg(not(target_os = "android"))]
    clipboard(|c| c.set_text(text));
    #[cfg(target_os = "android")]
    if !crate::android::copy(text) {
        log::warn!("no clipboard: the text stays in the game");
    }
}

pub fn paste() -> String {
    #[cfg(not(target_os = "android"))]
    if let Some(t) = clipboard(|c| c.get_text()) {
        return t;
    }
    #[cfg(target_os = "android")]
    if let Some(t) = crate::android::paste() {
        return t;
    }
    OWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_pages_of_the_web() {
        for bad in ["file:///etc/passwd", "calc.exe", "javascript:alert(1)", "https://a.example/ --x", "http://a\n.example", ""] {
            assert!(!super::web(bad), "{bad}");
        }
    }
}
