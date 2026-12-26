// SPDX-License-Identifier: GPL-3.0-or-later

//! The window: what is happening, how far it is, and "Cancel". When something went wrong: what,
//! "Try again" and the page with all downloads. Dark or light like Windows, in its letters and at
//! the size of its screen; all of it works with the keyboard, too.

use crate::load::{self, Step, Trouble};
use crate::words::{self, Words};
use std::cell::{Cell, RefCell};
use std::process::Child;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering::Relaxed;
use windows_sys::Win32::{
    Foundation::*,
    Globalization::GetUserDefaultUILanguage,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Registry::*},
    UI::{Accessibility::*, Controls::*, HiDpi::*, Input::KeyboardAndMouse::SetFocus, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

/// What the work tells: a boxed `Told`.
const TOLD: u32 = WM_APP;
type Told = Result<Step, Result<Child, Trouble>>;

/// The buttons. (Windows has these two numbers for Enter and Escape.)
const AGAIN: i32 = IDOK;
const CLOSE: i32 = IDCANCEL;
const PAGE: i32 = 100;

// Measures of a screen at its usual size.
const WIDTH: i32 = 460;
const HEIGHT: i32 = 196;
const EDGE: i32 = 24;
const BUTTON: (i32, i32) = (92, 32);

const DARK: (COLORREF, COLORREF) = (0x20_20_20, 0xff_ff_ff);
/// (blue, green, red)
const BAR: COLORREF = 0x4c_b0_5e;
const BAR_REST: COLORREF = 0x40_40_40;

struct Window {
    window: HWND,
    words: &'static Words,
    heading: HWND,
    text: HWND,
    bar: HWND,
    again: HWND,
    page: HWND,
    close: HWND,
    fonts: Cell<[HFONT; 2]>,
    /// Only while Windows is dark: what lies behind everything.
    dark: Cell<HBRUSH>,
    /// How large the setup is, as far as anybody said.
    all: Cell<u64>,
    failed: Cell<bool>,
    started: RefCell<Option<Child>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn say(to: HWND, text: &str) {
    // SAFETY: Windows copies the text
    unsafe { SetWindowTextW(to, wide(text).as_ptr()) };
}

/// The dark look, unless Windows shows strong contrasts, which are its own colours.
fn wants_dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let mut strong = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, dwFlags: 0, lpszDefaultScheme: null_mut() };
    let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"));
    // SAFETY: everything it writes to is here and as large as it says
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut light).cast(), &mut size);
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, strong.cbSize, (&raw mut strong).cast(), 0);
    }
    light == 0 && strong.dwFlags & HCF_HIGHCONTRASTON == 0
}

impl Window {
    /// Begins from the start: in its own thread, so that the window goes on.
    fn begin(&self) {
        self.failed.set(false);
        self.all.set(0);
        say(self.heading, self.words.title);
        say(self.text, self.words.asking);
        say(self.close, self.words.cancel);
        self.endless(true);
        self.place();
        let window = self.window as usize;
        std::thread::spawn(move || {
            // SAFETY: whoever takes it out of the box is the only one; a window that is gone takes nothing
            let tell = |t: Told| unsafe {
                let t = Box::into_raw(Box::new(t));
                if PostMessageW(window as HWND, TOLD, 0, t as isize) == 0 {
                    drop(Box::from_raw(t));
                }
            };
            let end = load::work(&|step| tell(Ok(step)));
            tell(Err(end));
        });
    }

    /// The bar runs to and fro as long as nobody knows how far it is.
    fn endless(&self, on: bool) {
        // SAFETY: it is a bar of this window
        unsafe {
            let style = GetWindowLongPtrW(self.bar, GWL_STYLE);
            let marquee = PBS_MARQUEE as isize;
            if (style & marquee != 0) != on {
                SetWindowLongPtrW(self.bar, GWL_STYLE, style ^ marquee);
            }
            SendMessageW(self.bar, PBM_SETMARQUEE, on as usize, 0);
        }
    }

