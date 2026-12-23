// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the script of a scenario tells its player.

use super::Page;
use super::rich::rich;
use crate::act::Act;
use crate::ask::Ask;
use crate::node::*;

/// Between the text and the window's edge.
const AROUND: f32 = 40.0;
/// Of the title, the buttons and what is between them.
const OTHER: f32 = 80.0;

pub fn story(ask: &Ask, number: u32) -> Option<Page> {
    let script = ask.state.script.as_ref()?;
    let tale = script.tale.as_ref().filter(|t| t.number == number && ask.player == Some(script.player))?;
    let width = (tale.width as f32 - AROUND).max(160.0);
    let height = (tale.height as f32 - OTHER).max(60.0);
    let body = scroll(height, rich(Some(ask), &ask.spoken(&tale.text), width).least(width, 0.0));
    let read = |leave: bool| Act::Told { tale: number, leave };
    let mut buttons = vec![spring(), word_button(ask.t("OK")).least(120.0, 28.0).act(read(false)), spring()];
    if tale.next {
        // (the page after the match offers the next one)
        buttons[1].tip = Some(Box::new(text(ask.t("Continue playing this mission"))));
        buttons.extend([word_button(ask.t("Main Menu")).least(120.0, 28.0).act(read(true)).tip(ask.t("Return to the main menu")), spring()]);
    }
    let all = column(8.0, vec![plate(BROWN, body).wide(), row(4.0, buttons).wide()]);
    Some(Page::new(super::plain(&ask.spoken(&tale.title)), all))
}
