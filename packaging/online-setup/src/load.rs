// SPDX-License-Identifier: GPL-3.0-or-later

//! The work: what the newest release has, its setup, whether that is whole, and its start. Loaded
//! with what Windows has for it, which knows its proxies and certificates.

use crate::sums::{self, SETUP};
use std::fs::File;
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows_sys::Win32::{
    Networking::WinHttp::*,
    Security::Cryptography::{BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData},
};

pub const PAGE: &str = "https://github.com/wusel-engine/wusel-engine/releases/latest";

/// Why there is no setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    NoNet,
    Damaged,
    Full,
    NotStarted,
}

/// How far it is.
pub enum Step {
    Loading { version: String, done: u64, all: u64 },
    Checking,
    Starting,
}

/// Where the files of the newest release are. `WUSEL_RELEASES=http://127.0.0.1:<port>`: on this
/// computer, for tests.
fn place() -> String {
    let own = std::env::var("WUSEL_RELEASES").ok().filter(|a| a.starts_with("http://127.0.0.1:"));
    own.unwrap_or_else(|| format!("{PAGE}/download"))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A connection, closed when it goes.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Handle, Error> {
        if h.is_null() { Err(Error::last_os_error()) } else { Ok(Handle(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is open, and nobody else has it
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn worked(ok: i32) -> Result<(), Error> {
    if ok == 0 { Err(Error::last_os_error()) } else { Ok(()) }
}

/// Everything behind this address, piece by piece: the bytes, how many there are now and in all
/// (0: nobody says).
fn get(url: &str, each: &mut dyn FnMut(&[u8], u64, u64) -> Result<(), Error>) -> Result<(), Error> {
    let (secure, host, port, path) = sums::parts(url).ok_or(ErrorKind::InvalidInput)?;
    let (agent, host, path) = (wide("wusel-engine-online-setup/1"), wide(host), wide(path));
    // SAFETY: all texts end with a zero and live until the end, as do the numbers that are written to
    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        worked(WinHttpSetTimeouts(session.0, 15_000, 15_000, 30_000, 30_000))?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = Handle::new(WinHttpOpenRequest(connection.0, wide("GET").as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
        worked(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        worked(WinHttpReceiveResponse(request.0, null_mut()))?;
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        worked(WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut status).cast(), &mut size, null_mut()))?;
        if status != 200 {
            return Err(ErrorKind::NotFound.into());
        }
        let (mut all, mut size) = (0u64, size_of::<u64>() as u32);
        if WinHttpQueryHeaders(request.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64, null(), (&raw mut all).cast(), &mut size, null_mut()) == 0 {
            all = 0;
        }
        let (mut block, mut done) = (vec![0u8; 1 << 16], 0);
        loop {
            let mut n = 0u32;
            worked(WinHttpReadData(request.0, block.as_mut_ptr().cast(), block.len() as u32, &mut n))?;
            if n == 0 {
                break;
            }
            done += u64::from(n);
            each(&block[..n as usize], done, all)?;
        }
        if done < all { Err(ErrorKind::UnexpectedEof.into()) } else { Ok(()) }
    }
}

struct Sum(BCRYPT_HASH_HANDLE);

impl Sum {
    fn new() -> Sum {
        let mut h = null_mut();
        // SAFETY: Windows makes the room for it
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, null_mut(), 0, null(), 0, 0) };
        Sum(h)
    }

    fn add(&mut self, bytes: &[u8]) {
        // SAFETY: as long as it says
        unsafe { BCryptHashData(self.0, bytes.as_ptr(), bytes.len() as u32, 0) };
    }

    /// (if anything about it went wrong, nothing fits)
    fn is(self, wanted: &[u8; 32]) -> bool {
        let mut sum = [0u8; 32];
        // SAFETY: as long as it says; it is not used any more
        let ok = unsafe { BCryptFinishHash(self.0, sum.as_mut_ptr(), 32, 0) == 0 };
        unsafe { BCryptDestroyHash(self.0) };
        ok && sum == *wanted
    }
}

const FOLDER: &str = "wusel-engine-online-";

/// Whoever pressed "Cancel" sees no setup any more.
pub static STOPPED: AtomicBool = AtomicBool::new(false);

/// Where the setup lies while it is used.
fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("{FOLDER}{}", std::process::id()))
}

pub fn take_away() {
    // (a virus scanner may still be looking at it)
    _ = patiently(|| match std::fs::remove_dir_all(folder()) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    });
}

