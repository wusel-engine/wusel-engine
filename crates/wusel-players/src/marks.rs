// SPDX-License-Identifier: GPL-3.0-or-later

//! What allies show each other, on the small maps: a ring that grows around the place again
//! and again, in the colour of whoever shows it. The same for a place where the player is
//! attacked, in [`ATTACK`].

/// A place on a small map that is to be noticed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// As the rules of the game count.
    pub at: (u16, u16),
    pub color: [u8; 3],
    /// Seconds since it was made.
    pub age: f32,
    /// Only a dot, no ring.
    pub dot: bool,
}

/// The colour of an attack, and for how many seconds of the match it is shown: the games report
/// a fight that goes on again after this time.
pub const ATTACK: [u8; 3] = [255, 56, 32];
pub const ATTACK_LASTS: f32 = 30.0;

/// Seconds from one ring to the next.
const BEAT: f32 = 0.8;

impl Mark {
    pub fn dot(at: (u16, u16), color: [u8; 3]) -> Self {
        Self { at, color, age: 0.0, dot: true }
    }

    /// Rings grow: a small map with them is drawn again and again.
    pub fn is_moving(all: &[Self]) -> bool {
        all.iter().any(|m| !m.dot)
    }

    /// Draws it into a picture of RGBA pixels, around one of them. `round`: the picture goes on
    /// at its other edges. `scale`: 1 for small pictures.
    pub fn draw(&self, rgba: &mut [u8], (width, height): (u32, u32), [x, y]: [f32; 2], round: bool, scale: f32) {
        let part = (self.age / BEAT).fract();
        let radius = if self.dot { 0.0 } else { (2.0 + 6.0 * part) * scale };
        let reach = radius as i32 + 2;
        let (w, h) = (width as i32, height as i32);
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let far = (dx as f32).hypot(dy as f32);
                // (a dark edge outside, so that it is seen on every ground)
                let color = match far - radius {
                    d if self.dot => if d <= 0.8 * scale { self.color } else { continue },
                    d if d.abs() <= 0.8 || far < 1.5 * scale => self.color,
                    d if (0.8..1.8).contains(&d) => [0; 3],
                    _ => continue,
                };
                let (mut px, mut py) = (x as i32 + dx, y as i32 + dy);
                if round {
                    (px, py) = (px.rem_euclid(w.max(1)), py.rem_euclid(h.max(1)));
                }
                if (0..w).contains(&px) && (0..h).contains(&py) {
                    let i = (py * w + px) as usize * 4;
                    if let Some(p) = rgba.get_mut(i..i + 4) {
                        p.copy_from_slice(&[color[0], color[1], color[2], 255]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_stays_in_the_picture() {
        let mark = Mark { at: (0, 0), color: [255, 0, 0], age: 0.3, dot: false };
        for round in [false, true] {
            let mut rgba = vec![9u8; 20 * 10 * 4];
            mark.draw(&mut rgba, (20, 10), [0.0, 0.0], round, 1.0);
            assert_eq!(rgba[..4], [255, 0, 0, 255], "the middle");
            // its other side is on the opposite edge, or nowhere
            assert_eq!(rgba[19 * 4..20 * 4] != [9; 4], round);
        }
        mark.draw(&mut [], (0, 0), [5.0, 5.0], true, 1.0);
        mark.draw(&mut [], (0, 0), [5.0, 5.0], false, 2.0);
    }
}
