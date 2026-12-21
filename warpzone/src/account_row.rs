//! The account row of the game set-up (warpzone-game.md §6: "one
//! controller, one player, one Warpzone account" — the first option of a
//! seat is its account). Cycles through this machine's accounts, then
//! *New account* and *Enter link code* (`warpzone_kit::accounts`); a name or
//! code is typed on the keyboard or on the on-screen keyboard drawn here
//! (clickable, so the controller's pointer and touch can type too).
//!
//! The chosen account becomes the one in play (`accounts::switch`: its
//! own savegames, progress and options) and the machine's current player;
//! its stored player settings for this game (the tribe) are applied right
//! away.

use wusel_engine::painter::{inside, Painter};
use wusel_engine::text::Align;
use serde_json::{json, Value};
use warpzone_kit::accounts::{
    AccountPicker, EntryInput, EntryKind, OskKey, PickerItem, PickerMode, PickerOptions, Selection,
};
use warpzone_kit::core_store::HomeAccounts;

/// Where the row sits (design pixels), and the on-screen keyboard.
const ROW: [f32; 4] = [430.0, 410.0, 290.0, 26.0];
const OSK: [f32; 2] = [140.0, 130.0];
const KEY: [f32; 2] = [34.0, 30.0];

pub struct AccountRow {
    store: HomeAccounts,
    picker: AccountPicker,
    /// Where the row is drawn (design pixels); compact: the label above.
    row: [f32; 4],
    compact: bool,
}

/// What the game applies after a change: the account's tribe, if stored.
pub struct Applied {
    pub tribe: Option<u8>,
}

impl AccountRow {
    pub fn new() -> AccountRow {
        let store = HomeAccounts::open();
        let picker = AccountPicker::new(
            &store,
            crate::wz::GAME_ID,
            PickerOptions {
                guest: false,
                initial: Some(crate::accounts::current()),
            },
            &[],
        );
        let row = AccountRow { store, picker, row: ROW, compact: false };
        // the shown account is the one we play with
        if let Some(id) = row.picker.current_account_id() {
            crate::accounts::switch(&id);
        }
        row
    }

    /// A narrow row at `r` with its label above (the multiplayer screen).
    pub fn compact_at(mut self, r: [f32; 4]) -> AccountRow {
        self.row = r;
        self.compact = true;
        self
    }

    /// The account's name (or the cycle entry) to show.
    pub fn label(&self) -> String {
        match self.picker.current() {
            PickerItem::Account(a) => a.name.clone(),
            PickerItem::Guest => ktr!("wz-account-guest"),
            PickerItem::EnterLinkCode => tr!("acct-link-code"),
            PickerItem::NewAccount => tr!("acct-new"),
        }
    }

    /// The player's name in the seat list.
    pub fn seat_name(&self) -> String {
        match self.picker.current() {
            PickerItem::Account(a) if !a.name.is_empty() => a.name.clone(),
            _ => tr!("acct-player"),
        }
    }

    pub fn typing(&self) -> bool {
        matches!(self.picker.mode(), PickerMode::Entry(_))
    }

    fn selected(&mut self, sel: Option<Selection>) -> Option<Applied> {
        let sel = sel?;
        let a = sel.account?;
        crate::accounts::switch(&a.id);
        crate::wz::set_account(Some(a.id.clone()));
        log::info!("account: {} ({})", a.name, a.id);
        let tribe = sel
            .settings
            .as_ref()
            .and_then(|s| s.get("tribe"))
            .and_then(Value::as_u64)
            .map(|t| t as u8);
        Some(Applied { tribe })
    }

    /// Left / right on the row.
    pub fn step(&mut self, forward: bool) -> Option<Applied> {
        let sel = if forward {
            self.picker.next(&self.store, &[])
        } else {
            self.picker.prev(&self.store, &[])
        };
        self.selected(sel)
    }

    /// The player picked a tribe: remembered with the account.
    pub fn save_tribe(&mut self, tribe: u8) {
        if let Err(e) = self.picker.save_settings(&mut self.store, &json!({ "tribe": tribe })) {
            log::info!("account settings: {e}");
        }
    }

    /// The game starts: the account goes to the top of the list.
    pub fn commit(&mut self) {
        self.picker.commit(&mut self.store);
    }

    /// Input while typing a name or code.
    pub fn input(&mut self, i: EntryInput) -> Option<Applied> {
        let sel = self.picker.entry_input(&mut self.store, i);
        self.selected(sel)
    }