/// What earlier ones could not take away. (One of today may still be at work.)
pub fn tidy_up() {
    let old_enough = |f: &std::fs::DirEntry| f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > Duration::from_secs(24 * 3600)));
    for old in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if old.file_name().to_str().is_some_and(|n| n.starts_with(FOLDER)) && old_enough(&old) {
            _ = std::fs::remove_dir_all(old.path());
        }
    }
}

/// Virus scanners hold a new file for a moment.
fn patiently<T>(mut what: impl FnMut() -> Result<T, Error>) -> Result<T, Error> {
    for _ in 0..10 {
        if let Ok(done) = what() {
            return Ok(done);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    what()
}

/// Loads the newest setup and starts it.
pub fn work(tell: &dyn Fn(Step)) -> Result<Child, Trouble> {
    let folder = folder();
    // (a release may come out between its sums and its setup: then both once more)
    let file = match fetch(&folder, tell) {
        Err(Trouble::Damaged) => fetch(&folder, tell),
        other => other,
    }?;
    tell(Step::Starting);
    let start = || if STOPPED.load(Relaxed) { Err(ErrorKind::Interrupted.into()) } else { std::process::Command::new(&file).spawn() };
    patiently(start).map_err(|_| Trouble::NotStarted)
}

fn trouble(e: Error) -> Trouble {
    match (e.kind(), e.raw_os_error()) {
        (ErrorKind::StorageFull | ErrorKind::QuotaExceeded, _) => Trouble::Full,
        // (those of WinHTTP; without a number it is one of `get`)
        (_, None | Some(12000..=12999)) => Trouble::NoNet,
        _ => Trouble::NotStarted,
    }
}

fn fetch(folder: &Path, tell: &dyn Fn(Step)) -> Result<PathBuf, Trouble> {
    let place = place();
    let mut text = Vec::new();
    get(&format!("{place}/SHA256SUMS"), &mut |bytes, done, _| {
        text.extend(bytes);
        // (whatever this is, it is no list of sums)
        if done > 1 << 20 { Err(ErrorKind::InvalidData.into()) } else { Ok(()) }
    })
    .map_err(trouble)?;
    let wanted = sums::wanted(&String::from_utf8_lossy(&text)).ok_or(Trouble::Damaged)?;
    let (part, whole) = (folder.join("part"), folder.join(SETUP));
    let (mut sum, mut told) = (Sum::new(), 0);
    let mut load = || -> Result<(), Error> {
        std::fs::create_dir_all(folder)?;
        let mut file = File::create(&part)?;
        get(&format!("{place}/{SETUP}"), &mut |bytes, done, all| {
            if told == 0 || done == all || done - told > 1 << 18 {
                told = done;
                tell(Step::Loading { version: wanted.version.clone(), done, all });
            }
            sum.add(bytes);
            if STOPPED.load(Relaxed) { Err(ErrorKind::Interrupted.into()) } else { file.write_all(bytes) }
        })?;
        file.sync_all()
    };
    load().map_err(trouble)?;
    tell(Step::Checking);
    if !sum.is(&wanted.sum) {
        _ = std::fs::remove_file(&part);
        return Err(Trouble::Damaged);
    }
    patiently(|| std::fs::rename(&part, &whole)).map_err(trouble)?;
    Ok(whole)
}
