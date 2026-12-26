//! Lines in the panel of a workshop: how much of the work brings something for those who need some
//! luck, and why it stands still (`wusel_game::idle`). The hint tells about the last pieces of work.

use super::{Extra, Ui};
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::idle::Idle;
use wusel_game::production::mine_kind;

/// How much of the work brought something, in percent; nothing before anybody has worked.
fn efficiency(runs: &[bool]) -> Option<u32> {
    let made = runs.iter().filter(|&&made| made).count();
    (!runs.is_empty()).then(|| (made * 100 / runs.len()) as u32)
}

/// White, yellow or red.
fn letters(percent: u32) -> u8 {
    match percent {
        0..30 => 13,
        30..70 => 12,
        _ => 11,
    }
}

impl Ui {
    /// The panel `c` of the building `id`.
    pub(super) fn update_reason(&mut self, g: &Game, id: Id, c: usize) {
        // (between what is needed and what is made; the others have more room)
        let top = match c {
            15 | 18 => 190.0,
            19 | 20 | 21 | 24 => 228.0,
            _ => return,
        };
        if !crate::options::on("workshop_reasons") {
            return;
        }
        let Some(page) = self.container(c) else { return };
        let rect = [f32::from(page.x) + 12.0, f32::from(page.y) + top, 182.0, 28.0];
        let [x, y, w, h] = rect;
        let reason = g.why_idle(id).map(|why| self.reason(&why));
        // (mines have the original's number above)
        let is_mine = g.entities.building(id).is_some_and(|b| mine_kind(b.btype).is_some());
        let runs = g.last_runs(id);
        let Some(percent) = efficiency(&runs) else {
            self.extras.extend(reason.map(|text| Extra { wrap: true, ..Extra::label(rect, text) }));
            return;
        };
        let made = runs.iter().filter(|&&made| made).count() as u32;
        let mut tip = tr!("ui-last-runs", n = runs.len() as u32, made = made, nothing = runs.len() as u32 - made);
        if let Some(reason) = &reason {
            tip = format!("{tip} {reason}");
        }
        let tip = Some(tip);
        let half = h / 2.0;
        let below = if is_mine { rect } else { [x, y + half, w, half] };
        if !is_mine {
            let line = tr!("ui-efficiency", percent = percent);
            self.extras.push(Extra { center: true, font: letters(percent), tip: tip.clone(), ..Extra::label([x, y, w, half], line) });
        }
        // (without a reason the hint is there all the same)
        let text = reason.unwrap_or_default();
        let text = if is_mine { text } else { self.shortened(&text, 9, w - 6.0) };
        self.extras.push(Extra { wrap: is_mine, center: true, tip, ..Extra::label(below, text) });
    }

    fn reason(&self, why: &Idle) -> String {
        let key = match why {
            Idle::NoTool(tool) => {
                let name = self.good_name(*tool);
                return tr!("ui-why-no-tool", good = &name);
            }
            Idle::NoGoods(goods) => {
                let names: Vec<String> = goods.iter().map(|&g| self.good_name(g)).collect();
                return tr!("ui-why-missing", goods = &names.join(", "));
            }
            Idle::Stopped => "ui-why-stopped",
            Idle::NoWorker => "ui-why-no-worker",
            Idle::NoCarrier => "ui-why-no-carrier",
            Idle::Hungry => "ui-why-no-food",
            Idle::NoRoom => "ui-why-full",
            Idle::Enough => "ui-why-target",
            Idle::NothingFound => nothing_for(self.snap.ctx.btype),
            Idle::Empty => "ui-why-empty",
            Idle::NoOrders => "ui-why-no-orders",
            Idle::NoPatients => "ui-why-no-patients",
        };
        tr!(key)
    }
}

/// What is not there for whoever works in such a building.
fn nothing_for(btype: u16) -> &'static str {
    use wusel_game::ids::building;
    match btype {
        building::WOODCUTTERHUT => "ui-why-no-trees",
        building::STONECUTTERHUT => "ui-why-no-stones",
        building::WATERWORKHUT => "ui-why-no-water",
        building::FISHERHUT => "ui-why-no-fish",
        building::HUNTERHUT => "ui-why-no-game",
        _ => "ui-why-nothing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_of_the_work_that_brought_something() {
        assert_eq!(efficiency(&[]), None);
        assert_eq!(efficiency(&[false]), Some(0));
        assert_eq!(efficiency(&[true, false, true, true, false]), Some(60));
        assert_eq!([0, 29, 30, 69, 70, 100].map(letters), [13, 13, 12, 12, 11, 11]);
    }
}
