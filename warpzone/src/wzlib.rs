//! libwarpzone, the Warpzone platform's C library, loaded at run time for
//! what the vendored Rust kit (0.2.0) does not have yet: seamless game
//! switching (`wz_warp_seamless_*`, `wz_warp_out_*`, `wz_warp_standby_*`,
//! `wz_warp_group_*`, kit.md "Seamless switching") and the current switch
//! list and hand-off (`wz_warp_switchable_json`, `wz_warp_switch`).
//!
//! It ships beside the executable (`libwarpzone.so`, `warpzone.dll`,
//! `libwarpzone.dylib`; the release workflow puts it there); development
//! builds find it through `WUSEL_LIBWARPZONE` or in `target/libwarpzone/`
//! (`.github/scripts/fetch-libwarpzone.sh`). Without it the game switches games the
//! classic way (warpzone-kit `switch_to`). Desktop only: Android keeps no
//! second game process alive.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

type Sz = usize;

macro_rules! api {
    ($($name:ident : fn($($a:ty),*) -> $r:ty;)*) => {
        #[allow(non_snake_case)]
        struct Fns { $($name: unsafe extern "C" fn($($a),*) -> $r,)* }
        impl Fns {
            unsafe fn load(l: &libloading::Library) -> Result<Fns, libloading::Error> {
                unsafe {
                    Ok(Fns { $($name: *l.get::<unsafe extern "C" fn($($a),*) -> $r>(
                        concat!(stringify!($name), "\0").as_bytes())?,)* })
                }
            }
        }
    };
}

api! {
    wz_last_error: fn() -> *const c_char;
    wz_warp_switchable_json: fn(*const c_char, *const c_char, *mut c_char, Sz) -> Sz;
    wz_warp_playable_json: fn(*mut c_char, Sz) -> Sz;
    wz_warp_switch: fn(*const c_char, *const c_char, *const c_char, *const c_char) -> c_int;
    wz_warp_seamless_declare: fn(*const c_char, *const c_char) -> c_int;
    wz_warp_seamless_supported: fn(*const c_char) -> c_int;
    wz_warp_out_begin: fn(*const c_char, *const c_char, *const c_char, *const c_char, *const c_char) -> *mut c_void;
    wz_warp_out_poll: fn(*mut c_void) -> c_int;
    wz_warp_out_error: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_out_id: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_out_room_json: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_out_room_message: fn(*mut c_void, *const u8, Sz) -> c_int;
    wz_warp_out_take_over: fn(*mut c_void) -> ();
    wz_warp_out_abort: fn(*mut c_void, *const c_char) -> ();
    wz_warp_out_saving: fn(*mut c_void, *const c_char, f32) -> ();
    wz_warp_out_status_line: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_out_done: fn(*mut c_void) -> ();
    wz_warp_standby_open: fn(c_int, *const *const c_char, *const c_char) -> *mut c_void;
    wz_warp_standby_report: fn(*mut c_void, *const c_char, *const c_char, f32) -> c_int;
    wz_warp_standby_previous_save_pending: fn(*const c_void) -> c_int;
    wz_warp_standby_hosts_room: fn(*const c_void) -> c_int;
    wz_warp_standby_room_json: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_standby_set_live_room: fn(*mut c_void, *const c_char, *const c_char, *const c_char) -> c_int;
    wz_warp_standby_ready: fn(*mut c_void) -> ();
    wz_warp_standby_fail: fn(*mut c_void, *const c_char) -> ();
    wz_warp_standby_poll: fn(*mut c_void) -> c_int;
    wz_warp_standby_abort_reason: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_standby_active: fn(*mut c_void) -> ();
    wz_warp_standby_status_line: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_standby_free: fn(*mut c_void) -> ();
    wz_warp_group_new: fn(*const c_char, *const c_char, *const c_char, *mut c_char, Sz) -> *mut c_void;
    wz_warp_group_id: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_group_message: fn(*mut c_void, *const c_char, *const u8, Sz) -> c_int;
    wz_warp_group_local_ready: fn(*mut c_void) -> c_int;
    wz_warp_group_peer_left: fn(*mut c_void, *const c_char) -> c_int;
    wz_warp_group_send_room: fn(*mut c_void, *const c_char, *const c_char, *const c_char, *mut c_char, Sz) -> Sz;
    wz_warp_group_go_json: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_group_abort_json: fn(*mut c_void, *const c_char, *mut c_char, Sz) -> Sz;
    wz_warp_group_status_line: fn(*const c_void, *mut c_char, Sz) -> Sz;
    wz_warp_group_free: fn(*mut c_void) -> ();
    wz_warp_ready_json: fn(*const c_char, c_int, *mut c_char, Sz) -> Sz;
}

