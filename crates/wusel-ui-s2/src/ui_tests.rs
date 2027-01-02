//! Tests of all windows without the game's files: sizes are close to the
//! real ones, see [`Look::plain`].

use super::*;
use crate::gpu::Pictures;
use crate::look::{FirstTexts, Texts};
use crate::words::Language;
use crate::{
    demo::{Demo, place},
    game::*,
    layout::collisions,
};

const VIEWS: [(u32, u32, Seat); 7] = [
    (640, 480, Seat::Desk),
    (1024, 768, Seat::Desk),
    (480, 270, Seat::Couch),
    (480, 360, Seat::Couch),
    (640, 360, Seat::Couch),
    (480, 540, Seat::Couch),
    (960, 540, Seat::Couch),
];

fn options() -> [Options; 3] {
    [Options::vanilla(), Options::plus(), Options::all()]
}

fn ui(options: Options, (w, h, seat): (u32, u32, Seat)) -> Ui {
    Ui::new(Arc::new(Look::plain()), options, w, h, seat)
}

/// Without and with addons, and with other buildings and goods.
fn games() -> [Demo; 3] {
    [Demo::new(), Demo::with_addons(), Demo::foreign()]
}

/// Calls `check` for a window in every state its own buttons lead to.
fn all_states(ui: &mut Ui, game: &Demo, window: Window, mut check: impl FnMut(&mut Ui, &Shown)) {
    ui.close_all();
    ui.open(game, window);
    let first = ui.windows[0].state.clone();
    let mut seen = vec![first];
    let mut next = 0;
    while next < seen.len() && seen.len() < 60 {
        let state = seen[next].clone();
        next += 1;
        ui.windows[0].state = state.clone();
        ui.windows[0].chosen = None;
        let shown = ui.shown(game).pop().expect("the window is open");
        check(ui, &shown);
        for i in shown.placed.items.iter().filter(|i| i.is_live()) {
            if !matches!(i.act, Act::Tab(_) | Act::Sub(_) | Act::Fold(_) | Act::Page(_) | Act::Flip(_) | Act::Hide(_)) {
                continue;
            }
            let id = ui.windows[0].id;
            ui.windows[0].state = state.clone();
            ui.run(game, id, i.act.clone(), &mut Vec::new());
            // Portraits in the statistics: one hidden player is enough.
            let new = ui.windows[0].state.clone();
            if !seen.contains(&new) && new.flags.count_ones() <= first_flags(window) {
                seen.push(new);
            }
        }
    }
}

fn first_flags(window: Window) -> u32 {
    if window == Window::Map { 4 } else { 1 }
}

fn everything_fits(what: &str, (w, h): (i32, i32), s: &Shown) {
    let p = &s.placed;
    assert!(rect(0, 0, w, h).holds(s.at), "{what} in {w}x{h}: {:?}", s.at);
    let inside = rect(layout::LEFT, layout::TOP, p.size.0 - 20, p.size.1 - 31);
    for i in p.items.iter().filter(|i| !matches!(i.kind, Kind::Anchored { .. })) {
        // Pictures may be larger than their place.
        assert!(inside.holds(i.at), "{what} in {w}x{h}: {i:?} is not in {inside:?}");
    }
    let hits = collisions(&p.items);
    let pair = hits.first().map(|(a, b)| (&p.items[*a], &p.items[*b]));
    assert!(hits.is_empty(), "{what} in {w}x{h}: {pair:?}");
}

#[test]
fn everything_has_its_place() {
    for game in games() {
    for options in options() {
        for view in VIEWS {
            let mut ui = ui(options, view);
            for (name, window) in Demo::windows() {
                let (w, h) = ui.size();
                all_states(&mut ui, &game, window, |ui, s| {
                    everything_fits(&format!("{name}, {:?}", ui.windows[0].state), (w, h), s);
                });
            }
        }
    }
    }
}

#[test]
fn keys_reach_everything() {
    for game in games() {
    for options in options() {
        for view in VIEWS {
            let mut ui = ui(options, view);
            for (name, window) in Demo::windows() {
                all_states(&mut ui, &game, window, |_, s| {
                    let items = &s.placed.items;
                    let live = Ui::choices(&s.placed);
                    let Some(first) = Ui::first_choice(&s.placed) else {
                        assert!(live.is_empty());
                        return;
                    };
                    let mut reached = vec![first];
                    let mut next = 0;
                    while next < reached.len() {
                        for way in [Way::Up, Way::Down, Way::Left, Way::Right] {
                            if let Some(to) = neighbour(items, &live, reached[next], way)
                                && !reached.contains(&to)
                            {
                                reached.push(to);
                            }
                        }
                        next += 1;
                    }
                    let lost: Vec<_> = live.iter().filter(|i| !reached.contains(i)).map(|i| &items[*i]).collect();
                    assert!(lost.is_empty(), "{name} in {view:?}: {lost:?}");
                });
                // Back closes it, or what was opened over it.
                ui.keys = true;
                let mut presses = 0;
                while !ui.windows.is_empty() {
                    ui.event(&game, Event::Key(Key::Back));
                    presses += 1;
                    assert!(presses < 4, "{name}");
                }
            }
        }
    }
    }
}

/// Goes to a control with keys alone and presses it.
fn choose(ui: &mut Ui, game: &Demo, which: impl Fn(&Item) -> bool) -> Vec<Action> {
    // Breadth first over the keys to press.
    let w = ui.windows.last().expect("a window is open");
    let p = ui.place(game, w);
    let live = Ui::choices(&p);
    let start = Ui::choice(w, &p).expect("something can be chosen");
    let mut paths = vec![(start, Vec::new())];
    let mut next = 0;
    let keys = loop {
        assert!(next < paths.len(), "not found");
        let (at, keys): (usize, Vec<Way>) = paths[next].clone();
        if which(&p.items[at]) {
            break keys;
        }
        for way in [Way::Up, Way::Down, Way::Left, Way::Right] {
            let turns = matches!(p.items[at].kind, Kind::List { .. } | Kind::Page { .. });
            if turns && matches!(way, Way::Up | Way::Down) {
                // These move through the rows.
                continue;
            }
            if let Some(to) = neighbour(&p.items, &live, at, way)
                && !paths.iter().any(|p| p.0 == to)
            {
                paths.push((to, [keys.clone(), vec![way]].concat()));
            }
        }
        next += 1;
    };
    ui.keys = true;
    ui.windows.last_mut().expect("still open").chosen = Some(p.items[start].at);
    for k in keys {
        ui.event(game, Event::Focus(k));
    }
    let actions = ui.event(game, Event::Key(Key::Confirm)).actions;
    actions.into_iter().filter(|a| !matches!(a, Action::Play(_))).collect()
}