    fn told(&self, told: Told) {
        let w = self.words;
        match told {
            Ok(Step::Loading { version, done, all }) => {
                self.all.set(all);
                self.endless(all == 0);
                // SAFETY: as above
                unsafe { SendMessageW(self.bar, PBM_SETPOS, (done * 1000).checked_div(all).unwrap_or(0) as usize, 0) };
                say(self.text, &words::loading(w, &version, done, all));
            }
            Ok(Step::Checking) => say(self.text, w.checking),
            Ok(Step::Starting) => say(self.text, w.starting),
            Err(Ok(child)) => {
                self.started.replace(Some(child));
                // SAFETY: it is ours
                unsafe { DestroyWindow(self.window) };
            }
            Err(Err(trouble)) => {
                self.failed.set(true);
                say(self.heading, w.failed);
                // (a file of which nobody said how large it is: room for a larger one)
                let all = words::megabytes(if self.all.get() == 0 { 200 << 20 } else { self.all.get() });
                say(
                    self.text,
                    &match trouble {
                        Trouble::NoNet => w.no_net.to_string(),
                        Trouble::Damaged => w.damaged.to_string(),
                        Trouble::Full => w.full.replace("{all}", &all.to_string()),
                        Trouble::NotStarted => w.not_started.to_string(),
                    },
                );
                say(self.close, w.close);
                self.endless(false);
                self.place();
                // SAFETY: a button of this window
                unsafe { SetFocus(self.again) };
            }
        }
    }

    /// Everything to its place, at the size of this screen.
    fn place(&self) {
        let failed = self.failed.get();
        // SAFETY: all of these are parts of this window, and the drawing is given back
        unsafe {
            let dpi = GetDpiForWindow(self.window) as i32;
            let px = |n: i32| (n * dpi + 48) / 96;
            let mut inside = RECT::default();
            GetClientRect(self.window, &mut inside);
            let (wide, high) = (inside.right, inside.bottom);
            let put = |what: HWND, x: i32, y: i32, w: i32, h: i32, shown: bool| {
                SetWindowPos(what, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                ShowWindow(what, if shown { SW_SHOWNA } else { SW_HIDE });
            };
            let row = high - px(EDGE - 4) - px(BUTTON.1);
            put(self.heading, px(EDGE), px(20), wide - 2 * px(EDGE), px(30), true);
            let text = if failed { row - px(58) - px(8) } else { px(22) };
            put(self.text, px(EDGE), px(58), wide - 2 * px(EDGE), text, true);
            put(self.bar, px(EDGE), px(92), wide - 2 * px(EDGE), px(10), !failed);
            let canvas = GetDC(self.window);
            let before = SelectObject(canvas, self.fonts.get()[0]);
            let width = |b: HWND| {
                let (mut text, mut size) = ([0u16; 64], SIZE::default());
                let n = GetWindowTextW(b, text.as_mut_ptr(), 64);
                GetTextExtentPoint32W(canvas, text.as_ptr(), n, &mut size);
                px(BUTTON.0).max(size.cx + px(28))
            };
            let mut right = wide - px(EDGE);
            for (b, shown) in [(self.close, true), (self.again, failed)] {
                let w = width(b);
                put(b, right - w, row, w, px(BUTTON.1), shown);
                right -= w + px(8);
            }
            put(self.page, px(EDGE), row, width(self.page), px(BUTTON.1), failed);
            SelectObject(canvas, before);
            ReleaseDC(self.window, canvas);
            InvalidateRect(self.window, null(), 1);
        }
    }

    /// The letters Windows writes its own messages with, once more larger for the heading.
    fn letters(&self) {
        // SAFETY: Windows fills what is here and as large as it says; the old ones are not used any more
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let mut m = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..std::mem::zeroed() };
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, m.cbSize, (&raw mut m).cast(), 0, dpi);
            let small = CreateFontIndirectW(&m.lfMessageFont);
            let mut large = m.lfMessageFont;
            large.lfHeight = large.lfHeight * 3 / 2;
            large.lfWeight = FW_SEMIBOLD as i32;
            let large = CreateFontIndirectW(&large);
            for of in [self.heading, self.text, self.again, self.page, self.close] {
                SendMessageW(of, WM_SETFONT, if of == self.heading { large } else { small } as usize, 1);
            }
            for old in self.fonts.replace([small, large]) {
                DeleteObject(old);
            }
        }
    }

    /// Dark or light.
    fn colours(&self) {
        let dark = wants_dark();
        // SAFETY: all of these are parts of this window; the old brush is not used any more
        unsafe {
            DeleteObject(self.dark.replace(if dark { CreateSolidBrush(DARK.0) } else { null_mut() }));
            let on = i32::from(dark);
            DwmSetWindowAttribute(self.window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const on).cast(), 4);
            let look = wide("DarkMode_Explorer");
            for b in [self.again, self.page, self.close] {
                SetWindowTheme(b, if dark { look.as_ptr() } else { null() }, null());
            }
            // (Windows has no dark bar: a plain one in colours of its own)
            let none = wide("");
            SetWindowTheme(self.bar, if dark { none.as_ptr() } else { null() }, if dark { none.as_ptr() } else { null() });
            let of = |c: COLORREF| if dark { c as isize } else { CLR_DEFAULT as isize };
            SendMessageW(self.bar, PBM_SETBARCOLOR, 0, of(BAR));
            SendMessageW(self.bar, PBM_SETBKCOLOR, 0, of(BAR_REST));
            // (a plain one would have a bright edge)
            let edge = GetWindowLongPtrW(self.bar, GWL_EXSTYLE) & !(WS_EX_STATICEDGE as isize);
            SetWindowLongPtrW(self.bar, GWL_EXSTYLE, if dark { edge } else { edge | WS_EX_STATICEDGE as isize });
            SetWindowPos(self.bar, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            InvalidateRect(self.window, null(), 1);
        }
    }

    fn pressed(&self, button: i32) {
        match button {
            AGAIN if self.failed.get() => {
                self.begin();
                // SAFETY: a button of this window
                unsafe { SetFocus(self.close) };
            }
            // SAFETY: it is ours
            CLOSE => unsafe {
                load::STOPPED.store(true, Relaxed);
                DestroyWindow(self.window);
            },
            PAGE => {
                // SAFETY: the texts live until it is done
                unsafe { ShellExecuteW(self.window, wide("open").as_ptr(), wide(load::PAGE).as_ptr(), null(), null(), SW_SHOWNORMAL) };
            }
            _ => {}
        }
    }
}

