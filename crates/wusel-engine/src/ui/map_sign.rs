//! The sign on the stone beside the small map that shows it larger (the option `large_map`): the
//! large magnifier of the view below the panel.

use super::{Ui, tables};
use crate::painter::own_control;
use wusel_formats::guidat::GuiDat;

/// A control that the game's files do not have.
pub(super) const SIGN: u16 = 60_011;
/// In the middle between the two buttons at the left and the slanting frame of the small map.
const PLACE: [u16; 4] = [43, 25, 30, 30];

pub(super) fn add(dat: &mut GuiDat) {
    let nearest = tables::WINDOW_ZOOMS[2].0;
    let window = dat.containers.get(tables::WINDOW).and_then(Option::as_ref);
    let Some(k) = window.and_then(|c| c.controls.iter().find(|k| k.id == nearest)) else { return };
    let sign = own_control(SIGN, PLACE, 0, (k.image, k.pressed_image));
    if let Some(map) = dat.containers.get_mut(0).and_then(Option::as_mut) {
        map.controls.push(sign);
    }
}

impl Ui {
    /// Whether the sign is there.
    pub fn map_sign(&mut self, there: bool) {
        if let Some(sign) = self.ctl(0, SIGN).filter(|s| s.hidden == there || s.tip.is_none()) {
            sign.hidden = !there;
            sign.tip = Some(tr!("ui-large-map"));
        }
    }
}