/// Every window can be opened without a pointer: from the bar, from other
/// windows or from the cursor on the map.
#[test]
fn keys_open_every_window() {
    let game = Demo::with_addons();
    let mut ui = ui(Options::all(), (480, 270, Seat::Couch));
    let mut opened: Vec<Window> = Vec::new();
    let mut queue = Vec::new();
    for b in 0..6 {
        ui.event(&game, Event::Key(Key::Bar));
        for _ in 0..4 {
            ui.event(&game, Event::Focus(Way::Left));
        }
        for _ in 0..b {
            ui.event(&game, Event::Focus(Way::Right));
        }
        ui.event(&game, Event::Key(Key::Confirm));
        queue.extend(ui.windows());
        ui.close_all();
    }
    assert_eq!(queue, [Window::Map, Window::MainMenu, Window::Post, Window::Asked, Window::Lesson]);
    // The cursor on the map.
    for (_, w) in Demo::windows() {
        if let Window::Node(p) | Window::House(p) | Window::Trade(p) = w {
            ui.press_point(&game, p);
            assert_eq!(ui.windows(), [w]);
            queue.push(w);
            ui.close_all();
        }
    }
    while let Some(w) = queue.pop() {
        if opened.contains(&w) {
            continue;
        }
        opened.push(w);
        let mut found = Vec::new();
        all_states(&mut ui, &game, w, |_, s| {
            fn opens(a: &Act, found: &mut Vec<Window>) {
                match a {
                    Act::Open(w) => found.push(*w),
                    Act::All(all) => all.iter().for_each(|a| opens(a, found)),
                    _ => {}
                }
            }
            s.placed.items.iter().filter(|i| i.is_live()).for_each(|i| opens(&i.act, &mut found));
            if s.placed.items.iter().any(|i| matches!(i.kind, Kind::Edit { .. })) {
                found.push(Window::Letters);
            }
        });
        queue.extend(found);
    }
    let kinds: Vec<u8> = opened.iter().map(|w| w.kind()).collect();
    for (name, w) in Demo::windows() {
        // The road's window opens at the road's end, see `builds_roads`.
        assert!(kinds.contains(&w.kind()) || w == Window::Road, "{name}");
    }
}

fn click(ui: &mut Ui, game: &Demo, which: impl Fn(&Item) -> bool) -> Vec<Action> {
    let s = ui.shown(game).pop().expect("a window is open");
    let i = s.placed.items.iter().find(|i| i.is_live() && which(i)).expect("the control is there");
    let (x, y) = i.at.moved(s.at.x, s.at.y).center();
    let k = ui.scale() as f32;
    ui.event(game, Event::Moved { x: x as f32 * k, y: y as f32 * k });
    let mut out = ui.event(game, Event::Pressed(Button::Left)).actions;
    out.extend(ui.event(game, Event::Released(Button::Left)).actions);
    out.retain(|a| !matches!(a, Action::Play(_)));
    out
}

fn is_action(a: &Act, which: &dyn Fn(&Action) -> bool) -> bool {
    match a {
        Act::Game(g) => which(g),
        Act::All(all) => all.iter().any(|a| is_action(a, which)),
        _ => false,
    }
}

#[test]
fn clicks_and_keys_give_the_same_actions() {
    let game = Demo::new();
    let at = place::FLAG;
    type Case = (Window, Action);
    let cases: [Case; 12] = [
        (Window::Node(at), Action::PullDownFlag(at)),
        (Window::Node(at), Action::CallGeologist(at)),
        (Window::Node(at), Action::SendScout(at)),
        (Window::Node(place::ROAD), Action::SetFlag(place::ROAD)),
        (Window::Node(place::CASTLE), Action::Build(place::CASTLE, Building::Woodcutter)),
        (Window::Demolish(place::MINE), Action::Demolish(place::MINE)),
        (Window::House(place::MINE), Action::Production { at: place::MINE, stopped: false }),
        (Window::House(place::GUARDHOUSE), Action::GoldDelivery { at: place::GUARDHOUSE, on: false }),
        (Window::House(place::SHIPYARD), Action::BuildShips { at: place::SHIPYARD, ships: false }),
        (Window::Ships(0), Action::ShipLand { ship: 0 }),
        (Window::EndGame, Action::Quit),
        (Window::GameMenu, Action::ToggleMusic),
    ];
    for view in VIEWS {
        for (window, action) in &cases {
            let want = |i: &Item| is_action(&i.act, &|a| a == action);
            let mut ui = ui(Options::vanilla(), view);
            ui.open(&game, *window);
            assert_eq!(click(&mut ui, &game, want), std::slice::from_ref(action));
            ui.close_all();
            ui.open(&game, *window);
            assert_eq!(choose(&mut ui, &game, want), std::slice::from_ref(action));
        }
    }
}

/// "Your expedition is ready": a click on the ship, the letter and the main selection lead to
/// where it gets its orders. In the original only the register itself does.
#[test]
fn ways_to_a_waiting_ship() {
    let mut game = Demo::new();
    let sea = place::SEA;
    game.ships.swap(0, 1);
    game.ships[0].at = sea;
    game.ships[1].at = sea;
    let news = News::ExpeditionReady;
    game.messages.push(Message { id: 99, kind: MessageKind::Economy, news, at: Some(sea), ..game.messages[0].clone() });
    let register = |i: &Item| matches!(i.act, Act::Open(Window::Ships(_)));
    for view in VIEWS {
        let mut ui = ui(Options::plus(), view);
        ui.press_point(&game, sea);
        assert_eq!(ui.windows(), [Window::Ships(1)], "the one that waits");
        let sent = click(&mut ui, &game, |i| is_action(&i.act, &|a| matches!(a, Action::ShipWay { .. })));
        assert_eq!(sent, [Action::ShipWay { ship: 1, way: 0 }]);
        // Another click closes it.
        ui.press_point(&game, sea);
        assert!(ui.windows().is_empty());
        for window in [Window::MainMenu, Window::Post] {
            ui.close_all();
            ui.open(&game, window);
            everything_fits("a waiting ship", ui.size(), &ui.shown(&game).pop().unwrap());
            click(&mut ui, &game, register);
            assert_eq!(ui.windows().last(), Some(&Window::Ships(1)), "{window:?}");
        }
        // At a harbour it lies in front of a road or a flag. A ship without orders to wait for leaves
        // them, and building land, to the player.
        for at in [place::ROAD, place::FLAG, place::CASTLE, place::FREE] {
            let mut near = game.clone();
            near.ships[1].at = at;
            ui.close_all();
            ui.press_point(&near, at);
            assert_eq!(ui.windows(), [Window::Ships(1)]);
            ui.close_all();
            near.ships[1].expedition = None;
            ui.press_point(&near, at);
            let ship = at == place::FREE;
            assert_eq!(ui.windows(), [if ship { Window::Ships(1) } else { Window::Node(at) }]);
        }

        let mut ui = self::ui(Options::vanilla(), view);
        ui.press_point(&game, sea);
        assert_eq!(ui.windows(), [Window::Node(sea)]);
        ui.close_all();
        ui.open(&game, Window::Post);
        assert!(!ui.shown(&game).pop().unwrap().placed.items.iter().any(register));
    }
    // Once it is on its way the letter has nothing to lead to.
    game.ships[1].expedition = None;
    let mut ui = ui(Options::plus(), VIEWS[0]);
    ui.open(&game, Window::Post);
    assert!(!ui.shown(&game).pop().unwrap().placed.items.iter().any(register));
}

#[test]
fn attack() {
    let game = Demo::new();
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    ui.press_point(&game, place::STRONG_ENEMY);
    let more = |i: &Item| matches!(i.kind, Kind::Button { show: Show::Pic(Pic::Io(138)), .. });
    for _ in 0..3 {
        assert!(click(&mut ui, &game, more).is_empty());
    }
    click(&mut ui, &game, |i| i.act == Act::Flip(0));
    let go = click(&mut ui, &game, |i| is_action(&i.act, &|a| matches!(a, Action::Attack { .. })));
    let want = Action::Attack { at: place::STRONG_ENEMY, soldiers: 4, strong: false, by_sea: false };
    assert_eq!(go, [want.clone()]);
    assert!(want.is_command() && ui.windows().is_empty());
}

