//! Keys, mouse buttons and controllers in a match of Settlers IV: what is pressed becomes
//! what the player has chosen for it (`keys`), and that is done here.

use crate::keys::{Hand, Keys, Rules, Start, held};
use crate::scene::Scene;
use crate::scene::hand::{Mods, Pressed};
use crate::ui::zoom::Reach;
use wusel_game::screen::News;
use crate::{DEBUG_BUILDINGS, Running, debug_building, game_escape, home, install, options, outside, quick_load, quick_save, savegame, screenshot, session, toggle_fullscreen, ui_event};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use wusel_input::action::Action;
use wusel_input::chord::{Dir, Input};
use wusel_input::key;
use wusel_input::window::{key_inputs, mouse_button, pressed};

/// A click may move so many pixels.
const SLOP: f64 = 6.0;
/// So many pixels the mouse may move before the map goes with it.
const STILL: f64 = 4.0;
/// The map moves so far with each press of a key (screen pixels).
const STEP: f32 = 200.0;
/// Whoever holds a key that shows something so long wants to see it only while they hold it.
const LOOK: std::time::Duration = std::time::Duration::from_millis(400);

/// Whoever holds Ctrl and the like so long and does nothing with it looks for what there is.
const WONDERS: std::time::Duration = std::time::Duration::from_millis(900);

/// What a button, or a key in its place, began and goes on until it is let go.
#[derive(Clone, Debug)]
pub struct Begun {
    input: Input,
    start: Start,
    from: (f64, f64),
    /// A finger or a controller holds it.
    fixed: bool,
    /// The map has moved with it.
    moved: bool,
    /// What a key shows since then.
    shows: Option<(Action, std::time::Instant)>,
}

impl Begun {
    /// What it showed goes again when it was held.
    fn looked(&self) -> Option<Action> {
        self.shows.filter(|s| s.1.elapsed() >= LOOK).map(|s| s.0)
    }
}

/// Where a hand began that drags the map with the mouse.
pub(crate) fn drags(begun: &[Begun]) -> Option<(f64, f64)> {
    begun.iter().find(|b| b.start.drag && b.moved && !b.fixed).map(|b| b.from)
}

pub(crate) fn has_moved(begun: &[Begun]) -> bool {
    begun.iter().any(|b| b.start.drag && b.moved)
}

/// The pointer went there: the map goes with it, if it is dragged. True: the pointer itself
/// stays where the hand began.
pub(crate) fn drag(r: &mut Running, to: (f64, f64)) -> bool {
    let (Some(last), Some(sc)) = (r.drag, r.scene.as_mut()) else { return false };
    let by = (to.0 - last.0, to.1 - last.1);
    let mut mouse = false;
    if let Some(b) = r.begun.iter_mut().find(|b| b.start.drag) {
        if !b.moved && !b.fixed && by.0.abs().max(by.1.abs()) <= STILL {
            return false;
        }
        (b.moved, mouse) = (true, !b.fixed);
        if mouse {
            (r.cursor, sc.cursor) = (b.from, (b.from.0 as f32, b.from.1 as f32));
        }
    }
    // the view goes the way of the mouse, or the land does
    let way = if mouse && !options::on("drag_land") { 1.0 } else { -1.0 };
    sc.camera.center[0] += way * by.0 as f32 / sc.camera.zoom;
    sc.camera.center[1] += way * by.1 as f32 / sc.camera.zoom;
    r.drag = Some(to);
    r.window.request_redraw();
    mouse
}

/// The player's keys, made again when options or keys changed.
#[derive(Default)]
pub struct Known {
    keys: Option<(u32, bool, Keys)>,
    /// Which keys are held that change what others do, since when, and whether one was used.
    held: Option<(key::Mods, std::time::Instant, bool)>,
    /// What is written on the keys, as far as they have been pressed.
    labels: key::Labels,
}

fn mods(r: &Running) -> key::Mods {
    held(r.shift, r.ctrl, r.alt)
}