struct Lib {
    _lib: libloading::Library,
    f: Fns,
}

// the library is thread-safe C; the handles below are used from one thread
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

static LIB: OnceLock<Option<Lib>> = OnceLock::new();

#[cfg(windows)]
const FILE: &str = "warpzone.dll";
#[cfg(target_os = "macos")]
const FILE: &str = "libwarpzone.dylib";
#[cfg(not(any(windows, target_os = "macos")))]
const FILE: &str = "libwarpzone.so";

/// Where to look: `WUSEL_LIBWARPZONE`, beside the executable, then
/// `target/libwarpzone/` above it (a development build).
fn candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = std::env::var_os("WUSEL_LIBWARPZONE").filter(|p| !p.is_empty()) {
        v.push(PathBuf::from(p));
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        v.push(dir.join(FILE));
        for up in dir.ancestors().take(5) {
            v.push(up.join("libwarpzone").join(FILE));
        }
    }
    v
}

fn lib() -> Option<&'static Lib> {
    LIB.get_or_init(|| {
        if cfg!(target_os = "android") || std::env::var_os("WUSEL_NO_LIBWARPZONE").is_some() {
            return None;
        }
        for p in candidates() {
            if !p.is_file() {
                continue;
            }
            // SAFETY: libwarpzone is a plain C library without load-time side effects
            match unsafe { libloading::Library::new(&p) } {
                Ok(l) => match unsafe { Fns::load(&l) } {
                    Ok(f) => {
                        log::info!("libwarpzone: {}", p.display());
                        return Some(Lib { _lib: l, f });
                    }
                    Err(e) => log::warn!("libwarpzone {} is too old: {e}", p.display()),
                },
                Err(e) => log::warn!("libwarpzone {}: {e}", p.display()),
            }
        }
        log::info!("libwarpzone not found: game switching the classic way");
        None
    })
    .as_ref()
}

/// The library is there (seamless switching possible).
pub fn available() -> bool {
    lib().is_some()
}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// A string from a `(buf, cap) -> needed` function.
fn string_out(mut f: impl FnMut(*mut c_char, Sz) -> Sz) -> String {
    let mut cap = 4096;
    loop {
        let mut buf = vec![0u8; cap];
        let n = f(buf.as_mut_ptr() as *mut c_char, cap);
        if n < cap {
            buf.truncate(n);
            return String::from_utf8_lossy(&buf).into_owned();
        }
        if cap >= 1 << 22 {
            return String::new();
        }
        cap = (n + 1).max(cap * 2);
    }
}

