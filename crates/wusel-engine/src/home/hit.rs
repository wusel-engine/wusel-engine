// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody at the match that `play` has shown (`home::script`): the pointer and keys, a finger,
//! signals of any player.

use anyhow::{Context, Result, bail};
use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};
use wusel_input::chord::{Chord, Input};
use wusel_input::device::{EventKind, KEYBOARD, MOUSE, MouseButton};
use wusel_input::key::{Key, Mods};
use wusel_match::Order;
use wusel_match::signals::Signal;

use crate::keys::{Keys, Rules};
use crate::scene::{self, Scene};
use crate::scene::hand::Pressed;
use crate::session::Session;
use crate::table::Play;

const HELD: [(Mods, Key); 3] = [(Mods::SHIFT, Key::ShiftLeft), (Mods::CTRL, Key::ControlLeft), (Mods::ALT, Key::AltLeft)];

fn chord(name: &str) -> Result<(Chord, Input)> {
    let c = Chord::parse(name).with_context(|| format!("no key {name}"))?;
    Ok((c, c.input))
}

/// `at`: pixels of the window.
pub fn at_table(t: &mut Play, name: &str, (x, y): (f32, f32)) -> Result<()> {
    let (c, input) = chord(name)?;
    let d = t.devices().context("nobody plays")?;
    let key = |key: Key, down| EventKind::Key { key, ch: key.us_char(), down, repeat: false };
    let held = || HELD.iter().filter(|h| c.mods.has(h.0)).map(|h| h.1);
    d.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
    held().for_each(|k| d.window(KEYBOARD, key(k, true)));
    // (what a window gives the table first)
    let ours = matches!(input, Input::Key(k) if t.cheat_key(k, k.us_char()));
    let d = t.devices().context("nobody plays")?;
    for down in [true, false] {
        match input {
            Input::Key(_) if ours => {}
            Input::Key(k) => d.window(KEYBOARD, key(k, down)),
            Input::Mouse(button) => d.window(MOUSE, EventKind::Button { button, down }),
            _ => bail!("neither a key nor a mouse button: {name}"),
        }
    }
    held().for_each(|k| d.window(KEYBOARD, key(k, false)));
    Ok(())
}

/// `at`: pixels of the view.
pub fn at_scene(sc: &mut Scene, name: &str, at: (f32, f32), size: (u32, u32)) -> Result<()> {
    let (c, input) = chord(name)?;
    sc.cursor = at;
    sc.ui.mouse_move(at.0, at.1);
    let held = scene::hand::Mods::new(c.mods.has(Mods::SHIFT), c.mods.has(Mods::CTRL), c.mods.has(Mods::ALT));
    sc.ui.beside_held = None;
    if let Input::Key(k) = input && Mods::of(k) != Mods::NONE {
        if crate::options::on("held_help") {
            let keys = Keys::new(Rules::now(crate::options::on("game_speed")), &super::controls::read());
            crate::hands::show_held(sc, &keys, c.mods.with(Mods::of(k)), &Default::default());
        }
        return Ok(());
    }
    if let Input::Mouse(button) = input {
        if button == MouseButton::Right { sc.right_click(at.0, at.1, size, held) } else { click(sc, at, size, held) }
        return Ok(());
    }
    if input == Input::Key(Key::Space) {
        sc.tell_script(wusel_game::screen::News::Space);
    }
    if input == Input::Key(Key::F8) && sc.cheat_key(winit::keyboard::KeyCode::F8, held, false) {
        return Ok(());
    }
    let keys = Keys::new(Rules::now(crate::options::on("game_speed")), &super::controls::read());
    // (a key also is what is written on it)
    let written = if let Input::Key(k) = input { k.us_char().map(Input::Char) } else { None };
    let actions = keys.pressed(&[Some(input), written].into_iter().flatten().collect::<Vec<_>>(), c.mods, false);
    println!("{name}: {actions:?}");
    for a in actions {
        if let Pressed::Event(e) = sc.act(&keys, a) {
            crate::debug_ui_event(sc, Some(e));
        }
    }
    Ok(())
}

