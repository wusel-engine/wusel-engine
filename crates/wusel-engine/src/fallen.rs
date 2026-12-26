// SPDX-License-Identifier: GPL-3.0-or-later

//! Ends of the program that are no panic: a full stack, an access to memory that is not there, a
//! driver that gives up. Nothing of the program's own runs after those, and whoever falls has
//! hardly any stack left. So a thread waits from the beginning on, and the one that falls only
//! wakes it and gives it a moment. (Android tells about them itself.)

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::thread::Thread;
use std::time::Duration;

static WATCHER: OnceLock<Thread> = OnceLock::new();
static FALLEN: AtomicBool = AtomicBool::new(false);
static TOLD: AtomicBool = AtomicBool::new(false);
/// The signal or exception, the address it is about, the stack and the place in the program.
static WHAT: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

/// How long the one that falls waits for the watcher.
const PATIENCE: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(20);

/// `tell` hears of the first of them, on a thread of its own.
pub fn watch(tell: impl FnOnce(&str) + Send + 'static) {
    let wait = move || {
        while !FALLEN.load(SeqCst) {
            std::thread::park();
        }
        let [kind, address, stack, place] = WHAT.each_ref().map(|w| w.load(SeqCst));
        tell(&words(kind, address, stack, system::in_program(place)));
        TOLD.store(true, SeqCst);
    };
    match std::thread::Builder::new().name("watcher".into()).spawn(wait) {
        Ok(t) if WATCHER.set(t.thread().clone()).is_ok() => system::listen(),
        Ok(_) => {}
        Err(e) => log::warn!("nobody watches for crashes: {e}"),
    }
}

/// On the thread that falls: no memory may be asked for here, and little stack is left.
fn fallen(what: [usize; 4]) {
    if FALLEN.load(SeqCst) {
        return;
    }
    for (to, n) in WHAT.iter().zip(what) {
        to.store(n, SeqCst);
    }
    let Some(watcher) = WATCHER.get() else { return };
    if FALLEN.swap(true, SeqCst) {
        return;
    }
    watcher.unpark();
    for _ in 0..PATIENCE.as_millis() / STEP.as_millis() {
        if TOLD.load(SeqCst) {
            break;
        }
        std::thread::sleep(STEP);
    }
}

fn words(kind: usize, address: usize, stack: usize, place: Option<usize>) -> String {
    // (each page of the stack is touched in turn, so the first one that is not there is close)
    let full = system::is_full_stack(kind) || system::is_access(kind) && stack > 0 && address.abs_diff(stack) < 2 * 4096;
    let what = if full { "stack overflow" } else { system::name(kind) };
    let place = place.map_or("outside the program".into(), |p| format!("at program+{p:#x}"));
    format!("{what} ({kind:#x}) {place}")
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;

    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *const Record,
        place: *const c_void,
        count: u32,
        more: [usize; 15],
    }

    #[repr(C)]
    struct Pointers {
        record: *const Record,
        context: *const c_void,
    }

    type Filter = unsafe extern "system" fn(*const Pointers) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
        fn AddVectoredExceptionHandler(first: u32, handler: Filter) -> *const c_void;
        fn GetModuleHandleW(name: *const u16) -> *const c_void;
    }

    const ACCESS: usize = 0xc000_0005;
    const FULL_STACK: usize = 0xc000_00fd;

    /// Everything comes here first. A full stack is told at once: in a window's callback, where the
    /// client does nearly all it does, Windows ends the program without asking anybody else. (Rust
    /// keeps some room free for this on the main thread and on its own ones.)
    unsafe extern "system" fn first(p: *const Pointers) -> i32 {
        // SAFETY: as below
        let r = unsafe { &*(*p).record };
        if r.code as usize == FULL_STACK {
            super::fallen([FULL_STACK, r.more[1], 0, r.place as usize]);
        }
        0
    }

    /// Only what nobody has taken care of comes here.
    unsafe extern "system" fn unhandled(p: *const Pointers) -> i32 {
        // SAFETY: Windows hands over a record that lives as long as this call
        let r = unsafe { &*(*p).record };
        super::fallen([r.code as usize, r.more[1], 0, r.place as usize]);
        // (on as without us)
        0
    }

    pub fn listen() {
        // SAFETY: the functions stay for ever
        unsafe {
            AddVectoredExceptionHandler(0, first);
            SetUnhandledExceptionFilter(Some(unhandled));
        }
    }

    pub fn in_program(place: usize) -> Option<usize> {
        // SAFETY: without a name it is the program itself
        let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        place.checked_sub(base).filter(|p| *p < 1 << 30)
    }

    pub fn is_full_stack(kind: usize) -> bool {
        kind == FULL_STACK
    }

    pub fn is_access(_: usize) -> bool {
        // (Windows says itself when it was the stack)
        false
    }

    pub fn name(kind: usize) -> &'static str {
        if kind == ACCESS { "access violation" } else { "exception" }
    }
}