    /// A click (design pixels). `None` = not ours; `Some(applied)` = taken.
    pub fn click(&mut self, x: f32, y: f32) -> Option<Option<Applied>> {
        if let PickerMode::Entry(e) = self.picker.mode() {
            let rows: Vec<Vec<OskKey>> = e.keyboard().rows().to_vec();
            let kb = e.keyboard().clone();
            for (r, keys) in rows.iter().enumerate() {
                for (c, k) in keys.iter().enumerate() {
                    if inside(Self::key_rect(r, c, *k, keys), x, y) {
                        let i = match k {
                            OskKey::Char(_) => EntryInput::Char(kb.char_of(*k).unwrap_or(' ')),
                            OskKey::Shift => EntryInput::Shift,
                            OskKey::Backspace => EntryInput::Backspace,
                            OskKey::Done => EntryInput::Done,
                        };
                        return Some(self.input(i));
                    }
                }
            }
            // a click elsewhere: cancel
            return Some(self.input(EntryInput::Cancel));
        }
        let [rx, ry, rw, rh] = self.row;
        if !inside([rx, ry, rw, rh], x, y) {
            return None;
        }
        let lx = if self.compact { rx } else { rx + 100.0 };
        if x < lx + 30.0 {
            return Some(self.step(false));
        }
        if x >= rx + rw - 30.0 {
            return Some(self.step(true));
        }
        // the value: open the entry on "New account" / "Enter link code"
        if !self.picker.activate() {
            return Some(self.step(true));
        }
        Some(None)
    }

    fn key_rect(r: usize, c: usize, k: OskKey, row: &[OskKey]) -> [f32; 4] {
        // wide keys for Shift, Backspace, Done; rows centred
        let width = |k: &OskKey| match k {
            OskKey::Char(_) => KEY[0],
            _ => KEY[0] * 2.0,
        };
        let total: f32 = row.iter().map(|k| width(k) + 4.0).sum();
        let mut x = OSK[0] + (520.0 - total) / 2.0;
        for k2 in &row[..c] {
            x += width(k2) + 4.0;
        }
        [x, OSK[1] + 70.0 + r as f32 * (KEY[1] + 4.0), width(&k), KEY[1]]
    }

    pub fn draw(&self, p: &mut Painter) {
        let [rx, ry, rw, rh] = self.row;
        p.rect([rx, ry - 1.0, rw, rh + 2.0], [0, 0, 0, 120]);
        let lx = if self.compact {
            p.line(&ktr!("wz-ui-account"), 3, [rx, ry - 26.0, rw, 24.0], Align::Left, true);
            rx
        } else {
            p.line(&tr!("acct-account"), 3, [rx + 8.0, ry, 92.0, rh], Align::Left, true);
            rx + 100.0
        };
        p.line("<", 1, [lx, ry, 30.0, rh], Align::Center, true);
        p.line(&self.label(), 3, [lx + 30.0, ry, rx + rw - lx - 60.0, rh], Align::Center, true);
        p.line(">", 1, [rx + rw - 30.0, ry, 30.0, rh], Align::Center, true);
        let PickerMode::Entry(e) = self.picker.mode() else {
            if let Some(err) = self.picker.error() {
                p.line(err, 10, [rx, ry + rh + 2.0, rw, 18.0], Align::Left, true);
            }
            return;
        };
        // the entry: what is typed, and the on-screen keyboard
        p.rect([OSK[0] - 10.0, OSK[1] - 10.0, 540.0, 260.0], [10, 8, 4, 235]);
        let title = tr!(match e.kind() {
            EntryKind::LinkCode => "acct-link-code-title",
            EntryKind::Name | EntryKind::Rename => "acct-name-title",
        });
        p.line(&title, 3, [OSK[0], OSK[1], 520.0, 24.0], Align::Left, true);
        p.rect([OSK[0], OSK[1] + 30.0, 520.0, 30.0], [0, 0, 0, 180]);
        p.line(&format!("{}_", e.text()), 1, [OSK[0] + 8.0, OSK[1] + 30.0, 504.0, 30.0], Align::Left, true);
        let kb = e.keyboard();
        let cur = kb.cursor();
        for (r, keys) in kb.rows().iter().enumerate() {
            for (c, k) in keys.iter().enumerate() {
                let kr = Self::key_rect(r, c, *k, keys);
                let hi = (r, c) == cur;
                p.rect(kr, if hi { [140, 110, 50, 240] } else { [60, 50, 30, 230] });
                let label = match k {
                    OskKey::Char(_) => kb.char_of(*k).map(String::from).unwrap_or_default(),
                    OskKey::Shift => tr!("acct-key-shift"),
                    OskKey::Backspace => tr!("acct-key-del"),
                    OskKey::Done => tr!("acct-key-ok"),
                };
                p.line(&label, 4, kr, Align::Center, true);
            }
        }
        if let Some(err) = self.picker.error() {
            p.line(err, 10, [OSK[0], OSK[1] + 222.0, 520.0, 18.0], Align::Left, true);
        }
    }
}
