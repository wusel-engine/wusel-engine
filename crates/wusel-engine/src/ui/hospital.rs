//! The button for the working area on the page of a finished hospital (the option `healer_area`).
//! In The Settlers IV only its building site has one, though what is set there counts as long as
//! the house stands: whoever forgets it can never say again whom the healer shall call.

use wusel_formats::guidat::GuiDat;

/// The page of houses that make nothing, and that of the huts whose people work outside.
const PAGE: usize = 15;
const HUTS: usize = 18;
/// The button of the latter; its place is free on the former.
const BUTTON: u16 = 1084;

pub(super) fn add(dat: &mut GuiDat) {
    let huts = dat.containers.get(HUTS).and_then(Option::as_ref);
    let Some(button) = huts.and_then(|c| c.controls.iter().find(|k| k.id == BUTTON)).cloned() else { return };
    if let Some(page) = dat.containers.get_mut(PAGE).and_then(Option::as_mut) {
        page.controls.push(button);
    }
}

/// Whether a page may have such a button.
pub(super) fn has_button(page: usize) -> bool {
    page != PAGE || crate::options::on("healer_area")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All peoples have the button's place free (with the installed game only).
    #[test]
    fn it_lies_on_nothing() {
        let Some(dir) = wusel_formats::install::find() else { return };
        for file in ["GUISetRomans.DAT", "GUISetVikings.DAT", "GUISetMayas.DAT", "GUISetTrojans.DAT"] {
            let Some(path) = wusel_formats::text::find_ci(&dir.join("Menu"), file) else { continue };
            let mut dat = GuiDat::open(&path).unwrap();
            let before = dat.containers[PAGE].as_ref().unwrap().controls.len();
            add(&mut dat);
            let all = &dat.containers[PAGE].as_ref().unwrap().controls;
            assert_eq!(all.len(), before + 1, "{file}");
            let (own, others) = all.split_last().unwrap();
            let apart = |a: (u16, u16), b: (u16, u16)| a.0 + a.1 <= b.0 || b.0 + b.1 <= a.0;
            for k in others {
                // (the figure of the healer ends in the row where the button begins, as on the other page)
                let is_figure = k.width == 20 && k.height == 45;
                let free = apart((own.x, own.width), (k.x, k.width)) || apart((own.y, own.height), (k.y, k.height));
                assert!(free || is_figure, "{file}: {} at {}, {}", k.id, k.x, k.y);
            }
        }
    }
}
