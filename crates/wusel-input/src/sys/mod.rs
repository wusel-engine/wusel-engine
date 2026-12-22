//! The real devices of each system. Why which way: see the crate's
//! documentation.

#[cfg(all(target_os = "android", feature = "winit"))]
pub mod android;
#[cfg(all(target_os = "linux", feature = "system"))]
pub mod devinput;
#[cfg(all(not(target_os = "android"), feature = "system"))]
mod pads;
#[cfg(all(target_os = "linux", feature = "system"))]
pub mod xmice;

#[cfg(feature = "system")]
pub use open::{System, several_mice_support};

#[cfg(feature = "system")]
mod open {
    use crate::devices::{Handle, Raw, Rumble, SeveralMice};

    /// What is open right now.
    #[derive(Default)]
    pub struct System {
        #[cfg(not(target_os = "android"))]
        pads: Option<super::pads::Pads>,
        #[cfg(target_os = "linux")]
        mice: Option<Mice>,
    }

    #[cfg(target_os = "linux")]
    enum Mice {
        X(Box<super::xmice::XMice>),
        Dev(super::devinput::DevMice),
    }

    /// winit's own choice: Wayland when it is there, else X11.
    #[cfg(target_os = "linux")]
    fn wayland() -> bool {
        ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].iter().any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))
    }

    pub fn several_mice_support() -> SeveralMice {
        #[cfg(target_os = "linux")]
        {
            if wayland() {
                return super::devinput::DevMice::allowed();
            }
            if super::xmice::XMice::open(None, false).is_ok() { SeveralMice::Yes } else { SeveralMice::No }
        }
        // the window's raw input names the mouse (`Devices::device_event`)
        #[cfg(windows)]
        return if cfg!(feature = "winit") { SeveralMice::Yes } else { SeveralMice::No };
        #[cfg(not(any(target_os = "linux", windows)))]
        SeveralMice::No
    }

    impl System {
        #[cfg(not(target_os = "android"))]
        pub fn set_pads(&mut self, on: bool) {
            if !on {
                self.pads = None;
            } else if self.pads.is_none() {
                self.pads = super::pads::Pads::open();
            }
        }

        /// Controllers come with the window's input (`sys::android`).
        #[cfg(target_os = "android")]
        pub fn set_pads(&mut self, _on: bool) {}

        pub fn open_mice(&mut self) -> bool {
            #[cfg(target_os = "linux")]
            {
                if self.mice.is_some() {
                    return true;
                }
                self.mice = if wayland() {
                    super::devinput::DevMice::open().map(Mice::Dev)
                } else {
                    super::xmice::XMice::open(None, false)
                        .map_err(|e| log::warn!("one pointer for all mice: {e}"))
                        .ok()
                        .map(|m| Mice::X(Box::new(m)))
                };
                self.mice.is_some()
            }
            #[cfg(not(target_os = "linux"))]
            {
                several_mice_support() == SeveralMice::Yes
            }
        }

        pub fn close_mice(&mut self) {
            #[cfg(target_os = "linux")]
            {
                self.mice = None;
            }
        }

        pub fn poll(&mut self, out: &mut Vec<(Handle, Raw)>) {
            #[cfg(not(target_os = "android"))]
            if let Some(p) = &mut self.pads {
                p.poll(out);
            }
            #[cfg(target_os = "linux")]
            match &mut self.mice {
                Some(Mice::X(m)) => m.poll(out),
                Some(Mice::Dev(m)) => m.poll(out),
                None => {}
            }
            let _ = out;
        }

        pub fn rumble(&mut self, pad: u64, r: Rumble) {
            #[cfg(not(target_os = "android"))]
            if let Some(p) = &mut self.pads {
                p.rumble(pad, r);
            }
            #[cfg(target_os = "android")]
            let _ = (pad, r);
        }
    }
}