#[cfg(all(unix, not(target_os = "android")))]
mod system {
    use std::ffi::{c_int, c_void};
    use std::mem::MaybeUninit;
    use std::sync::OnceLock;

    const ALL: [c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT];
    /// Who listened before us: Rust itself, for a full stack.
    static BEFORE: OnceLock<[libc::sigaction; ALL.len()]> = OnceLock::new();

    extern "C" fn signal(kind: c_int, info: *mut libc::siginfo_t, context: *mut c_void) {
        // SAFETY: the system hands over both for the time of this call
        let (address, (stack, place)) = unsafe { ((*info).si_addr() as usize, registers(context)) };
        // (only for a fault it is an address)
        let address = if kind == libc::SIGABRT { 0 } else { address };
        super::fallen([kind as usize, address, stack, place]);
        // back to the one before: what failed is tried again and fails there
        let before = ALL.iter().position(|k| *k == kind).zip(BEFORE.get()).map(|(at, all)| &all[at]);
        if let Some(before) = before {
            // SAFETY: as the system has given it to us
            unsafe { libc::sigaction(kind, before, std::ptr::null_mut()) };
        }
    }

    /// The stack and the place in the program.
    unsafe fn registers(_context: *mut c_void) -> (usize, usize) {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            // SAFETY: that is what it is on this system
            let r = unsafe { &(*_context.cast::<libc::ucontext_t>()).uc_mcontext.gregs };
            return (r[libc::REG_RSP as usize] as usize, r[libc::REG_RIP as usize] as usize);
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            // SAFETY: that is what it is on this system
            let r = unsafe { &(*_context.cast::<libc::ucontext_t>()).uc_mcontext };
            return (r.sp as usize, r.pc as usize);
        }
        #[allow(unreachable_code)]
        (0, 0)
    }

    pub fn listen() {
        let before = ALL.map(|kind| {
            let mut old = MaybeUninit::<libc::sigaction>::zeroed();
            // SAFETY: all of it is plain numbers, and zero is good for each of them
            unsafe {
                libc::sigaction(kind, std::ptr::null(), old.as_mut_ptr());
                old.assume_init()
            }
        });
        if BEFORE.set(before).is_err() {
            return;
        }
        // SAFETY: as above; `signal` does nothing that a signal may not
        unsafe {
            let mut new: libc::sigaction = MaybeUninit::zeroed().assume_init();
            new.sa_sigaction = signal as extern "C" fn(c_int, *mut libc::siginfo_t, *mut c_void) as usize;
            // (a full stack has no room for it)
            new.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigemptyset(&mut new.sa_mask);
            for kind in ALL {
                libc::sigaction(kind, &new, std::ptr::null_mut());
            }
        }
    }

    pub fn in_program(place: usize) -> Option<usize> {
        let of = |address: usize| {
            let mut i = MaybeUninit::<libc::Dl_info>::zeroed();
            // SAFETY: it only looks the address up; what is not known leaves zeros
            unsafe {
                libc::dladdr(address as *const c_void, i.as_mut_ptr());
                i.assume_init().dli_fbase as usize
            }
        };
        let base = of(listen as fn() as usize);
        (place > 0 && base > 0 && of(place) == base).then(|| place - base)
    }

    pub fn is_full_stack(_: usize) -> bool {
        false
    }

    pub fn is_access(kind: usize) -> bool {
        [libc::SIGSEGV as usize, libc::SIGBUS as usize].contains(&kind)
    }

    pub fn name(kind: usize) -> &'static str {
        match kind as c_int {
            libc::SIGSEGV | libc::SIGBUS => "access violation",
            libc::SIGABRT => "abort",
            _ => "signal",
        }
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "android")))))]
mod system {
    pub fn listen() {}

