// SPDX-License-Identifier: GPL-3.0-or-later

//! What Windows keeps about a program that is there for one person: shortcuts in the start menu and
//! on the desktop, and the entry in its list of programs, all without an administrator.

use crate::{FOLDER, Installed, PROGRAM, REMOVE};
use std::io::{Error, Result};
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KF_FLAG_CREATE, SHGetKnownFolderPath, ShellLink};
use windows::core::{GUID, HSTRING, Interface};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\WuselEngine";
const PAGE: &str = "https://github.com/wusel-engine/wusel-engine";

/// Where programs go that are for one person only.
pub fn usual_folder() -> PathBuf {
    let local = known(&FOLDERID_LocalAppData).or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
    local.unwrap_or_default().join("Programs").join(FOLDER)
}

/// (people move their desktop to another disk, or into a cloud's folder)
fn known(folder: &GUID) -> Option<PathBuf> {
    // SAFETY: the text belongs to us and is freed once
    unsafe {
        let text = SHGetKnownFolderPath(folder, KF_FLAG_CREATE, None).ok()?;
        let path = text.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(text.0 as *const _));
        path
    }
}

/// The folder of the installed program, as the list of programs knows it.
pub(crate) fn known_folder() -> Option<PathBuf> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).ok()?;
    key.get_value::<String, _>("InstallLocation").ok().filter(|f| !f.is_empty()).map(PathBuf::from)
}

/// Makes the shortcuts; those that are there now.
pub(crate) fn entries(of: &Installed) -> Vec<PathBuf> {
    let name = format!("{FOLDER}.lnk");
    let places = [(of.in_menu, &FOLDERID_Programs), (of.on_desktop, &FOLDERID_Desktop)];
    let wanted = places.into_iter().filter(|p| p.0).filter_map(|p| Some(known(p.1)?.join(&name)));
    wanted.filter(|to| shortcut(&of.program(), to).inspect_err(|e| log::warn!("{}: {e}", to.display())).is_ok()).collect()
}

fn shortcut(program: &Path, to: &Path) -> windows::core::Result<()> {
    // SAFETY: plain calls; everything lives until the end of the block
    unsafe {
        // (whoever has set this thread up already may have done it otherwise: that works as well)
        let ours = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let work = || {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(program))?;
            link.SetWorkingDirectory(&HSTRING::from(program.parent().unwrap_or(program)))?;
            link.SetIconLocation(&HSTRING::from(program), 0)?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(to), true)
        };
        let done = work();
        if ours {
            CoUninitialize();
        }
        done
    }
}

/// The entry in "Apps".
pub(crate) fn sign_up(of: &Installed) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    let program = of.program();
    let size = program.metadata().map_or(0, |m| m.len() / 1024);
    let shown = |p: &Path| p.display().to_string();
    let remove = format!("\"{}\" {REMOVE}", shown(&program));
    let silent = format!("{remove} --silent");
    let (folder, icon) = (shown(&of.folder), format!("{},0", shown(&program)));
    for (name, value) in [
        ("DisplayName", FOLDER),
        ("DisplayVersion", &of.version),
        ("Publisher", FOLDER),
        ("DisplayIcon", &icon),
        ("InstallLocation", &folder),
        ("UninstallString", &remove),
        ("QuietUninstallString", &silent),
        ("URLInfoAbout", PAGE),
    ] {
        key.set_value(name, &value)?;
    }
    for (name, value) in [("EstimatedSize", size as u32), ("NoModify", 1), ("NoRepair", 1)] {
        key.set_value(name, &value)?;
    }
    Ok(())
}

pub(crate) fn sign_off() {
    _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY);
}

const NO_WINDOW: u32 = 0x0800_0000;
const GENERIC_READ: u32 = 0x8000_0000;
const DELETE: u32 = 0x0001_0000;
const SHARE_READ_AND_DELETE: u32 = 1 | 4;
const DELETE_ON_CLOSE: u32 = 0x0400_0000;

/// What a copy of this program is started with that does the last step.
const LAST: &str = "--gone";

/// This program removes itself, and Windows deletes no file that runs: a copy of it, which Windows
/// deletes when nobody has it open any more, waits for the end of this one and takes it away.
pub fn leave(folder: &Path) -> Result<()> {
    let copy = std::env::temp_dir().join(format!("wusel-engine-gone-{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe()?, &copy)?;
    let file = std::fs::File::options().access_mode(GENERIC_READ | DELETE).share_mode(SHARE_READ_AND_DELETE).custom_flags(DELETE_ON_CLOSE).open(&copy)?;
    // SAFETY: the handle is open
    unsafe { SetHandleInformation(HANDLE(file.as_raw_handle()), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    quiet(Command::new(&copy).arg(LAST).arg(folder)).spawn()?;
    // (open until this program ends; the copy has it open, too)
    std::mem::forget(file);
    Ok(())
}

/// Whether this program is that copy; then it has done its work and is to end.
pub fn was_last() -> bool {
    let mut args = std::env::args_os().skip(1);
    let Some(folder) = args.next().filter(|a| a == LAST).and_then(|_| args.next()).map(PathBuf::from) else { return false };
    // (as long as somebody reads the last page)
    for _ in 0..3000 {
        match std::fs::remove_file(folder.join(PROGRAM)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(200)),
            _ => break,
        }
    }
    _ = std::fs::remove_dir(folder);
    // this file goes with the last program that has it open, but only if it does not run any more:
    // a small one of the system that takes four seconds, so that this one has ended for sure
    let system = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from).join("System32");
    _ = quiet(Command::new(system.join("ping.exe")).args(["-n", "5", "127.0.0.1"]).current_dir(system)).spawn();
    true
}

fn quiet(c: &mut Command) -> &mut Command {
    c.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

impl From<windows::core::Error> for crate::Trouble {
    fn from(e: windows::core::Error) -> Self {
        Error::from(e).into()
    }
}