#[test]
fn sliders() {
    let mut game = Demo::new();
    let recruits = Setting::Military(Military::Recruits);
    let is = |s: Setting| move |i: &Item| matches!(i.kind, Kind::Slider { setting, .. } if setting == s);
    let value = |ui: &Ui, game: &Demo| {
        let s = ui.shown(game).pop().unwrap();
        s.placed.items.iter().find_map(|i| match i.kind {
            Kind::Slider { value, setting, .. } if setting == recruits => Some(value),
            _ => None,
        })
    };
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    ui.tick(&game, 1);
    ui.open(&game, Window::Military);
    // The middle of the bar.
    assert_eq!(click(&mut ui, &game, is(recruits)), [Action::Set(recruits, 5)]);
    // The window shows it before the game has it, and then what the game has.
    assert_eq!(value(&ui, &game), Some(5));
    ui.tick(&game, 5000);
    assert_eq!(value(&ui, &game), Some(10));
    game.apply(&Action::Set(recruits, 5));
    assert_eq!(value(&ui, &game), Some(5));
    // With keys: take hold, change, let go.
    assert!(choose(&mut ui, &game, is(recruits)).is_empty());
    assert_eq!(ui.event(&game, Event::Focus(Way::Left)).actions, [Action::Set(recruits, 4)]);
    assert_eq!(ui.event(&game, Event::Focus(Way::Left)).actions, [Action::Set(recruits, 3)]);
    ui.event(&game, Event::Key(Key::Back));
    assert_eq!(ui.windows(), [Window::Military]);
    assert!(ui.event(&game, Event::Focus(Way::Left)).actions.is_empty());
    // The wheel is a convenience.
    for (options, count) in [(Options::vanilla(), 0), (Options::plus(), 1)] {
        ui.options = options;
        click(&mut ui, &game, is(recruits));
        assert_eq!(ui.event(&game, Event::Wheel(1)).actions.len(), count);
    }
}

#[test]
fn transport_order_can_be_changed_quickly() {
    let game = Demo::new();
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    ui.open(&game, Window::Transport);
    click(&mut ui, &game, |i| i.act == Act::Pick(3));
    let up = |i: &Item| matches!(i.kind, Kind::Button { show: Show::Pic(Pic::Io(33)), .. });
    click(&mut ui, &game, up);
    // The game has not answered yet; the next step still moves the iron.
    let Some(Action::SetTransport(order)) = click(&mut ui, &game, up).pop() else { panic!() };
    assert_eq!(order[..4], [Cargo::Coins, Cargo::Iron, Cargo::Weapons, Cargo::Beer]);
}

#[test]
fn builds_roads() {
    let game = Demo::new();
    for by_keys in [false, true] {
        let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
        ui.press_point(&game, place::FLAG);
        click(&mut ui, &game, |i| matches!(i.act, Act::StartRoad { water: false, .. }));
        assert!(ui.windows().is_empty());
        let to = Point { x: 34, y: 70 };
        assert_eq!(ui.press_point(&game, to), [Action::RoadChanged]);
        assert_eq!(ui.road().unwrap().route, [Direction::East; 4]);
        // Back a little, then a point that cannot be reached.
        ui.press_point(&game, Point { x: 32, y: 70 });
        assert_eq!(ui.road().unwrap().points.len(), 3);
        assert!(ui.press_point(&game, Point { x: 32, y: 75 }).is_empty());
        assert_eq!(ui.windows(), [Window::Road]);
        let finish = |i: &Item| i.act == Act::FinishRoad;
        let done = if by_keys { choose(&mut ui, &game, finish) } else { click(&mut ui, &game, finish) };
        assert!(matches!(&done[0], Action::BuildRoad(r) if r.route.len() == 2 && !r.water));
        assert!(ui.road().is_none() && ui.windows().is_empty());
        // Ends by itself at another flag.
        ui.press_point(&game, place::FLAG);
        click(&mut ui, &game, |i| matches!(i.act, Act::StartRoad { .. }));
        let done = ui.press_point(&game, place::WATER_FLAG);
        assert!(done.iter().any(|a| matches!(a, Action::BuildRoad(r) if r.route.len() == 10)));
        // Given up with Escape.
        ui.press_point(&game, place::FLAG);
        click(&mut ui, &game, |i| matches!(i.act, Act::StartRoad { .. }));
        assert!(ui.event(&game, Event::Key(Key::Back)).taken && ui.road().is_none());
    }
}

#[test]
fn windows_with_the_mouse() {
    let game = Demo::new();
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    let at = |ui: &mut Ui, x: i32, y: i32, events: &[Event]| -> bool {
        ui.event(&game, Event::Moved { x: x as f32, y: y as f32 });
        events.iter().fold(false, |_, e| ui.event(&game, *e).taken)
    };
    let left = [Event::Pressed(Button::Left), Event::Released(Button::Left)];
    ui.open(&game, Window::Tools);
    ui.open(&game, Window::Military);
    let place = |ui: &Ui, n: usize| ui.shown(&game)[n].at;
    // Drag by the title; the window stays in the view.
    let a = place(&ui, 1);
    at(&mut ui, a.x + 80, a.y + 8, &left[..1]);
    at(&mut ui, a.x + 180, a.y + 48, &left[1..]);
    assert_eq!(place(&ui, 1), a.moved(100, 40));
    at(&mut ui, a.x + 180, a.y + 48, &left[..1]);
    at(&mut ui, 5000, 10, &left[1..]);
    assert_eq!(place(&ui, 1).right(), 800);
    // Fold and unfold.
    let a = place(&ui, 1);
    at(&mut ui, a.right() - 5, a.y + 5, &left);
    assert_eq!(place(&ui, 1).h, 31);
    at(&mut ui, a.right() - 5, a.y + 5, &left);
    assert_eq!(place(&ui, 1).h, a.h);
    // A click on the lower window raises it.
    let b = place(&ui, 0);
    at(&mut ui, b.x + 50, b.y + 8, &left);
    assert_eq!(ui.windows(), [Window::Military, Window::Tools]);
    // The right button closes, the corner too.
    assert!(at(&mut ui, b.x + 60, b.y + 60, &[Event::Pressed(Button::Right)]));
    assert_eq!(ui.windows(), [Window::Military]);
    let a = place(&ui, 0);
    at(&mut ui, a.x + 5, a.y + 5, &left);
    assert!(ui.windows().is_empty());
    // Opens again where it was closed.
    ui.open(&game, Window::Military);
    assert_eq!(place(&ui, 0), a);
    // Beside windows, a click is for the world.
    assert!(!at(&mut ui, 5, 300, &left[..1]));
    // A window that needs an answer.
    ui.open(&game, Window::EndGame);
    assert!(at(&mut ui, 5, 300, &left[..1]));
    at(&mut ui, a.x + 5, a.y + 5, &left);
    assert_eq!(ui.windows(), [Window::Military, Window::EndGame]);
    // In the vanilla game nothing can be pinned; Escape closes all.
    ui.event(&game, Event::Key(Key::Back));
    ui.options = Options::plus();
    at(&mut ui, a.right() - 30, a.y + 5, &left);
    assert!(!ui.event(&game, Event::Key(Key::Back)).taken);
    assert_eq!(ui.windows(), [Window::Military]);
}