    pub fn in_program(_: usize) -> Option<usize> {
        None
    }

    pub fn is_full_stack(_: usize) -> bool {
        false
    }

    pub fn is_access(_: usize) -> bool {
        false
    }

    pub fn name(_: usize) -> &'static str {
        "crash"
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use std::process::Command;

    const TO: &str = "WUSEL_TEST_FALLEN";
    const HOW: &str = "WUSEL_TEST_FALLEN_HOW";

    fn deeper(n: u64) -> u64 {
        let room = std::hint::black_box([n; 512]);
        if n == u64::MAX { 0 } else { deeper(n + 1) + room[(n % 512) as usize] }
    }

    fn fall(how: &str) {
        if how.starts_with("stack") {
            std::hint::black_box(deeper(std::hint::black_box(0)));
        } else {
            // SAFETY: none, that is the point (a debug build would complain about 0 itself)
            unsafe { std::hint::black_box(16 as *const u8).read_volatile() };
        }
    }

    /// The system calls the window's own function from inside, as it does for each picture.
    #[cfg(windows)]
    mod window {
        use std::ffi::c_void;

        #[repr(C)]
        struct Class {
            style: u32,
            function: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
            more: [i32; 2],
            handles: [*mut c_void; 4],
            menu: *const u16,
            name: *const u16,
        }

        #[link(name = "user32")]
        unsafe extern "system" {
            fn RegisterClassW(class: *const Class) -> u16;
            fn DefWindowProcW(window: *mut c_void, message: u32, w: usize, l: isize) -> isize;
            fn CreateWindowExW(
                more: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
                parent: *mut c_void, menu: *mut c_void, program: *mut c_void, own: *const c_void,
            ) -> *mut c_void;
        }

        unsafe extern "system" fn function(window: *mut c_void, message: u32, w: usize, l: isize) -> isize {
            const CREATE: u32 = 1;
            if message == CREATE {
                super::fall(&std::env::var(super::HOW).unwrap());
            }
            // SAFETY: handed on as it came
            unsafe { DefWindowProcW(window, message, w, l) }
        }

        pub fn open() {
            let name: Vec<u16> = "wusel-fallen\0".encode_utf16().collect();
            let none = std::ptr::null_mut();
            let class = Class { style: 0, function, more: [0; 2], handles: [none; 4], menu: std::ptr::null(), name: name.as_ptr() };
            // SAFETY: all of it lives until the end of the calls
            unsafe {
                assert_ne!(RegisterClassW(&class), 0);
                CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 9, 9, none, none, none, std::ptr::null());
            }
        }
    }

    /// The program that [`told`] starts; else it does nothing.
    #[test]
    fn falls() {
        let (Some(to), Ok(how)) = (std::env::var_os(TO), std::env::var(HOW)) else { return };
        super::watch(move |what| std::fs::write(to, what).unwrap());
        #[cfg(windows)]
        if how.ends_with("in a window") {
            return window::open();
        }
        fall(&how);
    }

    /// What is told when a program falls that way.
    fn told(how: &str) -> String {
        let to = std::env::temp_dir().join(format!("wusel-fallen-{}-{}", std::process::id(), how.replace(' ', "-")));
        let me = std::env::current_exe().unwrap();
        let done = Command::new(me).args(["--exact", "fallen::tests::falls", "--test-threads", "1"]).env(TO, &to).env(HOW, how).output().unwrap();
        assert!(!done.status.success(), "{how}");
        let told = std::fs::read_to_string(&to).unwrap_or_default();
        _ = std::fs::remove_file(&to);
        println!("{how}: {told:?}, {}", done.status);
        assert!(told.contains("program+"), "{how}: {told:?}, {}, {}", done.status, String::from_utf8_lossy(&done.stderr));
        told
    }

    #[test]
    fn a_full_stack_is_told() {
        assert!(told("stack").starts_with("stack overflow"));
    }

    #[test]
    fn a_wrong_address_is_told() {
        assert!(told("address").starts_with("access violation"));
    }

    #[cfg(windows)]
    #[test]
    fn a_full_stack_in_a_window_is_told() {
        assert!(told("stack in a window").starts_with("stack overflow"));
    }

    #[cfg(windows)]
    #[test]
    fn a_wrong_address_in_a_window_is_told() {
        assert!(told("address in a window").starts_with("access violation"));
    }
}