fn last_error(l: &Lib) -> String {
    let p = unsafe { (l.f.wz_last_error)() };
    if p.is_null() {
        return "unknown error".into();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Every start: this build can start in standby (B of a seamless switch).
pub fn declare(game: &str, version: &str) {
    if let Some(l) = lib() {
        if unsafe { (l.f.wz_warp_seamless_declare)(cs(game).as_ptr(), cs(version).as_ptr()) } != 0 {
            log::warn!("seamless declare: {}", last_error(l));
        }
    }
}

/// `game` can be switched to seamlessly from this machine.
pub fn supported(game: &str) -> bool {
    lib().is_some_and(|l| unsafe { (l.f.wz_warp_seamless_supported)(cs(game).as_ptr()) } == 1)
}

/// The games this machine and the others (`remote`: their playable lists)
/// can switch to: `[{"id","name","installed"}]`. None without the library.
pub fn switchable(current: &str, remote: Option<&[Vec<String>]>) -> Option<Vec<warpzone_kit::warp::SwitchableGame>> {
    let l = lib()?;
    let remote = remote.map(|r| cs(&serde_json::to_string(r).unwrap_or_default()));
    let cur = cs(current);
    let json = string_out(|b, c| unsafe {
        (l.f.wz_warp_switchable_json)(cur.as_ptr(), remote.as_ref().map_or(std::ptr::null(), |r| r.as_ptr()), b, c)
    });
    let v: Vec<serde_json::Value> = serde_json::from_str(&json).ok()?;
    Some(
        v.iter()
            .filter_map(|g| {
                Some(warpzone_kit::warp::SwitchableGame {
                    id: g["id"].as_str()?.to_string(),
                    name: g["name"].as_str().unwrap_or_default().to_string(),
                    installed: g["installed"].as_bool().unwrap_or(false),
                })
            })
            .collect(),
    )
}

/// The games this machine can play (sent to the host of an online match).
pub fn playable() -> Option<Vec<String>> {
    let l = lib()?;
    serde_json::from_str(&string_out(|b, c| unsafe { (l.f.wz_warp_playable_json)(b, c) })).ok()
}

/// The classic switch: write the hand-off, start `to`; exit after Ok.
pub fn switch(from: &str, to: &str, players: &str, room: Option<&str>) -> Result<(), String> {
    let l = lib().ok_or("no libwarpzone")?;
    let room = room.map(cs);
    let r = unsafe {
        (l.f.wz_warp_switch)(
            cs(from).as_ptr(),
            cs(to).as_ptr(),
            cs(players).as_ptr(),
            room.as_ref().map_or(std::ptr::null(), |r| r.as_ptr()),
        )
    };
    if r == 0 { Ok(()) } else { Err(last_error(l)) }
}

/// The `"ready"` answer of a guest.
pub fn ready_json(switch: &str, seamless: bool) -> Vec<u8> {
    let Some(l) = lib() else {
        return serde_json::to_vec(&serde_json::json!({"type": "ready", "switch": switch, "seamless": seamless}))
            .unwrap_or_default();
    };
    let s = cs(switch);
    string_out(|b, c| unsafe { (l.f.wz_warp_ready_json)(s.as_ptr(), seamless as c_int, b, c) }).into_bytes()
}

/// A of a seamless switch: the game being left.
pub struct Out {
    p: *mut c_void,
}

/// What the switch is doing (`wz_warp_out_poll`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutState {
    /// B is loading: play on.
    Loading,
    /// B is ready: take over (offline) or tell the group.
    Ready,
    /// B took over: hide, mute, save, `done`, exit.
    Active,
    /// The switch failed: play on.
    Failed(String),
}

impl Out {
    /// Start `to` in standby. `room`: the hand-off room JSON (online),
    /// `switch`: the host's switch id (guests).
    pub fn begin(from: &str, to: &str, players: &str, room: Option<&str>, switch: Option<&str>) -> Result<Out, String> {
        let l = lib().ok_or("no libwarpzone")?;
        let room = room.map(cs);
        let sw = switch.map(cs);
        let p = unsafe {
            (l.f.wz_warp_out_begin)(
                cs(from).as_ptr(),
                cs(to).as_ptr(),
                cs(players).as_ptr(),
                room.as_ref().map_or(std::ptr::null(), |r| r.as_ptr()),
                sw.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            )
        };
        if p.is_null() { Err(last_error(l)) } else { Ok(Out { p }) }
    }

    fn l(&self) -> &'static Lib {
        lib().expect("an Out exists only with the library")
    }

    pub fn poll(&mut self) -> OutState {
        let l = self.l();
        match unsafe { (l.f.wz_warp_out_poll)(self.p) } {
            0 => OutState::Loading,
            1 => OutState::Ready,
            2 => OutState::Active,
            _ => OutState::Failed(string_out(|b, c| unsafe { (l.f.wz_warp_out_error)(self.p, b, c) })),
        }
    }

    pub fn id(&self) -> String {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_out_id)(self.p, b, c) })
    }

    /// Host: B's room `{"room","code","invite"}` once the host's B hosted it.
    pub fn room_json(&self) -> Option<serde_json::Value> {
        let l = self.l();
        let s = string_out(|b, c| unsafe { (l.f.wz_warp_out_room_json)(self.p, b, c) });
        serde_json::from_str(&s).ok()
    }

    /// Guest: the host's "room" (or "prepare") message, for B.
    pub fn room_message(&mut self, data: &[u8]) {
        unsafe { (self.l().f.wz_warp_out_room_message)(self.p, data.as_ptr(), data.len()) };
    }

    pub fn take_over(&mut self) {
        unsafe { (self.l().f.wz_warp_out_take_over)(self.p) };
    }

    pub fn abort(&mut self, reason: &str) {
        unsafe { (self.l().f.wz_warp_out_abort)(self.p, cs(reason).as_ptr()) };
    }

    pub fn saving(&mut self, detail: &str) {
        unsafe { (self.l().f.wz_warp_out_saving)(self.p, cs(detail).as_ptr(), -1.0) };
    }

    pub fn status_line(&self) -> String {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_out_status_line)(self.p, b, c) })
    }
}