impl Known {
    pub fn keys(&self) -> Option<&Keys> {
        self.keys.as_ref().map(|k| &k.2)
    }

    /// Something was done with what is held.
    fn used(&mut self) {
        if let Some(h) = &mut self.held {
            h.2 = true;
        }
    }
}

/// Shift, Ctrl or Alt went down or up.
pub(crate) fn mods_changed(r: &mut Running) {
    let now = mods(r);
    let before = r.known.held.filter(|_| now != key::Mods::NONE);
    // (what is there already goes on with one more of them)
    let since = before.map(|h| h.1).filter(|t| t.elapsed() >= WONDERS).unwrap_or_else(std::time::Instant::now);
    r.known.held = (now != key::Mods::NONE).then_some((now, since, before.is_some_and(|h| h.2)));
}

/// Shows what goes with the keys that are held, once they have been held for a while.
pub(crate) fn explain_held(r: &mut Running) {
    let held = r.known.held.filter(|h| !h.2 && h.1.elapsed() >= WONDERS).map(|h| h.0);
    let free = r.begun.is_empty() && !r.is_split() && !home::over::is_open(r) && options::on("held_help");
    let Some(sc) = r.scene.as_mut() else { return };
    let Some(mods) = held.filter(|_| free && !sc.wants_text() && !sc.only_land) else { return sc.ui.beside_held = None };
    if sc.ui.beside_held.as_ref().is_some_and(|b| b.mods == mods) {
        return;
    }
    let known = keys(r).clone();
    if let Some(sc) = r.scene.as_mut() {
        show_held(sc, &known, mods, &r.known.labels);
    }
}

/// What goes with these keys now stands in a corner of the match.
pub(crate) fn show_held(sc: &mut Scene, keys: &Keys, mods: key::Mods, labels: &key::Labels) {
    let (units, house) = (!sc.ui.units.is_empty(), sc.ui.building_shown().is_some());
    let (title, rows) = home::controls::beside_held(keys, mods, units, house, labels);
    sc.ui.beside_held = Some(crate::ui::held::BesideHeld { mods, title, rows });
}

/// What is bound in this match.
pub(crate) fn keys(r: &mut Running) -> &Keys {
    let speed = r.scene.as_ref().is_some_and(|s| match &s.session {
        session::Session::Local { .. } => options::on("game_speed"),
        other => other.may_set_speed(),
    });
    let version = options::version();
    let old = r.known.keys.take().filter(|k| (k.0, k.1) == (version, speed));
    let new = || (version, speed, Keys::new(Rules::now(speed), &home::controls::read()));
    &r.known.keys.insert(old.unwrap_or_else(new)).2
}

/// While the match goes ahead any key or click that does not want still more of it stops it, and
/// does nothing else.
pub(crate) fn stops(r: &mut Running, event: &WindowEvent) -> bool {
    if r.scene.as_ref().is_none_or(|s| s.ahead.is_none()) {
        return false;
    }
    match event {
        WindowEvent::KeyboardInput { event: e, .. } if e.state == ElementState::Pressed => {
            let (inputs, held) = (key_inputs(e), mods(r));
            let more = keys(r).pressed(&inputs, held, false).into_iter().any(|a| goes_ahead(r, a));
            // (Shift and the like may belong to the key that follows)
            if more || matches!(e.logical_key, Key::Named(NamedKey::Shift | NamedKey::Control | NamedKey::Alt | NamedKey::AltGraph | NamedKey::Super)) {
                return false;
            }
        }
        WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {}
        _ => return false,
    }
    if let Some(sc) = r.scene.as_mut() {
        sc.ahead = None;
    }
    r.window.request_redraw();
    true
}

fn goes_ahead(r: &mut Running, a: Action) -> bool {
    keys(r).own(a) == Some(crate::keys::Own::SkipMinute)
}