#[test]
fn joins_windows() {
    let game = Demo::new();
    let mut ui = ui(Options::plus(), (1000, 600, Seat::Desk));
    ui.open(&game, Window::Military);
    ui.open(&game, Window::Tools);
    ui.windows[0].at = (100, 100);
    ui.windows[1].at = (500, 100);
    let a = ui.shown(&game)[0].at;
    ui.event(&game, Event::Moved { x: 560.0, y: 110.0 });
    ui.event(&game, Event::Pressed(Button::Left));
    ui.event(&game, Event::Moved { x: (a.right() + 60 + 5) as f32, y: 113.0 });
    ui.event(&game, Event::Released(Button::Left));
    assert_eq!(ui.windows[1].at, (a.right() + 2, 100));
}

#[test]
fn one_window_at_a_time_in_small_views() {
    let game = Demo::new();
    let mut ui = ui(Options::vanilla(), (480, 270, Seat::Couch));
    ui.event(&game, Event::Key(Key::MainMenu));
    choose(&mut ui, &game, |i| i.act == Act::Open(Window::GameMenu));
    choose(&mut ui, &game, |i| i.act == Act::Open(Window::Save));
    assert_eq!(ui.windows(), [Window::MainMenu, Window::GameMenu, Window::Save]);
    assert_eq!(ui.shown(&game).len(), 1);
    // Another name with the keys on the screen.
    choose(&mut ui, &game, |i| matches!(i.kind, Kind::Edit { .. }));
    assert_eq!(ui.windows().last(), Some(&Window::Letters));
    for _ in 0..20 {
        choose(&mut ui, &game, |i| i.act == Act::Erase);
    }
    for c in "s2".chars() {
        choose(&mut ui, &game, |i| i.act == Act::Letter(c));
    }
    choose(&mut ui, &game, |i| i.act == Act::Done);
    let saved = choose(&mut ui, &game, |i| is_action(&i.act, &|a| matches!(a, Action::Save(_))));
    assert_eq!(saved, [Action::Save("s2".into())]);
    assert_eq!(ui.windows(), [Window::MainMenu, Window::GameMenu]);
    ui.event(&game, Event::Key(Key::Back));
    ui.event(&game, Event::Key(Key::Back));
    assert!(!ui.wants_keys() && !ui.event(&game, Event::Key(Key::Back)).taken);
}

/// A client with pages of its own is told, and no window opens; without them all is as before.
#[test]
fn savegames_and_leaving_belong_to_the_client() {
    let game = Demo::new();
    let theirs = Options { client_saves: true, client_asks: true, ..Options::plus() };
    let keys = [(Key::Save, Action::Saves { load: false }), (Key::Load, Action::Saves { load: true }), (Key::Quit, Action::AskToLeave)];
    for (key, action) in &keys {
        let mut asks = ui(theirs, (800, 600, Seat::Desk));
        assert_eq!(asks.event(&game, Event::Key(*key)).actions, std::slice::from_ref(action));
        assert!(asks.windows().is_empty());
        let mut own = ui(Options::plus(), (800, 600, Seat::Desk));
        own.event(&game, Event::Key(*key));
        assert_eq!(own.windows().len(), 1);
    }
    let mut ui = ui(theirs, (800, 600, Seat::Desk));
    for (window, action) in [(Window::Save, &keys[0].1), (Window::Load, &keys[1].1), (Window::EndGame, &keys[2].1)] {
        ui.close_all();
        ui.open(&game, Window::GameMenu);
        assert_eq!(click(&mut ui, &game, |i| i.act == Act::Open(window)), std::slice::from_ref(action));
        assert_eq!(ui.windows(), [Window::GameMenu]);
    }
}

#[test]
fn letters_and_lists() {
    let mut game = Demo::new();
    game.saves.extend(game.saves.clone());
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    ui.event(&game, Event::Letter('n'));
    assert_eq!(ui.windows(), [Window::Post]);
    // The newest letter is shown first.
    let gone = ui.event(&game, Event::Key(Key::Delete)).actions;
    assert!(gone.contains(&Action::DeleteMessage(8)));
    ui.event(&game, Event::Letter('-'));
    ui.event(&game, Event::Letter('-'));
    let gone = ui.event(&game, Event::Key(Key::Delete)).actions;
    assert!(gone.contains(&Action::DeleteMessage(6)));
    // Loading: choose with keys, scroll along.
    ui.close_all();
    ui.event(&game, Event::Key(Key::Load));
    ui.event(&game, Event::Focus(Way::Down));
    for _ in 0..19 {
        ui.event(&game, Event::Focus(Way::Down));
    }
    let s = &ui.windows[0].state;
    assert!(s.pick == Some(18) && s.scroll > 0, "{s:?}");
    // Typing a name of its own; letters that no file can have are left out.
    ui.open(&game, Window::Save);
    ui.windows[1].state.text.clear();
    "a/b: c".chars().for_each(|c| _ = ui.event(&game, Event::Letter(c)));
    assert_eq!(ui.windows[1].state.text, "ab c");
    ui.keys = false;
    let saved = ui.event(&game, Event::Key(Key::Confirm)).actions;
    assert!(saved.contains(&Action::Save("ab c".into())));
}

#[test]
fn time_passes() {
    let mut game = Demo::new();
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    assert_eq!(ui.tick(&game, 1), [Action::Play(Click::Pigeon)]);
    assert!(ui.tick(&game, 2).is_empty());
    game.messages.clear();
    assert!(ui.tick(&game, 3).is_empty());
    // A building that is gone takes its window with it.
    ui.open(&game, Window::House(place::BAKERY));
    ui.open(&game, Window::House(place::HUT));
    ui.tick(&game, 4);
    assert_eq!(ui.windows(), [Window::House(place::BAKERY)]);
}

/// What the match asks opens by itself, and can be put off.
#[test]
fn questions_of_a_window() {
    let game = Demo::foreign();
    let at = Point { x: 3, y: 4 };
    let below = Window::Extra(Extra { kind: 3, ..Extra::default() });
    let question = Window::Extra(Extra { kind: Extra::QUESTION, number: 0, at });
    for view in VIEWS {
        let mut ui = ui(Options::vanilla(), view);
        ui.open(&game, below);
        ui.open(&game, question);
        let shown = ui.shown(&game).pop().expect("the question");
        everything_fits("question", ui.size, &shown);
        assert_eq!(ui.windows(), [below, question]);
        // Return says yes, and the window below stays.
        ui.keys = false;
        let done = ui.event(&game, Event::Key(Key::Confirm)).actions;
        assert!(done.iter().any(|a| matches!(a, Action::Other(o) if o.kind == 2 && o.at == at)), "{done:?}");
        assert_eq!(ui.windows(), [below]);
        // Back says no.
        ui.open(&game, question);
        let done = ui.event(&game, Event::Key(Key::Back)).actions;
        assert!(!done.iter().any(Action::is_command), "{done:?}");
        assert_eq!(ui.windows(), [below]);
        // What it is about is gone.
        ui.open(&game, Window::Extra(Extra { kind: Extra::QUESTION, number: 0, at: Point { x: 1000, y: 0 } }));
        ui.tick(&game, 1);
        assert_eq!(ui.windows(), [below]);
    }
}