/// What Windows tells the window.
unsafe extern "system" fn heard(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    // SAFETY: only `run` writes it, and what it points to stays until the program ends
    let me = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Window).as_ref() };
    // SAFETY: every message is answered as Windows describes it
    unsafe {
        match (message, me) {
            (WM_DESTROY, _) => PostQuitMessage(0),
            (TOLD, Some(me)) => me.told(*Box::from_raw(b as *mut Told)),
            (WM_COMMAND, Some(me)) => me.pressed((a & 0xffff) as i32),
            (WM_CLOSE, Some(me)) => me.pressed(CLOSE),
            // (Enter, if no button has the focus)
            (DM_GETDEFID, Some(me)) => return (DC_HASDEFID as isize) << 16 | if me.failed.get() { AGAIN } else { CLOSE } as isize,
            (WM_DPICHANGED, Some(me)) => {
                let to = &*(b as *const RECT);
                SetWindowPos(window, null_mut(), to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
                me.letters();
                me.place();
            }
            (WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE, Some(me)) if message != WM_THEMECHANGED => me.colours(),
            (WM_CTLCOLORSTATIC | WM_CTLCOLORBTN, Some(me)) => {
                let canvas = a as HDC;
                SetBkMode(canvas, TRANSPARENT as i32);
                if me.dark.get().is_null() {
                    SetTextColor(canvas, GetSysColor(COLOR_WINDOWTEXT));
                    return GetSysColorBrush(COLOR_WINDOW) as isize;
                }
                SetTextColor(canvas, DARK.1);
                return me.dark.get() as isize;
            }
            (WM_ERASEBKGND, Some(me)) => {
                let mut all = RECT::default();
                GetClientRect(window, &mut all);
                let dark = me.dark.get();
                FillRect(a as HDC, &all, if dark.is_null() { GetSysColorBrush(COLOR_WINDOW) } else { dark });
                return 1;
            }
            _ => return DefWindowProcW(window, message, a, b),
        }
    }
    0
}

