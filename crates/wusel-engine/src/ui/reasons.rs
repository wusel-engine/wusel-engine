//! A line in the panel of a workshop: why it stands still, or how the last pieces of work went of
//! those who need some luck (`wusel_game::idle`).

use super::{Extra, Ui};
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::idle::Idle;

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
        let text = match g.why_idle(id) {
            Some(why) => self.reason(&why),
            None => {
                let runs = g.last_runs(id);
                if runs.is_empty() {
                    return;
                }
                let made = runs.iter().filter(|&&made| made).count();
                tr!("ui-last-runs", made = made as u32, nothing = (runs.len() - made) as u32)
            }
        };
        self.extras.push(Extra { wrap: true, ..Extra::label(rect, text) });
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
