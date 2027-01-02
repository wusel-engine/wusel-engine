//! From the screen to the size of things.

use crate::{
    geom::{Rect, Sides},
    text::{Fonts, Style},
    theme::Theme,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Pixels.
    pub w: f32,
    pub h: f32,
    /// Pixels at the edges where nothing important may be: the camera of a
    /// phone, the rim some televisions cut off.
    pub safe: Sides,
    /// Pixels per millimetre, 0 if nobody knows.
    pub mm: f32,
    /// It can be touched: whatever is touched is at least 9 mm large.
    pub touch: bool,
    /// The player's own choice, 0.7 to 2.
    pub zoom: f32,
    /// Somebody sits before it with a mouse and wants to see much at once: everything is half as
    /// large, but no text smaller than [`NEAREST`].
    pub near: bool,
    /// Somebody sits at it: how much larger than usual the system shows
    /// everything here (1, 1.25, 2). A window larger than 1920 × 1080 then
    /// shows more rather than the same larger. 0: a television, or nobody
    /// knows.
    pub desk: f32,
}

/// A finger needs this much, in millimetres.
pub const FINGER: f32 = 9.0;
/// Text on a phone is at least this large, in millimetres (the size, not the
/// height of the letters).
const PHONE_TEXT: f32 = 2.2;
/// No text is smaller than this at 720 lines, whatever the theme says.
pub const SMALLEST: f32 = 18.0;
/// How much of what a large window has more than 1920 × 1080 goes into larger
/// letters at a desk, as a power: 31 pixels instead of 28 with 1440 lines, 36
/// with 2160.
const GROWS: f32 = 0.35;
/// The least text for somebody near it ([`Screen::near`]), up to 1080 lines.
pub const NEAREST: f32 = 12.0;

impl Screen {
    pub fn new(w: f32, h: f32) -> Screen {
        Screen { w, h, safe: Sides::default(), mm: 0.0, touch: false, zoom: 1.0, near: false, desk: 0.0 }
    }

    /// A television: some cut off the picture's edge.
    pub fn tv(self) -> Screen {
        Screen { safe: Sides::of(self.w * 0.035, self.h * 0.035), ..self }
    }

    /// Something to hold in both hands.
    pub fn touched(self, mm: f32) -> Screen {
        Screen { touch: true, mm, ..self }
    }

    pub fn zoomed(self, zoom: f32) -> Screen {
        Screen { zoom: zoom.clamp(0.7, 2.0), ..self }
    }

    /// As small as other programs on a desk ([`Screen::near`]). Where it is touched nothing changes.
    pub fn nearby(self) -> Screen {
        Screen { near: !self.touch, ..self }
    }

    /// Somebody sits at it, and the system shows everything this much larger.
    pub fn at_desk(self, scale: f32) -> Screen {
        Screen { desk: scale.max(1.0), ..self }
    }

    /// How large things are, compared with 1920 × 1080. A television shows the
    /// same larger; at a desk there is more to see on a larger screen.
    fn part(&self) -> f32 {
        let part = (self.w / 1920.0).min(self.h / 1080.0).max(0.1);
        if part <= 1.0 || self.desk <= 0.0 { part } else { part.powf(GROWS).max(self.desk).min(part) }
    }

    /// No text is smaller than this, in pixels. Whoever wants smaller letters
    /// gets them.
    pub fn least(&self) -> f32 {
        if self.near {
            return NEAREST * self.part().max(1.0);
        }
        (SMALLEST * 1.5 * self.part() * self.zoom.min(1.0)).max(SMALLEST)
    }

    /// Pixels per unit. Large screens show the same larger (or more, see
    /// [`desk`](Self::desk)); small ones show less instead of making it as small
    /// as themselves.
    pub fn unit(&self) -> f32 {
        let k = self.usual_unit();
        // (letters of 25 units are the small ones of most themes)
        if self.near { (k * 0.5).max(NEAREST / 25.0).min(k) } else { k }
    }

    /// For somebody who does not sit near.
    fn usual_unit(&self) -> f32 {
        let part = self.part();
        let mut k = if part < 1.0 { part.powf(0.55) } else { part };
        // (whoever holds it in the hands needs what they need)
        let zoom = if self.touch { self.zoom.max(1.0) } else { self.zoom };
        if self.touch && self.mm > 0.0 {
            k = k.max(self.mm * PHONE_TEXT / 26.0);
        }
        // with less than this no page has room for anything
        let most = (self.w / 780.0).min(self.h / 430.0).max(0.3);
        // text does not get smaller than `SMALLEST`, so nothing around it may
        let least = (SMALLEST / 28.0).min(most);
        k = k.max(least);
        (k * zoom).clamp(least, most.max(k))
    }

    pub fn area(&self) -> Rect {
        Rect::new(0.0, 0.0, self.w, self.h).inset(self.safe)
    }

    /// What a page on this screen has to know.
    pub fn room(&self, theme: &Theme) -> Room {
        let (a, k) = (self.area(), self.unit());
        let finger = if self.touch { (theme.target * k).round().max((FINGER * self.mm).ceil()) / k } else { 0.0 };
        Room { w: a.w / k, h: a.h / k, touch: self.touch, finger, fine: self.usual_unit() / k, least: self.least().ceil() / k, screen: Rect::new(-a.x / k, -a.y / k, self.w / k, self.h / k), named: None }
    }
}

/// What a page has to know about the screen to choose what to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Units inside the safe area.
    pub w: f32,
    pub h: f32,
    pub touch: bool,
    /// What a finger needs, 0 without touch.
    pub finger: f32,
    /// So many times as much as usual fits beside each other: more than 1 for somebody near it.
    pub fine: f32,
    /// No letters are smaller than this, whatever size is asked for ([`Screen::least`]).
    pub least: f32,
    /// The whole screen in units; the safe area begins at 0, 0.
    pub screen: Rect,
    /// Where the name of the program is painted behind this page ([`Theme::painted_name`]), as far as
    /// that is known.
    pub named: Option<Rect>,
}