// dropping an Out is `wz_warp_out_done` (saved, or the switch failed)
impl Drop for Out {
    fn drop(&mut self) {
        unsafe { (self.l().f.wz_warp_out_done)(self.p) };
    }
}

/// B of a seamless switch: this process was started in standby.
pub struct Standby {
    p: *mut c_void,
}

/// What A says (`wz_warp_standby_poll`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Wait,
    TakeOver,
    Abort(String),
}

impl Standby {
    /// This start is a seamless switch: Some (start hidden, muted, no input).
    pub fn open(args: &[String], game: &str) -> Option<Standby> {
        let l = lib()?;
        let c: Vec<CString> = args.iter().map(|a| cs(a)).collect();
        let ptrs: Vec<*const c_char> = c.iter().map(|a| a.as_ptr()).collect();
        let p = unsafe { (l.f.wz_warp_standby_open)(ptrs.len() as c_int, ptrs.as_ptr(), cs(game).as_ptr()) };
        (!p.is_null()).then_some(Standby { p })
    }

    fn l(&self) -> &'static Lib {
        lib().expect("a Standby exists only with the library")
    }

    /// `phase`: starting, waiting_for_save, loading, connecting, waiting_for_players.
    pub fn report(&mut self, phase: &str, detail: &str) {
        unsafe { (self.l().f.wz_warp_standby_report)(self.p, cs(phase).as_ptr(), cs(detail).as_ptr(), -1.0) };
    }

    pub fn previous_save_pending(&self) -> bool {
        unsafe { (self.l().f.wz_warp_standby_previous_save_pending)(self.p) == 1 }
    }

    /// This machine hosts B's room.
    pub fn hosts_room(&self) -> bool {
        unsafe { (self.l().f.wz_warp_standby_hosts_room)(self.p) == 1 }
    }

    /// The room to join `{"room","code","invite"}`, None meanwhile (and offline).
    pub fn room(&self) -> Option<serde_json::Value> {
        let l = self.l();
        let s = string_out(|b, c| unsafe { (l.f.wz_warp_standby_room_json)(self.p, b, c) });
        serde_json::from_str::<serde_json::Value>(&s).ok().filter(|v| v["room"].as_str().is_some_and(|r| !r.is_empty()))
    }

    /// The host's B hosted B's room.
    pub fn set_live_room(&mut self, room: &str, code: Option<&str>, invite: Option<&str>) {
        let code = code.map(cs);
        let invite = invite.map(cs);
        unsafe {
            (self.l().f.wz_warp_standby_set_live_room)(
                self.p,
                cs(room).as_ptr(),
                code.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                invite.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            )
        };
    }

    pub fn ready(&mut self) {
        unsafe { (self.l().f.wz_warp_standby_ready)(self.p) };
    }

    pub fn fail(&mut self, reason: &str) {
        unsafe { (self.l().f.wz_warp_standby_fail)(self.p, cs(reason).as_ptr()) };
    }

    pub fn poll(&mut self) -> Order {
        let l = self.l();
        match unsafe { (l.f.wz_warp_standby_poll)(self.p) } {
            1 => Order::TakeOver,
            2 => Order::Abort(string_out(|b, c| unsafe { (l.f.wz_warp_standby_abort_reason)(self.p, b, c) })),
            _ => Order::Wait,
        }
    }

    pub fn active(&mut self) {
        unsafe { (self.l().f.wz_warp_standby_active)(self.p) };
    }

    pub fn status_line(&self) -> String {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_standby_status_line)(self.p, b, c) })
    }
}