/// A name that is there already can be written over, and comes back with the order.
#[test]
fn names_of_a_window() {
    let game = Demo::foreign();
    let at = Point { x: 3, y: 4 };
    let name = Window::Extra(Extra { kind: Extra::QUESTION + 1, number: 0, at });
    for view in VIEWS {
        let mut ui = ui(Options::vanilla(), view);
        ui.open(&game, name);
        let shown = ui.shown(&game).pop().expect("the field");
        everything_fits("name", ui.size, &shown);
        ui.keys = false;
        ui.event(&game, Event::Key(Key::Erase));
        ui.event(&game, Event::Letter('o'));
        let done = ui.event(&game, Event::Key(Key::Confirm)).actions;
        assert!(done.iter().any(|a| matches!(a, Action::Named(o, text) if o.kind == 3 && o.at == at && text == "Livio")), "{done:?}");
        assert_eq!(ui.windows(), []);
    }
}

/// What the match adds to the windows of a place and of the game.
#[test]
fn buttons_of_the_match() {
    let (game, usual) = (Demo::foreign(), Demo::new());
    let gives_up = Act::Open(Window::Extra(Extra { kind: Extra::QUESTION, ..Extra::default() }));
    for view in VIEWS {
        for (game, there) in [(&game, true), (&usual, false)] {
            let mut ui = ui(Options::vanilla(), view);
            ui.open(game, Window::GameMenu);
            let shown = ui.shown(game).pop().expect("the menu");
            everything_fits("menu", ui.size, &shown);
            assert_eq!(shown.placed.items.iter().any(|i| i.act == gives_up), there);
        }
    }
}

#[test]
fn questions_of_the_match() {
    let answer = |a: &Act| matches!(a, Act::Game(Action::Answer { choice: 1, .. }));
    let mut first = first_ui();
    let mut large = ui(Options::vanilla(), (800, 600, Seat::Desk));
    let mut small = ui(Options::plus(), (480, 270, Seat::Couch));
    for ui in [&mut first, &mut large, &mut small] {
        let mut game = Demo::new();
        game.messages.clear();
        ui.open(&game, Window::Stock);
        ui.tick(&game, 900);
        game.ask(1);
        assert_eq!(ui.tick(&game, 1000), [Action::Play(Click::Pigeon)]);
        assert_eq!(ui.windows(), [Window::Stock, Window::Asked]);
        // (somebody was about to click something else)
        assert_eq!(click(ui, &game, |i| answer(&i.act)), []);
        assert_eq!(ui.windows().len(), 2);
        // later: it waits above the bar
        ui.shut(Window::Asked);
        assert!(ui.reminder(&game).is_some());
        ui.tick(&game, 1100);
        assert_eq!(ui.windows(), [Window::Stock]);
        ui.close_all();
        let n = ui.bar_items(&game).iter().position(|i| i.act == Act::Open(Window::Asked)).expect("a way back to the question");
        ui.press_bar(&game, n, &mut Vec::new());
        assert!(ui.reminder(&game).is_none());
        ui.tick(&game, 2000);
        assert_eq!(click(ui, &game, |i| answer(&i.act)), [Action::Answer { question: 1, choice: 1 }]);
        // answered: it does not come back while the order is on its way
        ui.tick(&game, 2100);
        assert!(ui.windows().is_empty() && ui.reminder(&game).is_none());
        // somebody else was faster, or there is no time left
        game.ask(2);
        ui.tick(&game, 3000);
        assert_eq!(ui.windows(), [Window::Asked]);
        game.asked = None;
        ui.tick(&game, 3100);
        assert!(ui.windows().is_empty());
    }
    // nobody is disturbed while building a road
    let mut game = Demo::new();
    large.start_road(place::FLAG, false);
    game.ask(3);
    large.tick(&game, 4000);
    assert!(!large.windows().contains(&Window::Asked) && large.reminder(&game).is_some());
}

/// The window of a lesson stands at the side until it is closed; then the task of now is above the bar.
#[test]
fn a_lesson_to_play() {
    for view in [(800, 600, Seat::Desk), (480, 270, Seat::Couch)] {
        let mut ui = ui(Options::plus(), view);
        let mut game = Demo::new();
        game.messages.clear();
        ui.tick(&game, 900);
        assert!(ui.windows().is_empty() && ui.task(&game).is_none());
        game.learn(0);
        assert_eq!(ui.tick(&game, 1000), [Action::Play(Click::Pigeon)]);
        assert_eq!(ui.windows(), [Window::Lesson]);
        // (a stick still moves the map)
        assert!(!ui.wants_keys() && ui.task(&game).is_none());
        // the next task: it stays where it is
        game.learn(1);
        assert_eq!(ui.tick(&game, 2000), [Action::Play(Click::Pigeon)]);
        assert_eq!(ui.tick(&game, 2100), []);
        assert_eq!(ui.windows(), [Window::Lesson]);
        // the way to the place: in a small view the window goes away from there
        let shows = |a: &Act| matches!(a, Act::Game(Action::GoTo(_))) || matches!(a, Act::All(all) if all.len() == 2);
        assert_eq!(click(&mut ui, &game, |i| shows(&i.act)).first(), Some(&Action::GoTo(place::FLAG)));
        assert_eq!(ui.windows().is_empty(), ui.is_small());
        // closed: each new task is above the bar
        ui.shut(Window::Lesson);
        game.learn(2);
        ui.tick(&game, 3000);
        assert!(ui.windows().is_empty());
        let above = ui.task(&game).expect("a button above the bar");
        assert_eq!(above.act, Act::Open(Window::Lesson));
        assert!(above.tip.starts_with("Set another flag"), "{}", above.tip);
        // the end opens it again, with three ways on
        game.learn(5);
        ui.tick(&game, 4000);
        assert_eq!(ui.windows(), [Window::Lesson]);
        // a controller gets there with the button for the bar, and away again
        ui.event(&game, Event::Key(Key::Bar));
        assert!(ui.wants_keys() && ui.bar.is_none());
        ui.event(&game, Event::Key(Key::Bar));
        ui.event(&game, Event::Key(Key::Back));
        // another window that is closed does not lead there
        ui.open(&game, Window::Post);
        ui.event(&game, Event::Key(Key::Back));
        assert_eq!(ui.windows(), [Window::Lesson]);
        ui.event(&game, Event::Key(Key::Bar));
        ui.event(&game, Event::Focus(Way::Down));
        let pressed = ui.event(&game, Event::Key(Key::Confirm)).actions;
        assert!(pressed.iter().any(|a| matches!(a, Action::Lesson(_))), "{pressed:?}");
        let next = click(&mut ui, &game, |i| i.act == Act::Game(Action::Lesson(0)));
        assert_eq!(next.first(), Some(&Action::Lesson(0)));
        // no lesson any more
        game.lesson = None;
        ui.tick(&game, 5000);
        assert!(ui.windows().is_empty() && ui.task(&game).is_none());
    }
}