impl Room {
    /// Somebody sits near and wants to see much at once ([`Screen::nearby`]).
    pub fn is_fine(&self) -> bool {
        self.fine > 1.2
    }
}

/// All sizes in pixels.
#[derive(Clone, Debug)]
pub struct Measures {
    pub k: f32,
    /// By `Role`.
    pub styles: [Style; 6],
    /// Least height of whatever can be pressed …
    pub target: f32,
    /// … and least width.
    pub finger: f32,
    pub gap: f32,
    pub bar: f32,
    /// Button pictures.
    pub hint: f32,
    pub area: Rect,
    pub screen: Rect,
}

impl Measures {
    pub fn new(s: &Screen, t: &Theme, fonts: &mut Fonts) -> Measures {
        let k = s.unit();
        // also while the screen is small and nothing is enlarged
        let least = s.least().ceil();
        let styles = std::array::from_fn(|i| {
            let x = &t.texts[i];
            let min = (x.min * k).round().max(least);
            Style {
                chain: fonts.chain(&x.fonts),
                strong: fonts.chain(&x.strong),
                size: (x.size * k).round().max(min),
                min,
                line: x.line,
                gap: x.gap,
                even_digits: x.even_digits,
            }
        });
        let finger = if s.touch && s.mm > 0.0 { (FINGER * s.mm).ceil() } else { 0.0 };
        Measures {
            k,
            styles,
            target: (t.target * k).round().max(finger),
            finger: (44.0 * k).round().max(finger),
            gap: (t.gap * k).round(),
            bar: (t.bar * k).round().max(4.0),
            hint: (42.0 * k).round(),
            area: s.area(),
            screen: Rect::new(0.0, 0.0, s.w, s.h),
        }
    }

    pub fn px(&self, units: f32) -> f32 {
        (units * self.k).round()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_screens_are_not_just_scaled_down() {
        assert_eq!(Screen::new(1920.0, 1080.0).unit(), 1.0);
        assert_eq!(Screen::new(3840.0, 2160.0).unit(), 2.0);
        let k = Screen::new(1280.0, 720.0).unit();
        assert!((0.79..0.81).contains(&k), "{k}");
        // where text cannot get smaller, its places don't either
        let k = Screen::new(640.0, 480.0).unit();
        assert!((28.0 * k).round() >= SMALLEST && 640.0 / k > 900.0, "{k}");
        // a phone of 6.7 inches
        let phone = Screen::new(2400.0, 1080.0).touched(15.5);
        assert!((1.3..1.5).contains(&phone.unit()), "{}", phone.unit());
        assert!(phone.zoomed(2.0).unit() > phone.unit() * 1.4);
        assert_eq!(phone.zoomed(0.8).unit(), phone.unit());
    }

    #[test]
    fn a_large_window_shows_more() {
        let theme = Theme::default();
        let at = |w: f32, h: f32, desk: f32| Screen::new(w, h).at_desk(desk);
        let letters = |s: Screen| 28.0 * s.unit();
        // nothing changes up to 1920 x 1080
        for (w, h) in [(1280.0, 720.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            assert_eq!((at(w, h, 1.0).unit(), at(w, h, 1.0).least()), (Screen::new(w, h).unit(), Screen::new(w, h).least()));
        }
        let (qhd, uhd) = (at(2560.0, 1440.0, 1.0), at(3840.0, 2160.0, 1.0));
        assert!((30.0..32.0).contains(&letters(qhd)) && (35.0..37.0).contains(&letters(uhd)), "{} {}", letters(qhd), letters(uhd));
        let room = uhd.room(&theme);
        assert!(room.w > 2900.0 && room.h > 1650.0, "{room:?}");
        // the system says how large letters have to be, but never larger than on a television
        assert_eq!((at(3840.0, 2160.0, 2.0).unit(), at(3840.0, 2160.0, 3.0).unit(), at(3840.0, 2160.0, 1.5).unit()), (2.0, 2.0, 1.5));
        // and the player
        assert!(uhd.zoomed(1.5).unit() > uhd.unit() * 1.49 && uhd.zoomed(0.8).unit() < uhd.unit() * 0.81);
        let small = at(1920.0, 1080.0, 1.0).zoomed(0.8);
        assert!((28.0 * small.unit()).round() >= small.least().ceil() && small.least() >= SMALLEST, "{}", small.least());
        assert!(28.0 * at(1280.0, 720.0, 1.0).zoomed(0.7).unit() >= SMALLEST - 0.1);
    }

    #[test]
    fn near_it_everything_is_half_as_large_and_can_still_be_read() {
        let near = |w, h| Screen::new(w, h).nearby();
        assert_eq!(near(3840.0, 2160.0).unit(), 1.0);
        assert_eq!(near(1920.0, 1080.0).unit(), 0.5);
        for (w, h) in [(1280.0, 720.0), (640.0, 360.0), (1024.0, 768.0)] {
            let (k, usual) = (near(w, h).unit(), Screen::new(w, h).unit());
            assert!(k <= usual && 25.0 * k >= NEAREST, "{w} x {h}: {k}");
        }
        let phone = Screen::new(2400.0, 1080.0).touched(15.5);
        assert_eq!(phone.nearby(), phone);
        let theme = Theme::default();
        assert_eq!((near(1920.0, 1080.0).room(&theme).fine, phone.room(&theme).fine), (2.0, 1.0));
    }
}