pub fn run() {
    // (`WUSEL_LANG` as the program itself knows it, for tests)
    let told = std::env::var("WUSEL_LANG").ok().and_then(|l| words::by_code(&l));
    // SAFETY: only asks
    let w = told.unwrap_or_else(|| words::of(unsafe { GetUserDefaultUILanguage() }));
    std::thread::spawn(load::tidy_up);
    // SAFETY: made as Windows describes it; all texts live long enough, and `Window` stays for good
    let me = unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES });
        let instance = GetModuleHandleW(null());
        let class = wide("WuselEngineOnlineSetup");
        let icon = |metric| {
            let size = GetSystemMetrics(metric);
            LoadImageW(instance, 1 as _, IMAGE_ICON, size, size, 0)
        };
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(heard),
            hInstance: instance,
            hIcon: icon(SM_CXICON),
            hIconSm: icon(SM_CXSMICON),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        });
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let title = wide("Wusel Engine");
        let window = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), style, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, null_mut(), null_mut(), instance, null());
        if window.is_null() {
            return;
        }
        let part = |class: &str, text: &str, style: u32, id: i32| {
            CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | style, 0, 0, 0, 0, window, id as isize as HMENU, instance, null())
        };
        let button = |text, id, more: i32| part("BUTTON", text, WS_TABSTOP | more as u32, id);
        // (the order is that of the Tab key)
        let me = Box::leak(Box::new(Window {
            window,
            words: w,
            // SS_NOPREFIX: an "&" is an "&"
            heading: part("STATIC", w.title, 0x80, 0),
            text: part("STATIC", w.asking, 0x80, 0),
            bar: part("msctls_progress32", "", 0, 0),
            again: button(w.again, AGAIN, BS_DEFPUSHBUTTON),
            page: button(w.page, PAGE, BS_PUSHBUTTON),
            close: button(w.cancel, CLOSE, BS_PUSHBUTTON),
            fonts: Cell::new([null_mut(); 2]),
            dark: Cell::new(null_mut()),
            all: Cell::new(0),
            failed: Cell::new(false),
            started: RefCell::new(None),
        }));
        SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(me) as isize);
        SendMessageW(me.bar, PBM_SETRANGE32, 0, 1000);
        // to the middle of the screen the mouse is on
        let mut mouse = POINT::default();
        GetCursorPos(&mut mouse);
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY), &mut screen);
        let area = screen.rcWork;
        // (first onto it, so that its size is known)
        SetWindowPos(window, null_mut(), area.left, area.top, 100, 100, SWP_NOZORDER | SWP_NOACTIVATE);
        let dpi = GetDpiForWindow(window);
        let mut size = RECT { left: 0, top: 0, right: WIDTH * dpi as i32 / 96, bottom: HEIGHT * dpi as i32 / 96 };
        AdjustWindowRectExForDpi(&mut size, style, 0, 0, dpi);
        let (wide, high) = (size.right - size.left, size.bottom - size.top);
        SetWindowPos(window, null_mut(), (area.left + area.right - wide) / 2, (area.top + area.bottom - high) / 2, wide, high, SWP_NOZORDER | SWP_NOACTIVATE);
        me.letters();
        me.colours();
        me.begin();
        ShowWindow(window, SW_SHOWNORMAL);
        SetFocus(me.close);
        let mut message = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        me
    };
    // (nobody sees it any more; it only takes away what it brought when the setup is done)
    if let Some(mut setup) = me.started.take() {
        _ = setup.wait();
    }
    load::take_away();
}