/// A key goes down, or the system repeats it. (Text fields had it already.)
pub(crate) fn key_down(r: &mut Running, el: &ActiveEventLoop, e: &KeyEvent) {
    let inputs = key_inputs(e);
    let (space, held) = (e.physical_key == PhysicalKey::Code(KeyCode::Space), mods(r));
    if !inputs.iter().any(|i| matches!(i, Input::Key(k) if key::Mods::of(*k) != key::Mods::NONE)) {
        r.known.used();
    }
    if held == key::Mods::NONE && let Some((k, Some(ch))) = pressed(e) {
        r.known.labels.learn(k, ch);
    }
    if space && !e.repeat && let Some(sc) = r.scene.as_mut() {
        // (the tutorials' texts name this key)
        sc.tell_script(News::Space);
    }
    if e.repeat && r.begun.iter().any(|b| inputs.contains(&b.input)) {
        return;
    }
    if matches!(e.physical_key, PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)) && !e.repeat
        && r.scene.as_mut().is_some_and(|sc| sc.ui.answer_crush(true).is_some())
    {
        r.window.request_redraw();
        return;
    }
    let actions = keys(r).pressed(&inputs, held, e.repeat);
    let hand = |r: &mut Running, a: Action| keys(r).hand(a).is_some() || matches!(a, Action::DragMap | Action::Draw);
    let (hands, once): (Vec<Action>, Vec<Action>) = actions.into_iter().partition(|a| hand(r, *a));
    if !hands.is_empty() && let Some(input) = inputs.first() {
        let mut start = Start::default();
        for a in hands {
            match keys(r).hand(a) {
                Some((Hand::Select, _)) => start.select = true,
                Some((Hand::Order, _)) => start.order = true,
                None if a == Action::Draw => start.draw = true,
                None => start.drag = true,
            }
        }
        begin(r, el, *input, start, false);
    }
    for a in once {
        if a == Action::LastMessage && !space && let Some(sc) = r.scene.as_mut() {
            sc.tell_script(News::Space);
        }
        if matches!(a, Action::AllWorkAreas | Action::AllSigns) && let Some(&input) = inputs.first() {
            let shows = Some((a, std::time::Instant::now()));
            r.begun.push(Begun { input, start: Start::default(), from: r.cursor, fixed: false, moved: false, shows });
        }
        // (the key goes on to the menu when there is nothing to step back from)
        act(r, el, if a == Action::Cancel { Action::GameMenu } else { a });
    }
    r.window.request_redraw();
}

pub(crate) fn key_up(r: &mut Running, el: &ActiveEventLoop, e: &KeyEvent) {
    let inputs = key_inputs(e);
    let begun = r.begun.extract_if(.., |b| inputs.contains(&b.input)).next();
    if let Some(b) = begun {
        end(r, el, b, None);
    }
}

/// The window lost the keyboard: what keys began ends without doing anything.
pub(crate) fn let_go(r: &mut Running) {
    for b in std::mem::take(&mut r.begun) {
        if b.start.drag {
            r.drag = None;
        }
        if b.start.select {
            r.press = None;
        }
        if b.start.order {
            r.right = None;
        }
        if b.start.draw && let Some(sc) = r.scene.as_mut() {
            sc.draw_key(false);
        }
        if let (Some(a), Some(sc)) = (b.looked(), r.scene.as_mut()) {
            sc.turn_shown(a);
        }
    }
    r.known.held = None;
    if let Some(sc) = r.scene.as_mut() {
        sc.mil.drag_box = None;
    }
}

/// A mouse button. `fixed`: it stands for a finger or a controller, which have their own way
/// to say what they mean, here with what they hold besides; the player's keys do not count.
pub(crate) fn mouse(r: &mut Running, el: &ActiveEventLoop, state: ElementState, button: MouseButton, fixed: Option<Mods>) {
    let input = Input::Mouse(mouse_button(button));
    if state == ElementState::Released {
        let begun = r.begun.extract_if(.., |b| b.input == input).next();
        if let Some(b) = begun {
            end(r, el, b, fixed);
        }
        return;
    }
    r.known.used();
    let start = match (fixed, button) {
        (Some(_), MouseButton::Left) => Start { select: true, ..Start::default() },
        (Some(_), MouseButton::Right) => Start { order: true, drag: true, ..Start::default() },
        (Some(_), MouseButton::Middle) => Start { drag: true, ..Start::default() },
        (Some(_), _) => return,
        (None, _) => {
            let m = mods(r);
            keys(r).start(input, m)
        }
    };
    begin(r, el, input, start, fixed.is_some());
}