#[test]
fn paints_without_files() {
    for game in games() {
    for view in VIEWS {
        let mut ui = ui(Options::all(), view);
        let (w, h) = ui.size();
        for (name, window) in Demo::windows() {
            ui.close_all();
            ui.open(&game, window);
            ui.keys = true;
            let draws = ui.paint(&game);
            // (without addons these are empty)
            let empty = !game.rules.trade && matches!(window, Window::Trade(_) | Window::Economy | Window::Thoughts | Window::Asked | Window::Lesson);
            assert!(draws.len() > 20 || empty, "{name}");
            for d in draws {
                let (Draw::Quad { to, .. } | Draw::Picture { to, .. } | Draw::World { to, .. }) = d;
                    // The line around a window may lie outside.
                    assert!(rect(-1, -1, w + 2, h + 2).holds(to), "{name}: {to:?} in {w}x{h}");
            }
        }
    }
    }
}

/// The interface with the game's own files, if there are any.
fn with_files(check: impl Fn(&crate::art::Art, crate::words::Language, Arc<Look>) + Sync) {
    use crate::words::Language;
    let Some(folders) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return;
    };
    for root in std::env::split_paths(&folders) {
        let art = crate::art::Art::open(&root, wusel_formats_s2::terrain::Landscape::Greenland, &Nation::ALL).unwrap();
        std::thread::scope(|s| {
            for l in [Language::English, Language::German, Language::French] {
                let look = Arc::new(art.look(&root, l));
                if look.texts.game.is_empty() {
                    eprintln!("no texts in {l:?} in {}", root.display());
                }
                let (art, check) = (&art, &check);
                s.spawn(move || check(art, l, look));
            }
        });
    }
}

#[test]
fn texts_of_the_game_fit() {
    with_files(|_, language, look| {
        let mut cut = Vec::new();
        for (game, options) in games().iter().flat_map(|g| options().map(|o| (g, o))) {
            for view in [VIEWS[0], VIEWS[2]] {
                let mut ui = Ui::new(look.clone(), options, view.0, view.1, view.2);
                for (name, window) in Demo::windows() {
                    all_states(&mut ui, game, window, |ui, s| {
                        let what = format!("{language:?} {name} {}", view.0);
                        everything_fits(&what, ui.size(), s);
                        let mut fits = |font: Font, text: &str, w: i32| {
                            let text = text.replace('\n', " ");
                            let room = look.width(font, &text);
                            let line = format!("{what}: {text:?} is {room} wide, not {w}");
                            if room > w && !cut.contains(&line) {
                                cut.push(line);
                            }
                        };
                        fits(Font::Small, &s.placed.title, s.placed.size.0 - 36);
                        for i in &s.placed.items {
                            match &i.kind {
                                Kind::Button { show: Show::Text(t, f), .. } => fits(*f, t, i.at.w - 2),
                                Kind::Text { text, font, wrap: false, .. } => fits(*font, text, i.at.w),
                                Kind::Text { text, font, wrap: true, .. } => {
                                    let lines = look.wrap(*font, text, i.at.w).len() as i32;
                                    let h = lines * (look.height(*font) + 2);
                                    assert!(h <= i.at.h, "{what}: {text:?} is {h} high, not {}", i.at.h);
                                }
                                Kind::Slider { label: Some((t, f)), .. } => fits(*f, t, i.at.w - 2 * i.at.h),
                                Kind::List { head, widths, .. } => {
                                    head.iter().zip(widths).for_each(|(t, w)| fits(Font::Medium, t, w - 6));
                                }
                                _ => {}
                            }
                        }
                    });
                }
            }
        }
        assert!(cut.is_empty(), "{}", cut.join("\n"));
    });
}

#[test]
fn pictures_of_the_game() {
    // (what only another game has comes with that game's pictures)
    let of_others = |pic: Pic| match pic {
        Pic::Good(g) => g.other().is_some(),
        Pic::Job(j) | Pic::Person { job: j, .. } => j.other().is_some(),
        Pic::Icon(_, b) | Pic::House(_, b) | Pic::HouseShadow(_, b) => b.other().is_some(),
        _ => false,
    };
    with_files(|art, _, look| {
        for (mut game, nation) in games().into_iter().flat_map(|g| Nation::ALL.map(|n| (g.clone(), n))) {
            game.nation = nation;
            let mut ui = Ui::new(look.clone(), Options::all(), 800, 600, Seat::Desk);
            ui.show_pointer = true;
            for (name, window) in Demo::windows() {
                ui.close_all();
                ui.open(&game, window);
                for d in ui.paint(&game) {
                    if let Draw::Quad { pic, part, .. } = d {
                        if of_others(pic) {
                            continue;
                        }
                        let image = art.image(pic, false).unwrap_or_else(|| panic!("{name}: no {pic:?}"));
                        let whole = rect(0, 0, image.width as i32, image.height as i32);
                        assert!(pic == Pic::White || whole.holds(part), "{name}: {part:?} of {pic:?}");
                    }
                }
            }
        }
    });
}

/// Damaged or strange data must not stop the game.
#[test]
fn survives_strange_data() {
    let mut game = Demo::new();
    game.settings = Settings::default();
    game.messages.clear();
    game.ships.clear();
    game.saves.clear();
    game.players.truncate(1);
    for view in [VIEWS[0], VIEWS[2]] {
        let mut ui = ui(Options::all(), view);
        for (_, window) in Demo::windows() {
            ui.close_all();
            ui.open(&game, window);
            for key in [Key::Next, Key::Confirm, Key::Previous, Key::Delete, Key::Confirm] {
                ui.event(&game, Event::Focus(Way::Down));
                ui.event(&game, Event::Key(key));
                ui.paint(&game);
            }
        }
    }
}