impl Drop for Standby {
    fn drop(&mut self) {
        unsafe { (self.l().f.wz_warp_standby_free)(self.p) };
    }
}

/// The host's side of an online seamless switch.
pub struct Group {
    p: *mut c_void,
}

/// What the group decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupState {
    Waiting,
    /// Everybody is ready: send go, take over.
    AllReady,
    /// Send abort, play on.
    Aborted,
}

fn group_state(r: c_int) -> GroupState {
    match r {
        1 => GroupState::AllReady,
        2 => GroupState::Aborted,
        _ => GroupState::Waiting,
    }
}

impl Group {
    /// A switch of `peers` to `to`, B's room hosted by the host's B. Returns
    /// the group and the "prepare" message to send to everybody.
    pub fn new(to: &str, peers: &[String]) -> Result<(Group, Vec<u8>), String> {
        let l = lib().ok_or("no libwarpzone")?;
        let mut prep = vec![0u8; 8192];
        let p = unsafe {
            (l.f.wz_warp_group_new)(
                cs(to).as_ptr(),
                cs("").as_ptr(),
                cs(&peers.join(",")).as_ptr(),
                prep.as_mut_ptr() as *mut c_char,
                prep.len(),
            )
        };
        if p.is_null() {
            return Err(last_error(l));
        }
        let n = prep.iter().position(|&b| b == 0).unwrap_or(prep.len());
        prep.truncate(n);
        Ok((Group { p }, prep))
    }

    fn l(&self) -> &'static Lib {
        lib().expect("a Group exists only with the library")
    }

    pub fn id(&self) -> String {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_group_id)(self.p, b, c) })
    }

    pub fn message(&mut self, peer: &str, data: &[u8]) -> GroupState {
        group_state(unsafe { (self.l().f.wz_warp_group_message)(self.p, cs(peer).as_ptr(), data.as_ptr(), data.len()) })
    }

    pub fn local_ready(&mut self) -> GroupState {
        group_state(unsafe { (self.l().f.wz_warp_group_local_ready)(self.p) })
    }

    pub fn peer_left(&mut self, peer: &str) -> GroupState {
        group_state(unsafe { (self.l().f.wz_warp_group_peer_left)(self.p, cs(peer).as_ptr()) })
    }

    /// The "room" message for everybody (B's room with code and invite).
    pub fn send_room(&mut self, room: &str, code: Option<&str>, invite: Option<&str>) -> Vec<u8> {
        let l = self.l();
        let (r, c, i) = (cs(room), code.map(cs), invite.map(cs));
        string_out(|b, n| unsafe {
            (l.f.wz_warp_group_send_room)(
                self.p,
                r.as_ptr(),
                c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                i.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                b,
                n,
            )
        })
        .into_bytes()
    }

    pub fn go(&self) -> Vec<u8> {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_group_go_json)(self.p, b, c) }).into_bytes()
    }

    pub fn abort(&mut self, reason: &str) -> Vec<u8> {
        let l = self.l();
        let r = cs(reason);
        string_out(|b, c| unsafe { (l.f.wz_warp_group_abort_json)(self.p, r.as_ptr(), b, c) }).into_bytes()
    }

    pub fn status_line(&self) -> String {
        let l = self.l();
        string_out(|b, c| unsafe { (l.f.wz_warp_group_status_line)(self.p, b, c) })
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        unsafe { (self.l().f.wz_warp_group_free)(self.p) };
    }
}