/// The button for orders of a finger or a controller goes down or up. True: the ring of orders
/// opened (`opens`: it may) or gave its order, and the button does nothing else.
pub(crate) fn ring(r: &mut Running, down: bool, opens: bool) -> bool {
    let (size, (x, y)) = (r.view_size(), (r.cursor.0 as f32, r.cursor.1 as f32));
    let Some(sc) = r.scene.as_mut() else { return false };
    if down {
        let rings = opens && sc.may_ring(x, y);
        if rings {
            sc.hold_ring(x, y, size);
        }
        return rings;
    }
    if !sc.close_ring(size) {
        return false;
    }
    // (a finger's button began as every other one does)
    r.begun.retain(|b| b.input != Input::Mouse(mouse_button(MouseButton::Right)));
    (r.right, r.drag) = (None, None);
    true
}

fn begin(r: &mut Running, el: &ActiveEventLoop, input: Input, start: Start, fixed: bool) {
    let from = r.cursor;
    let at_once = if start.drag { Vec::new() } else { start.other.clone() };
    if start.drag {
        r.drag = Some(from);
    }
    if start.order {
        r.right = Some(from);
    }
    if start.draw && let Some(sc) = r.scene.as_mut() {
        sc.draw_key(true);
    }
    let select = start.select;
    r.begun.retain(|b| b.input != input);
    r.begun.push(Begun { input, start, from, fixed, moved: false, shows: None });
    if select && press(r) {
        return;
    }
    for a in at_once {
        act(r, el, a);
    }
}

/// The left button goes down: on the interface it counts at once. True: the match was left.
fn press(r: &mut Running) -> bool {
    let (cx, cy) = (r.cursor.0 as f32, r.cursor.1 as f32);
    let Some(sc) = r.scene.as_mut() else { return true };
    if sc.show_all() || sc.signal_chosen(cx, cy) || sc.put_here(cx, cy) {
        // (the interface was hidden, with the button for fingers, or with something in hand)
    } else if sc.minimap_click(cx, cy) {
        // the view moved
    } else if sc.ui.covers(cx, cy) {
        let ev = sc.ui.click(cx, cy);
        return ui_event(r, ev);
    } else if sc.ui.close_counters() {
        // (nothing else: it was in front of the land)
    } else {
        // on the map: act on release (click or selection box)
        r.press = Some(r.cursor);
    }
    false
}

fn end(r: &mut Running, el: &ActiveEventLoop, b: Begun, fixed: Option<Mods>) {
    if r.scene.is_none() {
        return;
    }
    if let Some(a) = b.looked() {
        act(r, el, a);
    }
    let held = mods(r);
    let mut meant = |hand| match fixed {
        // (what the keyboard holds counts for a finger, too)
        Some(m) if m == Mods::default() => keys(r).would_mean(hand, held),
        Some(m) => m,
        None => keys(r).meant(hand, b.input, held),
    };
    let (select, order) = (meant(Hand::Select), meant(Hand::Order));
    let stood = b.fixed || !b.moved;
    let near = stood && (r.cursor.0 - b.from.0).abs() + (r.cursor.1 - b.from.1).abs() < SLOP;
    if b.start.drag {
        r.drag = None;
    }
    if b.start.draw && let Some(sc) = r.scene.as_mut() {
        sc.draw_key(false);
    }
    if b.start.select {
        release(r, select);
    }
    if b.start.order && r.right.take().is_some() && near && r.building.take().is_none() {
        let size = r.view_size();
        let (x, y) = (r.cursor.0 as f32, r.cursor.1 as f32);
        // (whoever has something in hand puts it away first)
        if let Some(sc) = r.scene.as_mut()
            && !sc.put_away()
        {
            sc.right_click(x, y, size, order);
        }
        r.window.request_redraw();
    }
    if b.start.drag && near {
        for a in b.start.other {
            act(r, el, a);
        }
    }
}