fn click(sc: &mut Scene, at: (f32, f32), size: (u32, u32), held: scene::hand::Mods) {
    if sc.signal_chosen(at.0, at.1) || sc.minimap_click(at.0, at.1) {
    } else if sc.ui.covers(at.0, at.1) {
        for e in [sc.ui.click(at.0, at.1), sc.ui.mouse_up(at.0, at.1)] {
            crate::debug_ui_event(sc, e);
        }
    } else if !sc.ui.close_counters() {
        sc.click(at.0, at.1, size, held, None);
    }
}

/// `stays`: the finger is not lifted again.
pub fn finger_at_table(t: &mut Play, (x, y): (f32, f32), stays: bool) {
    for phase in [TouchPhase::Started, TouchPhase::Ended].into_iter().take(if stays { 1 } else { 2 }) {
        let location = winit::dpi::PhysicalPosition::new(x.into(), y.into());
        t.window_event(&WindowEvent::Touch(Touch { device_id: DeviceId::dummy(), phase, location, force: None, id: 1 }));
    }
}

pub fn finger_at_scene(sc: &mut Scene, at: (f32, f32), size: (u32, u32), stays: bool) {
    sc.touch_ui = true;
    sc.lay_fingers();
    let mut on_button = |phase| {
        let location = winit::dpi::PhysicalPosition::new(at.0.into(), at.1.into());
        sc.press_button(&Touch { device_id: DeviceId::dummy(), phase, location, force: None, id: 1 })
    };
    let begun = on_button(TouchPhase::Started);
    if stays {
        return;
    }
    if on_button(TouchPhase::Ended) == Some(Some(crate::fingers::Key::Minute)) {
        sc.skip_minute();
    }
    if begun.is_none() {
        sc.ui.mouse_move(at.0, at.1);
        click(sc, at, size, Default::default());
    }
}

/// A signal so many nodes away from the middle of what the first person sees.
pub fn signal_at_table(t: &mut Play, player: u8, name: &str, by: (i32, i32)) -> Result<()> {
    let area = t.views().first().context("nobody looks at the land")?.area.map(|v| v as f32);
    let (x, y) = t.node_at(0, area[0] + area[2] / 2.0, area[1] + area[3] / 2.0).context("no land in the middle")?;
    let Order::Signal { signal, at } = order(name, (i32::from(x) + by.0, i32::from(y) + by.1))? else { return Ok(()) };
    let me = t.seats.first().and_then(|s| s.player).unwrap_or(player);
    let at = t.session.running().place_for_all(me, at);
    if let Session::Replay(v) = &mut t.session {
        v.point(player.into(), signal, at);
    }
    t.session.command(player, Order::Signal { signal, at });
    Ok(())
}

pub fn signal_at_scene(sc: &mut Scene, player: u8, name: &str, by: (i32, i32), (w, h): (u32, u32)) -> Result<()> {
    let at = sc.pick(w as f32 / 2.0, h as f32 / 2.0, w, h).context("no land in the middle")?;
    let order = order(name, (at.x + by.0, at.y + by.1))?;
    if let (Session::Replay(v), &Order::Signal { signal, at }) = (&mut sc.session, &order) {
        v.point(player.into(), signal, at);
    }
    sc.session.command(player, order);
    Ok(())
}

fn order(name: &str, at: (i32, i32)) -> Result<Order> {
    let signal = match name {
        "look" => Signal::Look,
        "attack" => Signal::Attack,
        "help" => Signal::Help,
        _ => bail!("no signal {name}"),
    };
    let part = |v: i32| u16::try_from(v).context("outside of the land");
    Ok(Order::Signal { signal, at: [part(at.0)?, part(at.1)?] })
}