/// The first game's windows with its own pictures, if they are there.
#[test]
fn first_game() {
    use crate::first::art::FirstArt;
    use crate::look::FirstTexts;
    use crate::window::Leaf;
    use wusel_formats_s1::{Game as Files, Language as Tongue};
    let Some(root) = std::env::var_os("WUSEL_DATA_S1") else { return };
    let files = Files::open(std::path::Path::new(&root)).expect("files of the first game");
    let art = FirstArt::new(Arc::new(files.archive(Tongue::German).unwrap())).unwrap();
    {
        use crate::{gpu::Pictures, look::Pic};
        let hollow = art.image(Pic::Hollow, false).expect("the buttons of the panel");
        assert_eq!((hollow.width, hollow.height), (32, 32));
        // nothing but wood with a grey glint at the lower edge, and one dark ground in the middle
        assert!(hollow.rgba.chunks_exact(4).all(|c| c[3] == 255));
        assert_eq!(hollow.rgba.chunks_exact(4).filter(|c| c[0] <= c[2]).count(), 1);
        let at = |x: usize, y: usize| &hollow.rgba[4 * (32 * y + x)..][..3];
        assert_eq!(at(16, 16), at(8, 20));
        assert!(at(0, 0)[0] > at(16, 16)[0]);
    }
    let texts = FirstTexts(files.texts(Tongue::German).unwrap().by_name);
    let look = Arc::new(art.look(texts, Texts::default(), Language::German));
    let at = Point { x: 8, y: 8 };
    let own = [
        Leaf::Statistics,
        Leaf::Settlers,
        Leaf::Idle,
        Leaf::FoodChain,
        Leaf::MaterialChain,
        Leaf::Food,
        Leaf::Boards,
        Leaf::Coal,
        Leaf::Knights,
        Leaf::Ground(at),
    ];
    let mut wrong = Vec::new();
    let mut windows: Vec<_> = Demo::windows().into_iter().map(|w| w.1).collect();
    windows.extend(own.map(Window::First));
    for (game, view) in games().iter().flat_map(|g| VIEWS.map(|v| (g, v))) {
        for options in options() {
            let mut ui = Ui::new(look.clone(), options, view.0, view.1, view.2);
            ui.show_pointer = true;
            for &window in &windows {
                all_states(&mut ui, game, window, |ui, shown| {
                    let whole = rect(0, 0, shown.placed.size.0, shown.placed.size.1);
                    if !matches!(window, Window::Letters | Window::Asked) {
                        assert_eq!(shown.placed.size, crate::first::WINDOW);
                    }
                    for i in &shown.placed.items {
                        if !whole.holds(i.at) {
                            wrong.push(format!("{window:?}: {:?} at {:?}", i.kind, i.at));
                        }
                        if let Kind::Text { text, font, wrap: false, .. } = &i.kind {
                            if ui.look.width(*font, text) > i.at.w {
                                wrong.push(format!("{window:?}: {text:?} is too long"));
                            }
                        }
                    }
                    let twice = collisions(&shown.placed.items);
                    // Houses stand close together, as in the original.
                    let houses = matches!(window, Window::Node(_) | Window::Buildings | Window::Productivity);
                    if !twice.is_empty() && !houses {
                        wrong.push(format!("{window:?}: {twice:?} cover each other"));
                    }
                    for d in ui.paint(game) {
                        if let Draw::Quad { pic, .. } = d
                            && !matches!(pic, Pic::Letter { sign: crate::look::Sign::Own(b' '), .. })
                        {
                            if art.image(pic, false).is_none() {
                                wrong.push(format!("{window:?}: no {pic:?}"));
                            }
                        }
                    }
                });
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn windows_of_a_place_leave_it_to_be_seen() {
    let game = Demo::new();
    for options in [Options::vanilla(), Options::plus()] {
        for (x, y) in [(300, 300), (700, 300), (5, 5), (790, 595)] {
            for at in [place::CASTLE, place::FLAG, place::ROAD, place::STRONG_ENEMY, place::MINE] {
                let mut ui = ui(options, (800, 600, Seat::Desk));
                ui.event(&game, Event::Moved { x: x as f32, y: y as f32 });
                ui.press_point(&game, at);
                let a = ui.shown(&game)[0].at;
                assert!(ui.view().holds(a) && !a.contains(x, y), "{a:?} covers {x}, {y}");
                assert!(a.x == x + 40 || a.right() == x - 40, "{a:?} at {x}");
            }
        }
    }
}

#[test]
fn the_pointer_jumps_as_in_the_original() {
    let game = Demo::new();
    let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
    let act_at = |ui: &Ui, (x, y): (i32, i32)| {
        let s = ui.shown(&game).pop().expect("a window is open");
        s.placed.items.iter().rev().find(|i| i.is_live() && i.at.moved(s.at.x, s.at.y).contains(x, y)).map(|i| i.act.clone())
    };
    let wanted: [(Point, fn(&Act) -> bool); 4] = [
        (place::CASTLE, |a| *a == Act::Sub(0)),
        (place::FLAG, |a| matches!(a, Act::StartRoad { water: false, .. })),
        (place::ROAD, |a| is_action(a, &|a| matches!(a, Action::SetFlag(_)))),
        (place::STRONG_ENEMY, |a| *a == Act::Tab(0)),
    ];
    for (point, wanted) in wanted {
        ui.event(&game, Event::Moved { x: 200.0, y: 210.0 });
        ui.press_point(&game, point);
        let to = ui.take_jump().expect("the pointer jumps");
        assert!(act_at(&ui, to).is_some_and(|a| wanted(&a)), "{point:?}");
        ui.event(&game, Event::Moved { x: to.0 as f32, y: to.1 as f32 });
        ui.event(&game, Event::Key(Key::Back));
        assert_eq!(ui.take_jump(), Some((200, 210)));
    }
    // Not into houses, and not for whoever wants to keep it.
    ui.press_point(&game, place::MINE);
    assert_eq!(ui.take_jump(), None);
    ui.close_all();
    ui.options = Options::plus();
    ui.press_point(&game, place::FLAG);
    assert_eq!(ui.take_jump(), None);
}

#[test]
fn long_texts_as_in_the_original() {
    let game = Demo::new();
    let mut look = Look::plain();
    look.texts.keys = "One word after the other. ".repeat(80);
    let mut ui = Ui::new(Arc::new(look), Options::vanilla(), 1024, 768, Seat::Desk);
    ui.open(&game, Window::Keyboard);
    for (by, at) in [(2, 2), (2, 4), (-2, 2), (12, 13), (-12, 1), (-2, 0)] {
        click(&mut ui, &game, |i| i.act == Act::Scroll(by));
        assert_eq!(ui.windows[0].state.scroll, at);
    }
    for _ in 0..9 {
        click(&mut ui, &game, |i| i.act == Act::Scroll(12));
    }
    // 45 lines, of which 32 are seen
    assert_eq!(ui.windows[0].state.scroll, 45 - 32);
}

#[test]
fn military_buildings_keep_their_distance() {
    let game = Demo::new();
    for (at, some) in [(place::HOUSE, false), (place::CASTLE, true)] {
        let mut ui = ui(Options::vanilla(), (800, 600, Seat::Desk));
        ui.open(&game, Window::Node(at));
        let mut offered = Vec::new();
        for page in 0..2 {
            click(&mut ui, &game, |i| i.act == Act::Sub(page));
            for i in &ui.shown(&game)[0].placed.items {
                let builds = |a: &Action| if let Action::Build(_, b) = a { Some(*b) } else { None };
                if let Act::All(all) = &i.act {
                    offered.extend(all.iter().filter_map(|a| if let Act::Game(a) = a { builds(a) } else { None }));
                }
            }
        }
        for b in [Building::Barracks, Building::Guardhouse, Building::Watchtower] {
            assert_eq!(offered.contains(&b), some, "{b:?} at {at:?}");
        }
        assert!(offered.contains(&Building::LookoutTower) && offered.contains(&Building::Catapult));
    }
}

/// The first game's interface; its pictures and texts are not there.
fn first_ui() -> Ui {
    let look = Look { first: Some(FirstTexts::default()), ..Look::plain() };
    Ui::new(Arc::new(look), Options::vanilla(), 640, 480, Seat::Desk)
}

/// The special click with the pointer at a place of the view.
fn special_at(ui: &mut Ui, game: &Demo, (x, y): (i32, i32)) -> Vec<Action> {
    let k = ui.scale() as f32;
    ui.event(game, Event::Moved { x: x as f32 * k, y: y as f32 * k });
    let mut out = ui.event(game, Event::Pressed(Button::Right)).actions;
    out.extend(ui.event(game, Event::Released(Button::Right)).actions);
    out.retain(|a| !matches!(a, Action::Play(_)));
    out
}

fn special(ui: &mut Ui, game: &Demo, which: impl Fn(&Item) -> bool) -> Vec<Action> {
    let s = ui.shown(game).pop().expect("a window is open");
    let i = s.placed.items.iter().find(|i| i.is_live() && which(i)).expect("the control is there");
    special_at(ui, game, i.at.moved(s.at.x, s.at.y).center())
}

#[test]
fn special_clicks_on_the_map() {
    let game = Demo::new();
    let mut ui = first_ui();
    let places = [
        (place::MINE, Some(Window::House(place::MINE))),
        (place::HEADQUARTERS, Some(Window::House(place::HEADQUARTERS))),
        (place::SITE, Some(Window::House(place::SITE))),
        (place::FLAG, Some(Window::Node(place::FLAG))),
        (place::STRONG_ENEMY, Some(Window::Node(place::STRONG_ENEMY))),
        (place::FREE, None),
    ];
    for (at, window) in places {
        ui.close_all();
        assert_eq!(ui.press_special(&game, at), window.map(|_| Vec::new()), "{at:?}");
        assert_eq!(ui.windows(), Vec::from_iter(window));
    }
    // The other games do not know it.
    let mut other = self::ui(Options::vanilla(), (640, 480, Seat::Desk));
    assert_eq!(other.press_special(&game, place::MINE), None);
    // A road goes on and ends with a flag.
    ui.close_all();
    ui.start_road(place::FLAG, false);
    let done = ui.press_special(&game, Point { x: 34, y: 70 }).expect("the road ends");
    assert!(done.iter().any(|a| matches!(a, Action::BuildRoad(r) if r.route == [Direction::East; 4])), "{done:?}");
    assert!(ui.road().is_none());
}

#[test]
fn special_clicks_on_the_panel() {
    let game = Demo::new();
    let mut ui = first_ui();
    let button = |ui: &Ui, n: usize| ui.bar_items(&game)[n].at.center();
    let at = button(&ui, 0);
    assert_eq!(special_at(&mut ui, &game, at), [Action::ToggleAid]);
    // The map's button goes to the castle.
    let at = button(&ui, 2);
    assert_eq!(special_at(&mut ui, &game, at), [Action::GoTo(game.headquarters().unwrap())]);
    assert!(ui.windows().is_empty());
    // Demolition asks as after an ordinary click.
    ui.press_point(&game, place::MINE);
    ui.close_all();
    let at = button(&ui, 1);
    assert!(special_at(&mut ui, &game, at).is_empty());
    assert_eq!(ui.windows(), [Window::Demolish(place::MINE)]);
    ui.close_all();
    ui.press_point(&game, place::ROAD);
    ui.close_all();
    assert_eq!(special_at(&mut ui, &game, at), [Action::DigUpRoad(place::ROAD)]);
}

#[test]
fn a_special_click_builds_in_place_of_a_house() {
    let game = Demo::new();
    let build = Action::Build(place::BAKERY, Building::Woodcutter);
    let want = |i: &Item| is_action(&i.special, &|a| *a == build);
    let mut ui = first_ui();
    ui.open(&game, Window::Node(place::BAKERY));
    assert!(click(&mut ui, &game, want).is_empty());
    assert_eq!(ui.windows(), [Window::Node(place::BAKERY)]);
    assert_eq!(special(&mut ui, &game, want), std::slice::from_ref(&build));
    assert!(ui.windows().is_empty());
    // The same with a controller.
    ui.open(&game, Window::Node(place::BAKERY));
    assert!(choose(&mut ui, &game, want).is_empty());
    let done = ui.event(&game, Event::Key(Key::Special)).actions;
    assert!(done.contains(&build), "{done:?}");
}

#[test]
fn attack_in_the_first_game() {
    let game = Demo::new();
    let mut ui = first_ui();
    let go = |i: &Item| is_action(&i.act, &|a| matches!(a, Action::Attack { .. }));
    let soldiers = |out: Vec<Action>| match out[..] {
        [Action::Attack { soldiers, .. }] => soldiers,
        _ => panic!("{out:?}"),
    };
    ui.press_special(&game, place::STRONG_ENEMY);
    assert_eq!(soldiers(click(&mut ui, &game, go)), 12);
    // Those near and far, then one less.
    ui.press_special(&game, place::STRONG_ENEMY);
    click(&mut ui, &game, |i| i.act == Act::Count(14));
    click(&mut ui, &game, |i| i.act == Act::Count(13));
    assert_eq!(soldiers(click(&mut ui, &game, go)), 13);
}

#[test]
fn the_first_games_map_shows_one_kind_of_building() {
    let game = Demo::new();
    let mut ui = first_ui();
    let seek = Act::Open(Window::First(crate::window::Leaf::Seek));
    ui.open(&game, Window::Map);
    special(&mut ui, &game, |i| i.special == seek);
    let kind = Some(Sought::Kind(Building::Watchtower));
    click(&mut ui, &game, |i| i.act == Act::Seek(kind));
    assert_eq!((ui.windows(), ui.sought), (vec![Window::Map], kind));
    // It stays when the map is closed, until the next ordinary click.
    ui.close_all();
    ui.open(&game, Window::Map);
    assert_eq!(ui.sought, kind);
    click(&mut ui, &game, |i| i.special == seek);
    assert_eq!(ui.sought, None);
}

#[test]
fn another_size_of_the_interface() {
    for (usual, percent, view, is) in [
        (2, 100, (1920, 1080), 2),
        (2, 75, (1920, 1080), 1),
        (2, 125, (1920, 1080), 3),
        (2, 200, (1920, 1080), 4),
        (1, 75, (640, 480), 1),
        // (no room for more)
        (1, 200, (640, 480), 1),
        (3, 200, (1920, 1080), 4),
        (4, 75, (3840, 2160), 3),
    ] {
        assert_eq!(Ui::sized(usual, percent, view.0, view.1), is, "{percent} % of {usual} in {view:?}");
    }
}

/// The name of a button comes when the pointer rests on it, for a finger that taps on what is no button
/// and in the original at once.
#[test]
fn a_name_waits_for_a_pointer_that_rests() {
    let game = Demo::new();
    for (tips_rest, touch, later) in [(true, false, true), (false, false, false), (true, true, false)] {
        let mut ui = ui(Options { tips_rest, ..Options::plus() }, VIEWS[1]);
        ui.open(&game, Window::MainMenu);
        ui.touch = touch;
        let s = ui.shown(&game).pop().unwrap();
        let item = s.placed.items.iter().find(|i| i.is_live() != touch && !i.tip.is_empty());
        // (nothing of that kind may be in this window)
        let Some(item) = item else { continue };
        let (x, y) = item.at.moved(s.at.x, s.at.y).center();
        ui.tick(&game, 1000);
        ui.event(&game, Event::Moved { x: x as f32, y: y as f32 });
        ui.tick(&game, 1010);
        ui.show_pointer = false;
        let names = |ui: &Ui| ui.paint(&game).len();
        let at_once = names(&ui);
        ui.tick(&game, 1900);
        let then = names(&ui);
        assert_eq!(then > at_once, later, "rests {tips_rest}, touch {touch}: {at_once}, {then}");
        if touch {
            continue;
        }
        // the bar below the land
        ui.close_all();
        let (x, y) = ui.bar(&game)[0].at.center();
        ui.event(&game, Event::Moved { x: x as f32, y: y as f32 });
        ui.tick(&game, 5000);
        let at_once = names(&ui);
        ui.tick(&game, 5900);
        assert_eq!(names(&ui) > at_once, later, "the bar, rests {tips_rest}");
    }
}
