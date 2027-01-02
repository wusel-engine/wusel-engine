//! Text from the keyboard on the screen of a phone, for all pages and matches: which field it is
//! for, what was written, and that the field can be seen above it.
//!
//! The rules are in [`wusel_input::entry`], the system's side is a view of the app
//! (`Keyboard.java`). The pages keep their own fields free (`wusel_ui`); of a match the whole picture
//! goes up, so that no game has to care.

use crate::gpu::Gpu;
use crate::upscale::Upscale;
use crate::{Running, home};
use std::time::Instant;
use winit::event::WindowEvent;
use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};
use wusel_input::device::EventKind;
use wusel_input::entry::{Entry, Field, Keyboard, lift, pieces};

pub struct Entering {
    keyboard: Keyboard,
    /// The match is so many pixels higher than usual.
    up: f32,
    last: Instant,
    picture: Option<Upscale>,
}

impl Default for Entering {
    fn default() -> Self {
        Self { keyboard: Keyboard::default(), up: 0.0, last: Instant::now(), picture: None }
    }
}

impl Entering {
    /// The system has to be asked again soon: somebody writes, or its keyboard is on its way out.
    pub fn is_busy(&self) -> bool {
        self.keyboard.is_busy() || self.up > 0.0
    }

    /// The match is so many pixels higher than usual.
    pub fn up(&self) -> f32 {
        self.up
    }

    /// Where the match is to be drawn if it is higher than usual: then [`Self::show`] it.
    pub fn picture(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Option<wgpu::TextureView> {
        if self.up <= 0.0 {
            self.picture = None;
            return None;
        }
        Some(self.picture.get_or_insert_with(|| Upscale::new(gpu, format)).target(gpu, size))
    }

    pub fn show(&self, gpu: &Gpu, frame: &wgpu::TextureView, size: (u32, u32)) {
        if let Some(p) = &self.picture {
            p.present_higher(gpu, frame, size, self.up);
        }
    }
}

/// People see the match, and nothing over it.
fn in_match(r: &Running) -> bool {
    (r.table.is_some() || r.scene.is_some()) && !home::over::is_open(r) && r.video.is_none() && r.notice.is_none()
}

/// The field somebody writes in.
pub(crate) fn field(r: &Running) -> Option<Field> {
    if home::over::is_open(r) {
        return home::over::pages(r)?.entry();
    }
    if let Some(t) = &r.table {
        return t.entry();
    }
    if let Some(sc) = &r.scene {
        // (the first view has the keyboard)
        let area = r.layout().views[0];
        let k = if r.is_split() { crate::upscale::factor(area[3]) } else { r.scale };
        let own = sc.entry().map(|f| Field { at: f.at.map(|at| at.map(|y| area[1] as f32 + y * k)), ..f });
        return own.or_else(|| r.beside.as_ref()?.play.entry());
    }
    r.home.as_ref()?.entry()
}

/// Once per picture. What was written since the last one, to be given to the window.
pub fn follow(r: &mut Running) -> Option<String> {
    let seconds = std::mem::replace(&mut r.entering.last, Instant::now()).elapsed().as_secs_f32().min(0.1);
    let field = field(r);
    if field.is_none() && !r.entering.is_busy() {
        return None;
    }
    let before = (r.entering.keyboard.covered(), r.entering.up);
    let (order, written) = r.entering.keyboard.step(field.as_ref(), system::said(), seconds);
    if let Some(o) = order {
        system::tell(&o);
    }
    let covered = r.entering.keyboard.covered();
    if let Some(h) = home::over::pages_mut(r) {
        h.covered(covered);
    }
    if let Some(h) = r.home.as_mut() {
        h.covered(covered);
    }
    let free = r.config.height.saturating_sub(covered) as f32;
    let at = field.and_then(|f| f.at).filter(|_| covered > 0 && in_match(r));
    let to = at.map_or(0.0, |at| lift(&[at], 0.0, 0.0, free));
    let near = r.entering.up + (to - r.entering.up) * (1.0 - (-18.0 * seconds).exp());
    r.entering.up = if (to - near).abs() < 1.0 { to } else { near };
    if before != (covered, r.entering.up) || !written.is_empty() {
        r.window.request_redraw();
    }
    (!written.is_empty()).then_some(written)
}

/// Where a pointer or finger is in the match.
pub fn on_match(r: &Running, mut event: WindowEvent) -> WindowEvent {
    let up = f64::from(r.entering.up);
    if up > 0.0 && in_match(r) {
        match &mut event {
            WindowEvent::CursorMoved { position, .. } => position.y += up,
            WindowEvent::Touch(t) => t.location.y += up,
            _ => {}
        }
    }
    event
}

/// For the fields of Settlers IV.
pub fn write(r: &mut Running, text: &str) {
    for piece in pieces(text) {
        let Some(sc) = r.scene.as_mut() else { return };
        let code = match &piece {
            EventKind::Text(t) => {
                if !sc.ui.type_text(t) {
                    sc.net.key(&mut sc.session, PhysicalKey::Unidentified(NativeKeyCode::Unidentified), Some(t));
                }
                continue;
            }
            EventKind::Entry(Entry::Erase) => KeyCode::Backspace,
            EventKind::Entry(Entry::Done) => KeyCode::Enter,
            EventKind::Entry(Entry::Closed) => KeyCode::Escape,
            // (everything is written at the end here)
            _ => continue,
        };
        if let Some(event) = sc.ui.edit_key(code) {
            crate::ui_event(r, event);
        } else if code == KeyCode::Escape {
            sc.net.put_aside();
        } else {
            sc.net.key(&mut sc.session, PhysicalKey::Code(code), None);
        }
    }
    r.window.request_redraw();
}

#[cfg(target_os = "android")]
use crate::android::keyboard as system;

/// No keyboard of the system's: nothing is said.
#[cfg(not(target_os = "android"))]
mod system {
    use wusel_input::entry::{Order, Said};

    pub fn said() -> Option<Said> {
        None
    }

    pub fn tell(_: &Order) {}
}