/// The left button is let go.
fn release(r: &mut Running, held: Mods) {
    let (cx, cy) = (r.cursor.0 as f32, r.cursor.1 as f32);
    let size = r.view_size();
    let Some(sc) = r.scene.as_mut() else { return };
    if r.press.take().is_none() {
        let ev = sc.ui.mouse_up(cx, cy);
        ui_event(r, ev);
        return;
    }
    match sc.mil.drag_box.take() {
        Some(b) => drop(sc.select_units_in(b, size, held.ctrl)),
        None => sc.click(cx, cy, size, held, r.building.map(|i| debug_building(sc, i))),
    }
}

pub(crate) fn wheel(r: &mut Running, el: &ActiveEventLoop, delta: MouseScrollDelta, fixed: bool) {
    let (dx, dy) = match delta {
        MouseScrollDelta::LineDelta(x, y) => (-x, y),
        MouseScrollDelta::PixelDelta(p) => (-p.x as f32 / 50.0, p.y as f32 / 50.0),
    };
    r.known.used();
    if fixed {
        return zoom(r, dy, false);
    }
    // some pages of the interface have a use for the wheel
    let (sum, at) = (turned(r, dy), (r.cursor.0 as f32, r.cursor.1 as f32));
    let over = r.drag.is_none() && dy != 0.0;
    if over && r.scene.as_mut().is_some_and(|sc| !sc.only_land && sc.ui.wheel(at, dy > 0.0, sum.abs() as u32)) {
        r.turned = sum.fract();
        r.window.request_redraw();
        return;
    }
    // (the panel and the windows keep it from the land)
    let away = r.drag.is_none() && r.scene.as_ref().is_some_and(|sc| !sc.ui.wheel_is_for_land(at));
    let held = mods(r);
    for (d, up, down) in [(dy, Dir::Up, Dir::Down), (dx, Dir::Right, Dir::Left)] {
        if d == 0.0 {
            continue;
        }
        for a in keys(r).wheel(if d > 0.0 { up } else { down }, held) {
            match a {
                Action::ZoomIn | Action::ZoomOut | Action::ScrollLeft | Action::ScrollRight | Action::ScrollUp | Action::ScrollDown if away => {}
                Action::ZoomIn => zoom(r, d.abs(), true),
                Action::ZoomOut => zoom(r, -d.abs(), true),
                _ => {
                    // whole steps only
                    let sum = turned(r, d);
                    r.turned = sum.fract();
                    for _ in 0..(sum.abs() as u32).min(10) {
                        act(r, el, a);
                    }
                }
            }
        }
    }
}

/// With what the wheel has turned before, so far without a whole step.
fn turned(r: &Running, d: f32) -> f32 {
    if r.turned * d < 0.0 { d } else { r.turned + d }
}

/// So many steps of the wheel nearer. `mouse`: it was that of a mouse, which may keep what is below
/// its pointer.
pub(crate) fn zoom(r: &mut Running, steps: f32, mouse: bool) {
    // zooming while dragging the map (a two-finger pinch on a touch screen): the point
    // under the cursor stays put, so the fingers keep holding the same spots of the map
    let (w, h) = r.view_size();
    let off = (r.cursor.0 as f32 - w as f32 / 2.0, r.cursor.1 as f32 - h as f32 / 2.0);
    let fingers = r.drag.is_some();
    let Some(sc) = r.scene.as_mut() else { return };
    if fingers && sc.pinch_map((r.cursor.0 as f32, r.cursor.1 as f32), steps) {
        return;
    }
    let pointed = mouse && options::on("zoom_to_pointer") && !sc.ui.covers(r.cursor.0 as f32, r.cursor.1 as f32);
    let z0 = sc.camera.zoom;
    sc.look_from(Reach::now().stepped(sc.zoom(), steps, fingers));
    let cam = &mut sc.camera;
    if fingers || pointed {
        let by = kept(off, z0, cam.zoom);
        cam.center = [cam.center[0] + by.0, cam.center[1] + by.1];
    }
    r.window.request_redraw();
}

/// How far the middle of the view goes over the map if a point so far from it stays where it is.
fn kept(off: (f32, f32), before: f32, now: f32) -> (f32, f32) {
    let by = 1.0 / before - 1.0 / now;
    (off.0 * by, off.1 * by)
}

/// Do something that is done once.
pub(crate) fn act(r: &mut Running, el: &ActiveEventLoop, action: Action) {
    let known = keys(r).clone();
    if action == Action::Cancel && crate::home::aside::back(r) {
        return;
    }
    let Some(sc) = r.scene.as_mut() else { return };
    // (a controller's button, too, only stops the match that goes ahead)
    if sc.ahead.is_some() && known.own(action) != Some(crate::keys::Own::SkipMinute) {
        sc.ahead = None;
        return;
    }
    let step = STEP / sc.zoom();
    match action {
        Action::Fullscreen => toggle_fullscreen(r),
        Action::Screenshot => {
            let text = screenshot(r);
            if let Some(sc) = r.scene.as_mut() {
                sc.ui.push_state(text);
            }
        }
        Action::Report => {
            let player = sc.player;
            crate::home::reporting::from_match(r, Some(player), r.part);
        }
        Action::GameMenu => drop(game_escape(r, el)),
        // a button does not end a match by accident
        Action::Cancel => {
            if r.building.take().is_none() {
                sc.step_back();
            }
        }
        Action::Chat => sc.net.open_chat(&sc.session),
        Action::TeamChat => sc.net.open_team_chat(&sc.session),
        Action::Pause => sc.net.toggle_pause(&mut sc.session),
        Action::QuickSave => quick_save(r),
        Action::QuickLoad => quick_load(r, &savegame::latest(&savegame::slot("quicksave"))),
        Action::ScrollLeft => sc.camera.center[0] -= step,
        Action::ScrollRight => sc.camera.center[0] += step,
        Action::ScrollUp => sc.camera.center[1] -= step,
        Action::ScrollDown => sc.camera.center[1] += step,
        _ if known.own(action) == Some(crate::keys::Own::Manual) && options::may_ask_for_help() => {
            ui_event(r, Some(crate::ui::UiEvent::Help));
        }
        _ if known.own(action) == Some(crate::keys::Own::Manual) => {
            _ = install::find().is_some_and(|dir| outside::manual(&dir));
        }
        _ if known.own(action) == Some(crate::keys::Own::DebugBuild) => {
            let next = r.building.map_or(0, |i| (i + 1) % DEBUG_BUILDINGS.len());
            r.building = Some(next);
            r.window.set_title(&format!("Wusel Engine — build: {} (click to place, Esc to cancel)", DEBUG_BUILDINGS[next]));
        }
        _ => {
            if let Pressed::Event(ev) = sc.act(&known, action) {
                ui_event(r, Some(ev));
            }
        }
    }
    r.window.request_redraw();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_below_the_pointer_stays_there() {
        // on the screen a place of the map is (place - middle) * zoom from the middle
        let (middle, off, place) = ((500.0, 300.0), (200.0f32, -80.0f32), (600.0, 260.0));
        let by = kept(off, 2.0, 4.0);
        let seen = ((place.0 - middle.0 - by.0) * 4.0, (place.1 - middle.1 - by.1) * 4.0);
        assert_eq!(seen, off);
        assert_eq!(kept(off, 3.0, 3.0), (0.0, 0.0), "at the end of the zoom nothing moves");
    }
}
