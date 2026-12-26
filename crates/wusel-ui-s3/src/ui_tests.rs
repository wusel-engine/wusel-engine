use super::*;
use crate::{
    demo::{Demo, scenes},
    game::*,
    guest::Guest,
    input::Mods,
    kinds::Arm,
    words::{Language, Word, good_name},
};
use std::collections::HashSet;

/// Views with their seats: the original's sizes, today's screens, and parts of
/// divided ones.
const VIEWS: [(u32, u32, Seat); 12] = [
    (640, 480, Seat::Desk),
    (800, 600, Seat::Desk),
    (1024, 768, Seat::Desk),
    (1366, 768, Seat::Desk),
    (1920, 1080, Seat::Desk),
    (2560, 1440, Seat::Desk),
    (480, 270, Seat::Couch),
    (480, 360, Seat::Couch),
    (640, 360, Seat::Couch),
    (480, 540, Seat::Couch),
    (960, 540, Seat::Couch),
    (1920, 1080, Seat::Couch),
];

/// The looks to test with: stand-ins, and with the game's files all its
/// languages.
fn looks() -> Vec<Arc<Look>> {
    let mut all = vec![Arc::new(Look::plain())];
    match std::env::var_os("WUSEL_DATA_S3") {
        Some(root) => {
            let art = crate::art::Art::open(std::path::Path::new(&root)).expect("the game's pictures");
            all.extend(Language::ALL.map(|l| Arc::new(art.look(l, crate::look::Fonts::built_in()).expect("texts"))));
        }
        None => eprintln!("WUSEL_DATA_S3 is not set: only with stand-ins for pictures and texts"),
    }
    all
}

/// The game and the interface with a scene's page open.
fn open(look: &Arc<Look>, people: People, scene: &str, view: (u32, u32, Seat), options: Options) -> (Demo, Ui) {
    open_with(Demo::new(people, 12), look, scene, view, options)
}

fn open_with(mut demo: Demo, look: &Arc<Look>, scene: &str, (w, h, seat): (u32, u32, Seat), options: Options) -> (Demo, Ui) {
    let (_, page, selection) = scenes().into_iter().find(|s| s.0 == scene).expect("scene");
    let mut ui = Ui::new(look.clone(), options, w, h, seat);
    ui.tick(&demo, 1);
    if page == Page::End {
        demo.finish();
    }
    demo.select(selection);
    ui.tick(&demo, 2);
    match page {
        Page::Message => ui.show_message(2),
        _ if ui.page() != Some(page) => ui.show(page),
        _ => {}
    }
    assert_eq!(ui.page(), Some(page), "{scene}");
    // At first nothing is chosen on these.
    for page in [Page::Shares, Page::Transport, Page::Output] {
        ui.state.choose(page, Good::Plank);
    }
    (demo, ui)
}

fn plain(scene: &str) -> (Demo, Ui) {
    open(&Arc::new(Look::plain()), People::Roman, scene, (800, 600, Seat::Desk), Options::all())
}

fn send(demo: &mut Demo, ui: &mut Ui, event: Event) -> Vec<Action> {
    let actions = ui.event(demo, event).actions;
    actions.iter().for_each(|a| demo.apply(a));
    let now = ui.now + 10;
    ui.tick(demo, now);
    actions
}

fn point(demo: &mut Demo, ui: &mut Ui, (x, y): (i32, i32)) {
    send(demo, ui, Event::Moved { x: x as f32, y: y as f32 });
}

fn click(demo: &mut Demo, ui: &mut Ui, at: (i32, i32), button: Button) -> Vec<Action> {
    point(demo, ui, at);
    let mut all = send(demo, ui, Event::Pressed(button));
    all.extend(send(demo, ui, Event::Released(button)));
    all.retain(|a| !matches!(a, Action::Play(_)));
    all
}

fn middle(ui: &Ui, at: Rect) -> (i32, i32) {
    let k = ui.scale as i32;
    (at.center().0 * k + k / 2, at.center().1 * k + k / 2)
}

/// Clicks the button with this hint or these words.
fn press(demo: &mut Demo, ui: &mut Ui, name: &str) -> Vec<Action> {
    let items = ui.shown(demo).items;
    let is = |i: &&Item| i.is_live() && (i.tip == name || matches!(&i.kind, Kind::Button(b) if b.label == name));
    let at = items.iter().find(is).unwrap_or_else(|| panic!("no button {name}")).at;
    click(demo, ui, middle(ui, at), Button::Left)
}

/// A page with everything at its place: inside, not over each other, with
/// pictures the game has.
fn check(what: &str, demo: &Demo, ui: &Ui, real: bool) {
    let faults = faults(demo, ui, real);
    assert!(faults.is_empty(), "{what}: {}", faults.join("\n"));
}

/// What is not at its place on a page, see [`check`].
fn faults(demo: &Demo, ui: &Ui, real: bool) -> Vec<String> {
    let mut faults = Vec::new();
    let shown = ui.shown(demo);
    let view = rect(0, 0, ui.size.0, ui.size.1);
    let window = shown.window.unwrap_or(view);
    if !view.holds(window) {
        faults.push(format!("window {window:?} in {view:?}"));
    }
    // (the panel is still there beside the window with the statistics)
    let area = shown.window.filter(|_| ui.small || shown.page == Some(Page::End)).unwrap_or(view);
    for i in &shown.items {
        if !area.holds(i.at) || i.at.is_empty() {
            faults.push(format!("{i:?} outside {area:?}"));
        }
        if let Kind::Text { text, wrap: true, font, .. } = &i.kind {
            let (font, lines) = item::wrapped(&ui.look, *font, shown.size, text, i.at);
            let high = lines.len() as i32 * ui.look.height(font, shown.size);
            if high > i.at.h {
                faults.push(format!("{text} needs {high} of {}", i.at.h));
            }
        }
        if ui.small && i.is_live() && (i.at.w < 23 || i.at.h < 20) {
            faults.push(format!("too small for a finger: {i:?}"));
        }
    }
    for (a, b) in layout::collisions(&shown.items) {
        faults.push(format!("{:?} over {:?}", shown.items[a], shown.items[b]));
    }
    for d in ui.paint(demo) {
        if let Draw::Quad { pic, to, .. } = d {
            if real && !ui.look.knows(pic) {
                faults.push(format!("no picture {pic:?}"));
            }
            if to.w <= 0 || to.h <= 0 {
                faults.push(format!("{pic:?} {to:?}"));
            }
        }
    }
    faults
}

fn everything(people: People) {
    everything_of(people, None);
}

fn everything_of(people: People, guest: Option<Guest>) {
    // All pages at once, so that one run tells everything there is to repair.
    let mut all_faults = Vec::new();
    for (n, look) in looks().iter().enumerate() {
        for (scene, ..) in scenes() {
            for (v, view) in VIEWS.into_iter().enumerate() {
                let all = [Options::vanilla(), Options::all()];
                // The languages differ in the length of the texts, which the
                // three sizes of the panel and one window show.
                if n > 1 && ![0, 1, 2, 6].contains(&v) {
                    continue;
                }
                for options in all {
                    let (demo, mut ui) = open_with(Demo::of(people, guest, 12), look, scene, view, options);
                    let folds = ui.shown(&demo).folds;
                    assert!(folds == 1 || ui.small || scene == "end");
                    for fold in 0..folds {
                        ui.fold = fold;
                        let here = faults(&demo, &ui, n > 0);
                        if let Some(first) = here.first() {
                            let what = format!("{people:?} {guest:?} {scene} {view:?} {} fold {fold}", look.language as u8);
                            all_faults.push(format!("{what}: {} faults, first: {first}", here.len()));
                        }
                    }
                }
            }
        }
    }
    assert!(all_faults.is_empty(), "{} pages:\n{}", all_faults.len(), all_faults[..all_faults.len().min(40)].join("\n"));
}

#[test]
fn romans_have_their_place() {
    everything(People::Roman);
}

#[test]
fn egyptians_have_their_place() {
    everything(People::Egyptian);
}

#[test]
fn asians_have_their_place() {
    everything(People::Asian);
}

#[test]
fn amazons_have_their_place() {
    everything(People::Amazon);
}

/// Their own names are as long as they are, their pages have more or fewer buttons.
#[test]
fn guests_have_their_place() {
    std::thread::scope(|s| {
        for guest in Guest::ALL {
            s.spawn(move || everything_of(guest.like(), Some(guest)));
        }
    });
}

/// A machine that needs no ammunition has no button for any.
#[test]
fn thors_hammer_needs_nothing() {
    let look = Arc::new(Look::plain());
    let makes = |guest| {
        let demo = Demo::of(People::Roman, Some(guest), 2);
        let (demo, ui) = open_with(demo, &look, "hall", VIEWS[1], Options::all());
        let is_make = |i: &&Item| matches!(i.act, Act::Game(Action::Make { .. }));
        ui.shown(&demo).items.iter().filter(is_make).count()
    };
    assert_eq!((makes(Guest::Viking), makes(Guest::Mayan)), (1, 2));
}

/// From the first choice, the cross reaches every control of every page.
#[test]
fn keys_reach_everything() {
    let look = Arc::new(Look::plain());
    for &people in People::ALL {
        for (scene, ..) in scenes() {
            for view in [VIEWS[0], VIEWS[1], VIEWS[6], VIEWS[9], VIEWS[10]] {
                let (demo, mut ui) = open(&look, people, scene, view, Options::all());
                if !ui.wants_keys() {
                    ui.event(&demo, Event::Key(Key::Bar));
                }
                ui.keys = true;
                for fold in 0..ui.shown(&demo).folds {
                    ui.fold = fold;
                    ui.choose_first(&demo);
                    let items = ui.shown(&demo).items;
                    let live = Ui::choices(&items);
                    if live.is_empty() {
                        continue;
                    }
                    let mut open = vec![ui.choice(&items).expect("a first choice")];
                    let mut seen: HashSet<usize> = open.iter().copied().collect();
                    while let Some(from) = open.pop() {
                        for way in [Way::Up, Way::Down, Way::Left, Way::Right] {
                            if let Some(to) = neighbour(&items, &live, from, way)
                                && seen.insert(to)
                            {
                                open.push(to);
                            }
                        }
                    }
                    let missing: Vec<_> = live.iter().filter(|i| !seen.contains(i)).map(|i| &items[*i]).collect();
                    assert!(missing.is_empty(), "{people:?} {scene} {view:?} fold {fold}: {missing:#?}");
                }
            }
        }
    }
}

/// Without a mouse: every page behind the tabs, a building placed, letters.
#[test]
fn a_controller_is_enough() {
    let look = Arc::new(Look::plain());
    for view in [VIEWS[1], VIEWS[6]] {
        let mut demo = Demo::new(People::Asian, 4);
        let mut ui = Ui::new(look.clone(), Options::vanilla(), view.0, view.1, view.2);
        ui.tick(&demo, 1);
        let mut pages = HashSet::new();
        for _ in 0..60 {
            send(&mut demo, &mut ui, Event::Key(Key::Next));
            pages.extend(ui.page());
        }
        assert_eq!(pages.len(), 12, "{pages:?}");
        while ui.page() != Some(Page::Build(0)) {
            send(&mut demo, &mut ui, Event::Key(Key::Next));
        }
        // The first building of the page.
        send(&mut demo, &mut ui, Event::Key(Key::Confirm));
        assert!(matches!(ui.mode(), Some(Mode::Build(_))), "{view:?}");
        assert!(!ui.wants_keys());
        let at = (view.0 as i32 - 100, 100);
        let done = click(&mut demo, &mut ui, at, Button::Left);
        assert!(matches!(done[..], [Action::Build { at: Spot::View { x, y: 100 }, .. }] if x == at.0), "{done:?}");
        assert_eq!(ui.mode(), None);
    }
    // Writing in a small view.
    let (mut demo, mut ui) = open(&look, People::Roman, "players", VIEWS[6], Options::vanilla());
    press(&mut demo, &mut ui, "Menu 247");
    assert_eq!(ui.page(), Some(Page::Letters));
    for name in ["H", "e", "y", "?"] {
        press(&mut demo, &mut ui, name);
    }
    let done = press(&mut demo, &mut ui, "Menu 81");
    assert_eq!(done, [Action::Say { text: "Hey?".into(), to: Hearers::Marked }]);
    assert_eq!(ui.page(), Some(Page::Players));
}

fn set(setting: Setting, value: u16) -> Action {
    Action::Set(setting, value)
}

/// What the match asks opens by itself, and can be put off.
#[test]
fn questions_of_the_match() {
    let (mut demo, mut ui) = plain("stock");
    demo.select("question");
    ui.tick(&demo, 1000);
    assert_eq!(ui.page(), Some(Page::Asked));
    // (somebody was about to click something else)
    assert_eq!(press(&mut demo, &mut ui, "Let them in"), []);
    assert_eq!(ui.page(), Some(Page::Asked));
    // later: it waits over the map
    send(&mut demo, &mut ui, Event::Key(Key::Back));
    assert_eq!(ui.page(), Some(Page::Stock));
    let reminder = ui.reminder(&demo).expect("a way back to the question");
    let (x, y) = reminder.at.center();
    assert!(ui.covers(&demo, Some((x * ui.scale as i32, y * ui.scale as i32))));
    ui.show(Page::Asked);
    assert!(ui.reminder(&demo).is_none());
    ui.tick(&demo, 2000);
    assert_eq!(press(&mut demo, &mut ui, "Send them away"), [Action::Answer { question: 1, choice: 1 }]);
    // answered: it does not come back while the order is on its way
    ui.tick(&demo, 2100);
    assert!(ui.page() == Some(Page::Stock) && ui.reminder(&demo).is_none());
    // somebody else was faster, or there is no time left
    demo.asked = demo.asked.map(|a| Asked { id: 2, ..a });
    ui.tick(&demo, 3000);
    assert_eq!(ui.page(), Some(Page::Asked));
    demo.asked = None;
    ui.tick(&demo, 3100);
    assert_eq!(ui.page(), Some(Page::Stock));
    // nobody is disturbed while writing or placing something
    send(&mut demo, &mut ui, Event::Key(Key::ChatAll));
    demo.select("question");
    demo.asked = demo.asked.map(|a| Asked { id: 3, ..a });
    ui.tick(&demo, 4000);
    assert!(ui.page() == Some(Page::Stock) && ui.reminder(&demo).is_some());
}

/// Every kind of button, by its hint: the numbers are those of the texts.
#[test]
fn buttons_do_what_they_say() {
    use Settler::{Bearer, Geologist, Pioneer, Thief};
    let garrison = |arm, n| set(Setting::Garrison(7, arm), n);
    let trade = |n| set(Setting::Trade(7, Good::Plank), n);
    let convert = |from, to, count| Action::Convert { from, to, count };
    let kind = |kind, reach| Action::SelectKind { kind, reach };
    let work = |work| Action::SetWork { building: 7, work };
    let make = |product, on| Action::Make { building: 7, product, on };
    let table: Vec<(&str, Vec<(&str, Action)>)> = vec![
        ("workshop", vec![("Text 85", work(Work::Stopped)), ("Text 86", work(Work::Normal))]),
        ("site", vec![
            ("Text 83", work(Work::Stopped)),
            ("Text 84", work(Work::Normal)),
            ("Text 95", work(Work::Urgent)),
            ("Text 96", work(Work::Normal)),
        ]),
        ("tower", vec![
            ("Text 113", Action::FillGarrison { building: 7, full: true }),
            ("Text 114", Action::FillGarrison { building: 7, full: false }),
            ("Text 115", garrison(Arm::Sword, 3)),
            ("Text 116", garrison(Arm::Sword, 2)),
            ("Text 117", garrison(Arm::Bow, 2)),
            ("Text 118", garrison(Arm::Bow, 1)),
            ("Text 116", garrison(Arm::Sword, 1)),
            ("Text 119", garrison(Arm::Spear, 1)),
            ("Text 120", garrison(Arm::Spear, 0)),
        ]),
        ("store", vec![
            ("Text 98", Action::SetStored { store: Some(7), good: Good::Plank, on: false }),
            ("Text 97", Action::SetStored { store: Some(7), good: Good::Plank, on: true }),
            ("Text 94", Action::ShareStoreSettings(7)),
        ]),
        ("market", vec![
            ("Text 148", work(Work::Urgent)),
            ("Text 147", work(Work::Stopped)),
            ("Text 147", work(Work::Normal)),
            ("Text 156", trade(20)),
            ("Text 157", trade(21)),
            ("Text 158", trade(20)),
            ("Text 159", trade(12)),
            ("Text 155", trade(UNLIMITED)),
            ("Text 154", trade(0)),
        ]),
        ("shipyard", vec![("Text 161", make(Product::TransportShip, false)), ("Text 167", make(Product::TradeShip, true)), ("Text 168", make(Product::TransportShip, true))]),
        ("hall", vec![("Text 161", make(Product::Machine, false)), ("Text 165", make(Product::Ammunition, true)), ("Text 162", make(Product::Machine, true))]),
        ("transport", vec![
            ("Text 98", Action::SetStored { store: None, good: Good::Plank, on: false }),
            ("Text 97", Action::SetStored { store: None, good: Good::Plank, on: true }),
        ]),
        ("jobs", vec![
            ("Text 103", set(Setting::Carriers, 25)),
            ("Text 104", set(Setting::Diggers, 30)),
            ("Text 105", set(Setting::Builders, 30)),
            ("Text 121", convert(Bearer, Geologist, 5)),
            ("Text 122", convert(Bearer, Geologist, 1)),
            ("Text 123", convert(Bearer, Thief, 5)),
            ("Text 124", convert(Bearer, Thief, 1)),
            ("Text 125", convert(Bearer, Pioneer, 5)),
            ("Text 126", convert(Bearer, Pioneer, 1)),
            ("Text 127", convert(Pioneer, Bearer, 5)),
            ("Text 128", convert(Pioneer, Bearer, 1)),
            ("Text 178", kind(Geologist, Reach::All)),
            ("Text 179", kind(Thief, Reach::All)),
            ("Text 180", kind(Pioneer, Reach::All)),
            ("Text 184", kind(Geologist, Reach::Visible)),
            ("Text 188", kind(Thief, Reach::One)),
            ("Text 189", kind(Pioneer, Reach::One)),
        ]),
        ("army", vec![
            ("Text 106", set(Setting::Recruit(Arm::Sword), 6)),
            ("Text 107", set(Setting::Recruit(Arm::Bow), 5)),
            ("Text 111", set(Setting::Recruit(Arm::Spear), 3)),
            ("Text 169", Action::Promote(Arm::Sword)),
            ("Text 172", Action::CancelPromotion),
            ("Text 243", Action::RecruitAutomatically(false)),
            ("Text 244", Action::RecruitAutomatically(true)),
        ]),
        ("players", vec![
            ("Text 145", Action::SetHearers(Hearers::All)),
        ]),
        ("specialists", vec![
            ("Text 281", Action::Do(Task::TakeLand)),
            ("Text 282", Action::Do(Task::FindResources)),
            ("Text 369", Action::Do(Task::StealGoods)),
        ]),
        ("mixed", vec![("Text 182", Action::SelectWounded), ("Text 283", Action::Do(Task::HoldPosition))]),
        ("machines", vec![("Text 280", Action::Do(Task::CollectAmmunition)), ("Text 283", Action::Do(Task::HoldPosition))]),
        ("ferry", vec![("Text 270", Action::Unload(9))]),
        ("trader", vec![("Text 274", Action::Unload(9))]),
        ("system", vec![("Text 259", Action::Save(None))]),
        ("quit", vec![("Text 231", Action::Quit)]),
        ("crush", vec![("Text 231", Action::Crush(7))]),
        ("saves", vec![("Menu 213", Action::Load("Savegame 1".into()))]),
        ("settings", vec![("Scroll at the edge", Action::SetEdgeScroll(false)), ("Scroll at the edge", Action::SetEdgeScroll(true))]),
    ];
    for (scene, steps) in table {
        let (mut demo, mut ui) = plain(scene);
        for (name, action) in steps {
            assert_eq!(press(&mut demo, &mut ui, name), [action], "{scene}: {name}");
        }
    }
}

/// Buttons whose effect is seen in the interface itself.
#[test]
fn buttons_of_the_interface() {
    let (mut demo, mut ui) = plain("smith");
    press(&mut demo, &mut ui, "Text 181");
    assert_eq!(ui.page(), Some(Page::Tools));
    assert_eq!(press(&mut demo, &mut ui, "Text 74"), []);
    assert_eq!(ui.page(), Some(Page::Build(0)));
    for (n, page) in [(75, Page::Tools), (76, Page::Population), (91, Page::Jobs), (92, Page::Army), (74, Page::Build(0))] {
        press(&mut demo, &mut ui, &format!("Text {n}{}", if n > 90 { if n == 91 { " (X)" } else { " (C)" } } else { "" }));
        assert_eq!(ui.page(), Some(page), "{n}");
    }
    press(&mut demo, &mut ui, "Text 144");
    assert_eq!(ui.page(), Some(Page::Players));
    press(&mut demo, &mut ui, "Text 143");
    assert_eq!(ui.page(), Some(Page::System));
    press(&mut demo, &mut ui, "Text 260");
    assert_eq!(ui.page(), Some(Page::Quit));
    press(&mut demo, &mut ui, "Text 232");
    assert_eq!(ui.page(), Some(Page::System));
    press(&mut demo, &mut ui, "Settings");
    assert_eq!(ui.page(), Some(Page::Settings));
    // Pulling down asks first.
    let (mut demo, mut ui) = plain("farm");
    assert_eq!(press(&mut demo, &mut ui, "Text 88"), []);
    assert_eq!(ui.page(), Some(Page::Crush));
    press(&mut demo, &mut ui, "Text 232");
    assert_eq!(ui.page(), Some(Page::Selected));
    press(&mut demo, &mut ui, "Text 88");
    assert_eq!(press(&mut demo, &mut ui, "Text 231"), [Action::Crush(7)]);
    assert_eq!(ui.page(), None, "as at the start");
    // A game that is loaded is seen, not the list it was in.
    let (mut demo, mut ui) = plain("saves");
    assert_eq!(press(&mut demo, &mut ui, "Menu 213"), [Action::Load("Savegame 1".into())]);
    assert_eq!(ui.page(), None);
    // Goods are moved in the chain.
    let (mut demo, mut ui) = plain("transport");
    let first = demo.transport[..3].to_vec();
    press(&mut demo, &mut ui, "Boards");
    press(&mut demo, &mut ui, "Text 101");
    press(&mut demo, &mut ui, "Text 101");
    assert_eq!(demo.transport[..3], [first[1], first[2], first[0]]);
    press(&mut demo, &mut ui, "Text 99");
    assert_eq!(demo.transport[..3], first);
    press(&mut demo, &mut ui, "Text 102");
    assert!(demo.transport.iter().position(|g| *g == first[0]) > Some(20));
    // Messages: seen, read, and back.
    let (mut demo, mut ui) = plain("stock");
    let done = press(&mut demo, &mut ui, "Text 173");
    assert_eq!(done, [Action::ReadMessage(3), Action::GoTo(Spot::Map(Point { x: 130, y: 90 }))]);
    assert_eq!(ui.page(), Some(Page::Message));
    assert_eq!(press(&mut demo, &mut ui, "Menu 252"), [Action::GoBack]);
    assert_eq!(ui.page(), Some(Page::Stock));
    // Alliances and who hears what.
    let (mut demo, mut ui) = plain("players");
    assert_eq!(press(&mut demo, &mut ui, "Offer an alliance"), [Action::SetAlly { player: 1, on: true }]);
    assert_eq!(press(&mut demo, &mut ui, "Text 146"), [Action::SetHears { player: 1, on: false }]);
}

#[test]
fn bars_and_numbers() {
    let (mut demo, mut ui) = plain("tools");
    let bar = |demo: &Demo, ui: &Ui, n: usize| {
        let bars = ui.shown(demo).items.into_iter().filter(|i| matches!(i.kind, Kind::Bar { .. }));
        bars.into_iter().nth(n).expect("bar").at
    };
    let at = bar(&demo, &ui, 1);
    let done = click(&mut demo, &mut ui, (at.right() - 2, at.y + 5), Button::Left);
    assert_eq!(done, [set(Setting::Production(Good::Blade), 100)]);
    assert_eq!(demo.production(Good::Blade).1, 100);
    // It follows the pointer.
    send(&mut demo, &mut ui, Event::Pressed(Button::Left));
    let done = send(&mut demo, &mut ui, Event::Moved { x: at.x as f32, y: 0.0 });
    assert_eq!(done, [set(Setting::Production(Good::Blade), 0)]);
    send(&mut demo, &mut ui, Event::Released(Button::Left));
    point(&mut demo, &mut ui, at.center());
    assert_eq!(send(&mut demo, &mut ui, Event::Wheel(1)), [set(Setting::Production(Good::Blade), 5)]);
    // Clicks add up before the game knows them.
    let arrows = ui.shown(&demo).items.into_iter().find(|i| i.number.is_some() && i.is_live()).expect("arrow");
    let mut last = Vec::new();
    for _ in 0..3 {
        ui.event(&demo, Event::Moved { x: arrows.at.x as f32 + 3.0, y: arrows.at.y as f32 + 3.0 });
        ui.event(&demo, Event::Pressed(Button::Left));
        last = ui.event(&demo, Event::Released(Button::Left)).actions;
    }
    assert_eq!(last.last(), Some(&set(Setting::Ordered(Good::Hammer), 5)));
    // As in the original, a bar does not follow and the wheel does nothing.
    let look = Arc::new(Look::plain());
    let (mut demo, mut ui) = open(&look, People::Roman, "tools", VIEWS[1], Options::vanilla());
    click(&mut demo, &mut ui, at.center(), Button::Left);
    send(&mut demo, &mut ui, Event::Pressed(Button::Left));
    assert!(send(&mut demo, &mut ui, Event::Moved { x: at.x as f32, y: at.y as f32 }).is_empty());
    send(&mut demo, &mut ui, Event::Released(Button::Left));
    assert!(send(&mut demo, &mut ui, Event::Wheel(1)).is_empty());
}

#[test]
fn clicks_on_the_map() {
    let (mut demo, mut ui) = plain("resources");
    let spot = |x, y| Spot::View { x, y };
    let at = (500, 300);
    let held = |shift, ctrl, alt| Event::Held(Mods { shift, ctrl, alt });
    ui.options.double_click = false;
    let none = held(false, false, false);
    let cases = [
        (none, Pick::Only, Go::Normal),
        (held(true, false, false), Pick::Add, Go::Then),
        (held(false, true, false), Pick::AllNear, Go::Straight),
        (held(false, false, true), Pick::SameKind, Go::Patrol),
    ];
    for (mods, pick, go) in cases {
        send(&mut demo, &mut ui, mods);
        let done = click(&mut demo, &mut ui, at, Button::Left);
        assert_eq!(done, [Action::Select { from: spot(500, 300), to: spot(500, 300), how: pick }]);
        assert_eq!(click(&mut demo, &mut ui, at, Button::Right), [Action::Go { at: spot(500, 300), how: go }]);
    }
    send(&mut demo, &mut ui, none);
    // A rectangle, seen while it is drawn.
    send(&mut demo, &mut ui, Event::Pressed(Button::Left));
    let before = ui.paint(&demo).len();
    point(&mut demo, &mut ui, (600, 400));
    assert!(ui.paint(&demo).len() > before);
    let done = send(&mut demo, &mut ui, Event::Released(Button::Left));
    assert_eq!(done, [Action::Select { from: spot(500, 300), to: spot(600, 400), how: Pick::Only }]);
    // The right button held scrolls, and gives no order.
    send(&mut demo, &mut ui, Event::Pressed(Button::Right));
    let done = send(&mut demo, &mut ui, Event::Moved { x: 630.0, y: 390.0 });
    assert_eq!(done, [Action::Scroll { dx: 30, dy: -10 }]);
    assert!(send(&mut demo, &mut ui, Event::Released(Button::Right)).is_empty());
    // A double click, as an option.
    ui.options.double_click = true;
    click(&mut demo, &mut ui, at, Button::Left);
    let done = click(&mut demo, &mut ui, at, Button::Left);
    assert!(matches!(done[..], [Action::Select { how: Pick::SameKind, .. }]));
    // Over the panel nothing of this happens.
    assert!(ui.event(&demo, Event::Moved { x: 90.0, y: 590.0 }).taken);
    assert!(click(&mut demo, &mut ui, (170, 595), Button::Right).is_empty());
    // The corner beside the slanted edge belongs to the map.
    assert!(matches!(click(&mut demo, &mut ui, (250, 160), Button::Right)[..], [Action::Go { .. }]));
    assert!(click(&mut demo, &mut ui, (250, 5), Button::Right).is_empty());
}

#[test]
fn the_small_map() {
    let (mut demo, mut ui) = plain("resources");
    // Middle of the slanted map.
    let map = panel(Size::Medium).map;
    let at = (map.x + map.w / 2, map.y + map.h / 2);
    let done = click(&mut demo, &mut ui, at, Button::Left);
    let near = |p: &Point| p.x.abs_diff(192) < 4 && p.y.abs_diff(192) < 4;
    assert!(matches!(&done[..], [Action::GoTo(Spot::Map(p))] if near(p)), "{done:?}");
    let done = click(&mut demo, &mut ui, at, Button::Right);
    assert!(matches!(&done[..], [Action::Go { at: Spot::Map(p), how: Go::Normal }] if near(p)), "{done:?}");
    // Its buttons lie beside it.
    let show = ui.map_show();
    assert_eq!(show, MapShow { land: Land::Landscape, settlers: Dots::Soldiers, buildings: true });
    let places = panel(Size::Medium);
    for (x, y) in [places.land, places.settlers, places.buildings] {
        assert!(click(&mut demo, &mut ui, (x + 10, y + 10), Button::Left).is_empty());
    }
    assert_eq!(ui.map_show(), MapShow { land: Land::Players, settlers: Dots::All, buildings: false });
    // Held, the view follows.
    point(&mut demo, &mut ui, at);
    send(&mut demo, &mut ui, Event::Pressed(Button::Left));
    let done = send(&mut demo, &mut ui, Event::Moved { x: at.0 as f32 + 9.0, y: at.1 as f32 });
    assert!(matches!(done[..], [Action::GoTo(_)]));
}

/// What the pages of the running original look like before somebody has touched them.
#[test]
fn at_the_start() {
    let look = Arc::new(Look::plain());
    let mut demo = Demo::new(People::Roman, 2);
    let mut ui = Ui::new(look, Options::vanilla(), 1024, 768, Seat::Desk);
    ui.tick(&demo, 1);
    assert_eq!(ui.page(), None);
    let of = |ui: &Ui, demo: &Demo, is: fn(&Kind) -> bool| ui.shown(demo).items.into_iter().filter(|i| is(&i.kind)).collect::<Vec<_>>();
    let marked = |k: &Kind| matches!(k, Kind::Button(b) if b.mark.is_some());
    for page in [Page::Shares, Page::Transport, Page::Output] {
        ui.show(page);
        assert!(of(&ui, &demo, marked).is_empty(), "{page:?}");
        assert!(of(&ui, &demo, |k| matches!(k, Kind::Bar { .. } | Kind::Chart { .. })).is_empty(), "{page:?}");
    }
    // Romans have 26 goods; those of others are dark, with no number.
    ui.show(Page::Transport);
    assert_eq!(of(&ui, &demo, |k| matches!(k, Kind::Button(b) if b.dot.is_some())).len(), 26);
    ui.show(Page::Stock);
    let foreign = of(&ui, &demo, |k| matches!(k, Kind::Button(b) if b.dark)).len();
    assert_eq!(foreign, 8);
    // How many there are and are being built, beside the picture.
    ui.show(Page::Build(0));
    let counts = |k: &Kind| matches!(k, Kind::Button(b) if b.counts.is_some());
    assert!(!of(&ui, &demo, counts).is_empty());
    // Two lines are the whole menu.
    ui.show(Page::System);
    let words = of(&ui, &demo, |k| matches!(k, Kind::Button(b) if b.plain && !b.label.is_empty()));
    let words: Vec<_> = words.iter().map(|i| &i.act).collect();
    assert!(matches!(words[..], [Act::All(_), Act::Show(Page::Quit)]), "{words:?}");
    // After the first page the panel is not empty any more.
    press(&mut demo, &mut ui, "Text 260");
    press(&mut demo, &mut ui, "Text 232");
    ui.close();
    assert_eq!(ui.page(), Some(Page::Build(0)));
}

/// Goods change places among those that are shown; the others keep theirs.
#[test]
fn goods_of_others_stay() {
    let (mut demo, mut ui) = plain("transport");
    let known = |g: &Good| crate::kinds::is_made_by(*g, People::Roman, None);
    demo.transport.insert(3, Good::Rice);
    demo.transport.push(Good::Gems);
    let before = demo.transport.clone();
    let foreign = |all: &[Good]| all.iter().copied().filter(|g| !known(g)).collect::<Vec<_>>();
    press(&mut demo, &mut ui, "Text 102");
    let last = demo.transport.iter().copied().filter(known).next_back();
    assert_eq!((last, foreign(&demo.transport)), (Some(before[0]), foreign(&before)));
    press(&mut demo, &mut ui, "Text 99");
    assert_eq!(demo.transport, before);
}

#[test]
fn the_large_map() {
    let look = looks().remove(0);
    let open = |options| open(&look, People::Roman, "resources", (1920, 1080, Seat::Desk), options);
    let sign = |demo: &Demo, ui: &Ui| ui.shown(demo).items.into_iter().find(|i| matches!(i.act, Act::Enlarge)).map(|i| i.at);
    let (demo, ui) = open(Options::vanilla());
    assert!(sign(&demo, &ui).is_none());
    let (mut demo, mut ui) = open(Options::plus());
    let at = middle(&ui, sign(&demo, &ui).expect("a sign"));
    let wide = panel(ui.panel).map.w;
    assert!(!click(&mut demo, &mut ui, at, Button::Left).iter().any(|a| matches!(a, Action::GoTo(_))));
    let map = ui.shown(&demo).large.expect("a large map");
    let free = ui.free();
    assert!(map.w > wide && free.holds(map.inset(-MAP_RIM)), "{map:?} in {free:?}");
    assert_eq!((map.w / 3, map.w % 3), (map.h / 2, 0));
    check("large map", &demo, &ui, false);
    // It does what the small one does.
    let to = middle(&ui, map);
    let near = |p: &Point| p.x.abs_diff(192) < 4 && p.y.abs_diff(192) < 4;
    let done = click(&mut demo, &mut ui, to, Button::Left);
    assert!(matches!(&done[..], [Action::GoTo(Spot::Map(p))] if near(p)), "{done:?}");
    let done = click(&mut demo, &mut ui, to, Button::Right);
    assert!(matches!(&done[..], [Action::Go { at: Spot::Map(p), .. }] if near(p)), "{done:?}");
    click(&mut demo, &mut ui, at, Button::Left);
    assert!(ui.shown(&demo).large.is_none());
    // Escape closes it, too, and nothing else at once.
    click(&mut demo, &mut ui, at, Button::Left);
    let page = ui.page();
    send(&mut demo, &mut ui, Event::Key(Key::Back));
    assert!(ui.shown(&demo).large.is_none() && ui.page() == page);
    // Two fingers on it.
    let map = middle(&ui, panel(ui.panel).map);
    point(&mut demo, &mut ui, map);
    assert!(ui.pinch_map(&demo, 2.0) && !ui.large && ui.pinch_map(&demo, 1.5) && ui.large);
    assert!(ui.pinch_map(&demo, -3.0) && !ui.large);
    point(&mut demo, &mut ui, (1800, 900));
    assert!(!ui.pinch_map(&demo, 5.0));
}

#[test]
fn modes() {
    let (mut demo, mut ui) = plain("resources");
    let house = crate::kinds::House::menu(0, People::Roman, None)[0];
    let name = format!("Text {}", house.name(People::Roman));
    let spot = Spot::View { x: 500, y: 300 };
    press(&mut demo, &mut ui, &name);
    assert_eq!(ui.mode(), Some(Mode::Build(house)));
    // An option keeps on placing; a right click ends it and is no order.
    assert_eq!(click(&mut demo, &mut ui, (500, 300), Button::Left), [Action::Build { house, at: spot }]);
    assert!(ui.mode().is_some());
    assert!(click(&mut demo, &mut ui, (500, 300), Button::Right).is_empty());
    assert_eq!(ui.mode(), None);
    press(&mut demo, &mut ui, &name);
    press(&mut demo, &mut ui, &name);
    assert_eq!(ui.mode(), None);
    let cases = [
        ("farm", "Text 89", Mode::WorkArea(7), Action::SetWorkArea { building: 7, at: spot }, true),
        ("shipyard", "Text 166", Mode::Dock(7), Action::PlaceDock { building: 7, at: spot }, false),
        ("landing", "Text 149", Mode::Dock(7), Action::PlaceDock { building: 7, at: spot }, false),
        ("market", "Text 151", Mode::TradePlace { building: 7, number: 1 }, Action::SetTradePlace { building: 7, number: 1, at: spot }, false),
        ("landing", "Text 153", Mode::TradePlace { building: 7, number: 3 }, Action::SetTradePlace { building: 7, number: 3, at: spot }, false),
    ];
    for (scene, button, mode, action, stays) in cases {
        let (mut demo, mut ui) = plain(scene);
        press(&mut demo, &mut ui, button);
        assert_eq!(ui.mode(), Some(mode), "{scene}");
        assert_eq!(click(&mut demo, &mut ui, (500, 300), Button::Left), [action], "{scene}");
        assert_eq!(ui.mode().is_some(), stays, "{scene}");
        // It ends with the building.
        demo.select("soldiers");
        ui.tick(&demo, 5);
        assert_eq!(ui.mode(), None);
    }
    for &people in People::ALL {
        let (mut demo, mut ui) = open(&Arc::new(Look::plain()), people, "priests", VIEWS[1], Options::vanilla());
        let cheap = crate::kinds::Miracle { people, guest: None, number: 0 };
        press(&mut demo, &mut ui, &format!("Text {}", cheap.text()));
        assert_eq!(ui.mode(), Some(Mode::Miracle(cheap)));
        assert_eq!(ui.cursor(), Pic::File(PictureRef::settler(4, 16, 0)));
        let done = click(&mut demo, &mut ui, (500, 300), Button::Left);
        assert_eq!(done, [Action::Miracle { miracle: cheap, at: spot }]);
        // Those that cost too much cannot be chosen.
        let dear = format!("Text {}", crate::kinds::Miracle { people, guest: None, number: 7 }.text());
        let items = ui.shown(&demo).items;
        assert!(items.iter().all(|i| i.tip != dear || !i.is_live()));
    }
}

/// The pointer stays as large as it is while the interface is enlarged, and its tip is where the
/// mouse is.
#[test]
fn the_pointer() {
    let look = Arc::new(Look::plain());
    for pointer_size in [100, 150, 300] {
        let options = Options { pointer_size, ..Options::vanilla() };
        let (mut demo, mut ui) = open(&look, People::Roman, "resources", VIEWS[1], options);
        let size = |of: i32| of * pointer_size / 100;
        for scale in 1..=3 {
            ui.resize(1920, 1080, Seat::Desk, Some(scale));
            point(&mut demo, &mut ui, (701, 503));
            let drawn = ui.paint_pointer();
            let [Draw::Quad { pic: Pic::Arrow(_), to, .. }] = drawn[..] else { panic!("{drawn:?}") };
            assert_eq!(to, rect(701, 503, size(12), size(19)), "enlarged {scale} times");
        }
        ui.show_pointer = false;
        assert!(ui.paint_pointer().is_empty() && !ui.has_pointer());
    }
    // somebody else paints it
    let (mut demo, mut ui) = open(&look, People::Roman, "resources", VIEWS[1], Options { pointer_size: 0, ..Options::vanilla() });
    point(&mut demo, &mut ui, (701, 503));
    assert!(ui.paint_pointer().is_empty() && ui.has_pointer());
}

#[test]
fn keys_of_the_original() {
    let (mut demo, mut ui) = plain("resources");
    let mut key = |k: Key| {
        let mut a = send(&mut demo, &mut ui, Event::Key(k));
        a.retain(|a| !matches!(a, Action::Play(_)));
        a
    };
    demo_status(&mut key);
    let (mut demo, mut ui) = plain("resources");
    for (c, page) in [('w', Page::Build(1)), ('A', Page::Stock), ('f', Page::Transport), ('z', Page::Population), ('y', Page::Population), ('v', Page::Output)] {
        send(&mut demo, &mut ui, Event::Letter(c));
        assert_eq!(ui.page(), Some(page), "{c}");
    }
    // Groups: the second press goes there.
    assert_eq!(send(&mut demo, &mut ui, Event::Letter('3')), [Action::SelectGroup { number: 3, center: false }]);
    assert_eq!(send(&mut demo, &mut ui, Event::Letter('3')), [Action::SelectGroup { number: 3, center: true }]);
    send(&mut demo, &mut ui, Event::Held(Mods { alt: true, ..Mods::default() }));
    assert_eq!(send(&mut demo, &mut ui, Event::Letter('3')), [Action::SetGroup(3)]);
    send(&mut demo, &mut ui, Event::Held(Mods::default()));
    // Return, text, return; letters are no keys meanwhile.
    send(&mut demo, &mut ui, Event::Key(Key::Confirm));
    assert!(ui.is_typing());
    "Hq p1".chars().for_each(|c| assert!(send(&mut demo, &mut ui, Event::Letter(c)).is_empty()));
    send(&mut demo, &mut ui, Event::Key(Key::Erase));
    let done = send(&mut demo, &mut ui, Event::Key(Key::Confirm));
    assert_eq!(done, [Action::Say { text: "Hq p".into(), to: Hearers::Marked }]);
    assert!(!ui.is_typing() && ui.page() == Some(Page::Output));
    send(&mut demo, &mut ui, Event::Key(Key::ChatAllies));
    send(&mut demo, &mut ui, Event::Letter('x'));
    send(&mut demo, &mut ui, Event::Key(Key::Back));
    assert!(!ui.is_typing());
    // Escape: what is selected, then the question.
    demo.select("soldiers");
    ui.tick(&demo, 99);
    assert_eq!(ui.page(), Some(Page::Selected));
    assert_eq!(send(&mut demo, &mut ui, Event::Key(Key::Back)), [Action::Deselect]);
    send(&mut demo, &mut ui, Event::Key(Key::Back));
    assert_eq!(ui.page(), Some(Page::Quit));
    send(&mut demo, &mut ui, Event::Key(Key::Back));
    assert_eq!(ui.page(), Some(Page::Output));
    // Minutes can only be skipped alone.
    assert!(send(&mut demo, &mut ui, Event::Key(Key::SkipMinute)).is_empty());
    demo.status.alone = true;
    assert_eq!(send(&mut demo, &mut ui, Event::Key(Key::SkipMinute)), [Action::SkipMinute]);
}

fn demo_status(key: &mut impl FnMut(Key) -> Vec<Action>) {
    assert_eq!(key(Key::Pause), [Action::TogglePause]);
    assert_eq!(key(Key::Wounded), [Action::SelectWounded]);
    assert_eq!(key(Key::Louder), [set(Setting::Effects, 80)]);
    assert_eq!(key(Key::Quieter), [set(Setting::Effects, 70)]);
}

#[test]
fn panel_sizes() {
    let best = |w, h| Ui::best_panel(w, h, None, None);
    assert_eq!(best(640, 480), (Size::Small, 1));
    assert_eq!(best(800, 600), (Size::Medium, 1));
    assert_eq!(best(1024, 768), (Size::Large, 1));
    assert_eq!(best(1280, 720), (Size::Medium, 1));
    assert_eq!(best(1920, 1080), (Size::Small, 2));
    assert_eq!(best(1920, 1200), (Size::Medium, 2));
    assert_eq!(best(2560, 1440), (Size::Small, 3));
    assert_eq!(best(3840, 2160), (Size::Small, 4));
    assert_eq!(Ui::best_panel(1920, 1080, Some(1), None), (Size::Large, 1));
    // The option makes it smaller; the best one fills the height, so there is nothing larger.
    let (_, mut ui) = plain("resources");
    for (percent, w, h, is) in [
        (100, 1920, 1080, (Size::Small, 2)),
        (75, 1920, 1080, (Size::Large, 1)),
        (75, 3840, 2160, (Size::Small, 3)),
        (75, 640, 480, (Size::Small, 1)),
        (200, 1920, 1080, (Size::Small, 2)),
    ] {
        ui.percent = percent;
        ui.resize(w, h, Seat::Desk, None);
        assert_eq!((ui.panel, ui.scale), is, "{percent} % in {w}x{h}");
        let smaller = (ui.scale, ui.usual_scale());
        ui.percent = 100;
        ui.resize(w, h, Seat::Desk, None);
        assert_eq!((ui.usual_scale(), ui.scale), (smaller.1, smaller.1), "{percent} % in {w}x{h}: {smaller:?}");
    }
    // The keys of the original choose one.
    let (mut demo, mut ui) = plain("resources");
    ui.resize(1920, 1080, Seat::Desk, None);
    send(&mut demo, &mut ui, Event::Key(Key::PanelSize(2)));
    assert_eq!((ui.panel, ui.scale), (Size::Large, 1));
    send(&mut demo, &mut ui, Event::Key(Key::PanelSize(2)));
    assert_eq!((ui.panel, ui.scale), (Size::Small, 2));
    assert_eq!(Ui::best_scale(480, 270), 1);
    assert_eq!(Ui::best_scale(1920, 1080), 4);
}

#[test]
fn small_views() {
    let look = Arc::new(Look::plain());
    let mut demo = Demo::new(People::Egyptian, 12);
    let mut ui = Ui::new(look, Options::vanilla(), 480, 270, Seat::Couch);
    ui.tick(&demo, 1);
    assert!(ui.is_small() && ui.page().is_none() && !ui.wants_keys());
    // The strip opens pages; beside the window they close.
    press(&mut demo, &mut ui, "Text 75");
    assert_eq!(ui.page(), Some(Page::Stock));
    click(&mut demo, &mut ui, (2, 2), Button::Left);
    assert_eq!(ui.page(), None);
    press(&mut demo, &mut ui, "Map");
    assert_eq!(ui.page(), Some(Page::Map));
    let area = ui.shown(&demo).window.expect("window");
    let done = click(&mut demo, &mut ui, (area.center().0, area.center().1 + 10), Button::Left);
    assert!(matches!(done[..], [Action::GoTo(_)]), "{done:?}");
    press(&mut demo, &mut ui, "Menu 252");
    assert_eq!(ui.page(), None);
    // Soldiers do not hide the map; a building opens its page.
    demo.select("soldiers");
    ui.tick(&demo, 50);
    assert_eq!(ui.page(), None);
    press(&mut demo, &mut ui, "Selection");
    assert_eq!(ui.page(), Some(Page::Selected));
    demo.select("market");
    ui.tick(&demo, 60);
    assert_eq!(ui.page(), Some(Page::Selected));
    // Choosing a place closes the window, or nothing could be seen.
    press(&mut demo, &mut ui, "Text 150");
    assert_eq!((ui.page(), ui.mode()), (None, Some(Mode::TradePlace { building: 7, number: 0 })));
    // Pages with several parts are turned.
    demo.select("nothing");
    ui.tick(&demo, 70);
    let (mut demo, mut ui) = open(&ui.look.clone(), People::Roman, "end", VIEWS[6], Options::vanilla());
    assert!(ui.shown(&demo).folds > 1);
    press(&mut demo, &mut ui, "Menu 78");
    assert_eq!(ui.shown(&demo).fold, 1);
}

/// Texts that are cut off in the panel, in all languages. The original has
/// the same few that are too long.
#[test]
fn few_texts_are_cut() {
    let mut cut = HashSet::new();
    // (names on the buildings: some long ones in the smallest panel)
    let (mut names, mut names_cut) = (HashSet::new(), HashSet::new());
    let mut count = 0;
    for look in looks().iter().skip(1) {
        for (scene, page, _) in scenes() {
            // Names of players and saved games are as long as they like.
            if matches!(page, Page::Saves | Page::Standing | Page::End) {
                continue;
            }
            for view in [VIEWS[0], VIEWS[1], VIEWS[2], VIEWS[6]] {
                let (demo, ui) = open(look, People::Roman, scene, view, Options::all());
                let shown = ui.shown(&demo);
                for i in &shown.items {
                    if let Kind::Button(b) = &i.kind
                        && !b.name.is_empty()
                    {
                        let what = format!("{} {:?}: {}", look.language as u8, shown.size, b.name);
                        if item::name_lines(look, shown.size, &b.name, i.at.w).1.iter().any(|l| l.ends_with("...")) {
                            names_cut.insert(what.clone());
                        }
                        names.insert(what);
                    }
                    let (text, font, width) = match &i.kind {
                        Kind::Text { text, font, wrap: false, .. } => (text, *font, i.at.w),
                        Kind::Button(b) => (&b.label, Font::Title, item::label_width(i.at, b.plain)),
                        _ => continue,
                    };
                    count += 1;
                    let (_, lines) = item::line(look, font, shown.size, text, width, i.at.h);
                    if lines.iter().any(|l| l.ends_with("...")) {
                        cut.insert(format!("{} {scene} {:?} {}: {text}", look.language as u8, shown.size, ui.small));
                    }
                }
            }
        }
    }
    let mut cut: Vec<_> = cut.into_iter().collect();
    cut.sort();
    assert!(cut.len() * 1000 <= count, "{} of {count}: {cut:#?}", cut.len());
    eprintln!("{} of {count} texts are cut: {cut:#?}", cut.len());
    eprintln!("{} of {} names are cut: {names_cut:#?}", names_cut.len(), names.len());
    assert!(names_cut.len() * 10 <= names.len());
}

/// Every message of the game fits on its page, in every language and size,
/// in the large font.
#[test]
fn messages_fit() {
    for look in looks() {
        for view in [VIEWS[0], VIEWS[1], VIEWS[2], VIEWS[6]] {
            let (mut demo, ui) = open(&look, People::Amazon, "message", view, Options::vanilla());
            for n in (190..=228).chain([338, 370, 372, 398]) {
                demo.messages[1].text = Words::Game(n, vec![]);
                let shown = ui.shown(&demo);
                let found = shown.items.iter().find_map(|i| match &i.kind {
                    Kind::Text { text, wrap: true, font, .. } => Some((text, *font, i.at)),
                    _ => None,
                });
                let (text, font, at) = found.expect("the message");
                let (used, lines) = item::wrapped(&look, font, shown.size, text, at);
                let what = format!("{} {n} {view:?}", look.language as u8);
                assert!(used == Font::Title && lines.len() as i32 * look.height(used, shown.size) <= at.h, "{what}: {lines:?}");
            }
        }
    }
}

#[test]
fn twelve_players() {
    // Twelve views on one screen of 1920 x 1080.
    let look = Arc::new(Look::plain());
    let demo = Demo::new(People::Amazon, 12);
    for i in 0..12 {
        let mut ui = Ui::new(look.clone(), Options::plus(), 480, 360, Seat::Couch);
        ui.tick(&demo, 1);
        ui.show(Page::TABS[i / 4][i % 4]);
        check(&format!("view {i}"), &demo, &ui, false);
    }
}

/// Every leaf of the statistics has its place, for few players and for a crowd.
#[test]
fn the_statistics_have_their_place() {
    for look in looks().iter().take(2) {
        for count in [1, 4, 20] {
            for view in VIEWS {
                let (mut demo, mut ui) = open_with(Demo::new(People::Asian, count), look, "statistics", view, Options::all());
                let mut seen = Vec::new();
                for leaf in 0..99 {
                    check(&format!("{count} players, {view:?}, leaf {leaf}"), &demo, &ui, false);
                    let shown = ui.shown(&demo).items;
                    let titles = shown.iter().filter_map(|i| match &i.kind {
                        Kind::Text { text, font: Font::Title, .. } => Some(text.clone()),
                        _ => None,
                    });
                    seen.extend(titles);
                    send(&mut demo, &mut ui, Event::Key(Key::Next));
                    if ui.state.first == leaf {
                        break;
                    }
                }
                for name in ["Numbers", "Occupations", "Kinds of soldiers", "Land", "Share of land", "Defeated"] {
                    assert!(seen.iter().any(|s| s == name), "{count} {view:?}: no {name}");
                }
            }
        }
    }
}

#[test]
fn statistics_by_hand() {
    for view in [VIEWS[1], VIEWS[4], VIEWS[6]] {
        let look = Arc::new(Look::plain());
        let (mut demo, mut ui) = open(&look, People::Roman, "statistics", view, Options::all());
        let curves = |ui: &Ui, demo: &Demo| {
            let items = ui.shown(demo).items;
            items.into_iter().find_map(|i| match i.kind {
                Kind::Curves { course, moment, .. } => Some((i.at, course, moment)),
                _ => None,
            })
        };
        assert!(curves(&ui, &demo).is_none());
        if ui.small {
            while curves(&ui, &demo).is_none() {
                press(&mut demo, &mut ui, "Menu 78");
            }
        } else {
            // the panel has a button for each
            press(&mut demo, &mut ui, "Goods per minute");
            assert_eq!(curves(&ui, &demo).expect("curves").1, 6);
            press(&mut demo, &mut ui, "Land");
        }
        let (at, course, moment) = curves(&ui, &demo).expect("curves");
        assert_eq!((course, moment), (0, None));
        // the mark goes with the pointer and stays
        let to = middle(&ui, at);
        point(&mut demo, &mut ui, to);
        let there = curves(&ui, &demo).expect("curves").2.expect("a time");
        assert!((1800..2600).contains(&there), "{there}");
        point(&mut demo, &mut ui, (1, 1));
        assert_eq!(curves(&ui, &demo).expect("curves").2, Some(there));
        // clicks there are none on the map
        assert_eq!(click(&mut demo, &mut ui, to, Button::Left), []);
        // with the cross: take hold of the curves, and to an earlier time
        ui.keys = true;
        ui.in_panel = true;
        ui.chosen = Some(at);
        send(&mut demo, &mut ui, Event::Key(Key::Confirm));
        send(&mut demo, &mut ui, Event::Focus(Way::Left));
        assert!(curves(&ui, &demo).expect("curves").2.expect("a time") < there);
        send(&mut demo, &mut ui, Event::Key(Key::Back));
        assert_eq!(ui.page(), Some(Page::Standing));
        press(&mut demo, &mut ui, "Menu 252");
        assert_ne!(ui.page(), Some(Page::Standing));
        // from the game menu
        ui.show(Page::System);
        press(&mut demo, &mut ui, "Statistics");
        assert_eq!((ui.page(), ui.state.moment), (Some(Page::Standing), None));
    }
}

#[test]
fn the_end() {
    let look = Arc::new(Look::plain());
    for view in [VIEWS[1], VIEWS[4], VIEWS[0], VIEWS[6]] {
        let (mut demo, mut ui) = open(&look, People::Roman, "end", view, Options::vanilla());
        // Nothing else can be done.
        send(&mut demo, &mut ui, Event::Letter('q'));
        send(&mut demo, &mut ui, Event::Key(Key::Back));
        assert_eq!(ui.page(), Some(Page::End));
        while ui.shown(&demo).items.iter().all(|i| !matches!(&i.kind, Kind::Button(b) if b.label == "Text 260")) {
            let fold = ui.shown(&demo).fold;
            send(&mut demo, &mut ui, Event::Key(Key::Next));
            assert!(ui.shown(&demo).fold > fold);
        }
        assert_eq!(press(&mut demo, &mut ui, "Text 260"), [Action::Quit]);
        assert_eq!(press(&mut demo, &mut ui, "Keep watching"), [Action::KeepWatching]);
        ui.tick(&demo, 500);
        assert_ne!(ui.page(), Some(Page::End));
    }
}

/// A client with pages of its own is told, and no page opens in the panel.
#[test]
fn savegames_and_leaving_belong_to_the_client() {
    let look = Arc::new(Look::plain());
    let theirs = Options { client_saves: true, client_asks: true, ..Options::plus() };
    let (mut demo, mut ui) = open(&look, People::Roman, "system", VIEWS[1], theirs);
    for (label, action) in [("Text 259", Action::Saves { load: false }), ("Menu 213", Action::Saves { load: true }), ("Text 260", Action::AskToLeave)] {
        assert_eq!(press(&mut demo, &mut ui, label), [action]);
        assert_eq!(ui.page(), Some(Page::System));
    }
    let (mut demo, mut ui) = open(&look, People::Roman, "resources", VIEWS[1], theirs);
    let mut said = Vec::new();
    for _ in 0..3 {
        said.extend(send(&mut demo, &mut ui, Event::Key(Key::Back)));
    }
    assert!(said.contains(&Action::AskToLeave) && ui.page() != Some(Page::Quit), "{said:?}");
}

/// A demo with a bar that counts two things.
fn counting(view: (u32, u32, Seat)) -> (Demo, Ui) {
    let mut demo = Demo::new(People::Roman, 12);
    demo.counted = Some(vec![Counted::Carriers, Counted::Good(Good::Plank)]);
    let mut ui = Ui::new(Arc::new(Look::plain()), Options::all(), view.0, view.1, view.2);
    ui.tick(&demo, 1);
    (demo, ui)
}

fn counted(demo: &Demo, ui: &Ui) -> Vec<u32> {
    let items = ui.shown(demo).items;
    items.iter().filter_map(|i| if let Kind::Count { n, on: None, .. } = i.kind { Some(n) } else { None }).collect()
}

/// The bar opens a list, there things are chosen, and a click beside it closes it.
#[test]
fn choosing_what_is_counted() {
    for view in VIEWS {
        let (mut demo, mut ui) = counting(view);
        let what = format!("{view:?}");
        let choose = Word::WhatToCount.get(ui.look.language);
        assert_eq!(counted(&demo, &ui).len(), 2, "{what}");
        check(&what, &demo, &ui, false);
        press(&mut demo, &mut ui, choose);
        check(&what, &demo, &ui, false);
        let coal = good_name(Good::Coal, ui.look.language);
        let done = press(&mut demo, &mut ui, coal);
        assert_eq!(done, [Action::Count { what: Counted::Good(Good::Coal), shown: true }], "{what}");
        assert_eq!(counted(&demo, &ui).len(), 3, "{what}");
        assert!(ui.counting, "it stays open");
        // beside it, on the land: nothing is selected
        let at = (if ui.small { 12 } else { view.0 as i32 / 2 }, view.1 as i32 * 4 / 5);
        assert_eq!(click(&mut demo, &mut ui, at, Button::Left), [], "{what}");
        assert!(!ui.counting);
        assert_eq!(click(&mut demo, &mut ui, at, Button::Left).len(), 1, "{what}: now it is");
        press(&mut demo, &mut ui, choose);
        send(&mut demo, &mut ui, Event::Key(Key::Back));
        assert!(!ui.counting && ui.page() != Some(Page::Quit), "{what}");
    }
}

/// Ready numbers are one press away, those of now can be kept, and pulling changes their order.
#[test]
fn ready_numbers_and_their_order() {
    for view in VIEWS {
        let (mut demo, mut ui) = counting(view);
        let what = format!("{view:?}");
        let choose = Word::WhatToCount.get(ui.look.language);
        press(&mut demo, &mut ui, choose);
        let (sets, keep) = demo.counter_sets();
        let done = press(&mut demo, &mut ui, &sets[1].name);
        assert_eq!(done, [Action::CountAll(sets[1].all.clone())], "{what}");
        assert_eq!(demo.counted.as_ref(), Some(&sets[1].all));
        check(&what, &demo, &ui, false);
        assert_eq!(press(&mut demo, &mut ui, &keep.unwrap()), [Action::KeepCounters], "{what}");
        let places: Vec<Rect> = {
            let items = ui.shown(&demo).items;
            items.iter().filter(|i| matches!(i.kind, Kind::Count { on: None, .. })).map(|i| i.at).collect()
        };
        assert_eq!(places.len(), 3, "{what}");
        let [first, _, last] = [0, 1, 2].map(|i| middle(&ui, places[i]));
        point(&mut demo, &mut ui, first);
        send(&mut demo, &mut ui, Event::Pressed(Button::Left));
        point(&mut demo, &mut ui, last);
        ui.paint(&demo);
        let done = send(&mut demo, &mut ui, Event::Released(Button::Left));
        let all = &sets[1].all;
        assert_eq!(done, [Action::CountAll(vec![all[1], all[2], all[0]])], "{what}");
        assert!(ui.counting, "that was no press");
    }
}

/// How much shall lie in stock is one quiet line until somebody presses it.
#[test]
fn what_shall_lie_in_stock() {
    for look in &looks() {
        for view in VIEWS {
            let (mut demo, mut ui) = open(look, People::Roman, "stock", view, Options::all());
            let what = format!("{view:?} {}", look.language as u8);
            demo.has_targets = true;
            // (in small views the page has several parts)
            let has_line = |ui: &Ui, demo: &Demo| ui.shown(demo).items.iter().any(|i| i.act == Act::Targets);
            ui.fold = (0..ui.shown(&demo).folds).find(|&fold| {
                ui.fold = fold;
                has_line(&ui, &demo)
            }).unwrap_or_else(|| panic!("{what}: no line"));
            demo.has_targets = false;
            let without = ui.shown(&demo).items.len();
            demo.has_targets = true;
            let shown = ui.shown(&demo);
            let (size, items) = (shown.size, shown.items);
            assert_eq!(items.len(), without + 1, "{what}");
            check(&what, &demo, &ui, false);
            let line = items.iter().find(|i| i.act == Act::Targets).unwrap_or_else(|| panic!("{what}: no line"));
            assert!(!line.tip.is_empty());
            let Kind::Button(b) = &line.kind else { panic!("{what}: not to be pressed") };
            let (_, words) = item::line(look, Font::Title, size, &b.label, item::label_width(line.at, b.plain), line.at.h);
            assert!(words.iter().all(|w| !w.ends_with("...")), "{what}: {words:?}");
            let at = middle(&ui, line.at);
            click(&mut demo, &mut ui, at, Button::Left);
            assert!(ui.shown(&demo).items.len() > without + 2, "{what}: nothing to change it with");
            check(&what, &demo, &ui, false);
        }
    }
}

/// The strength is a button to the soldiers by arm and rank, which have their place in all
/// languages and views.
#[test]
fn soldiers_by_rank() {
    for look in &looks() {
        for view in VIEWS {
            let (mut demo, mut ui) = open(look, People::Roman, "army", view, Options::all());
            let recruits = ui.shown(&demo).items.len();
            press(&mut demo, &mut ui, Word::Ranks.get(look.language));
            let folds = ui.shown(&demo).folds;
            assert!(folds == 1 || ui.small);
            let mut texts = Vec::new();
            for fold in 0..folds {
                ui.fold = fold;
                check(&format!("{view:?} {} fold {fold}", look.language as u8), &demo, &ui, false);
                let items = ui.shown(&demo).items;
                texts.extend(items.into_iter().filter_map(|i| if let Kind::Text { text, .. } = i.kind { Some(text) } else { None }));
            }
            for there in ["128", "12/140", "III"] {
                assert!(texts.iter().any(|t| t == there), "{view:?}: no {there} in {texts:?}");
            }
            ui.fold = 0;
            press(&mut demo, &mut ui, Word::Ranks.get(look.language));
            assert_eq!(ui.shown(&demo).items.len(), recruits);
        }
    }
    let (demo, ui) = open(&Arc::new(Look::plain()), People::Roman, "army", VIEWS[1], Options::vanilla());
    assert!(!ui.shown(&demo).items.iter().any(|i| i.tip == Word::Ranks.get(ui.look.language)));
}

/// The right button leads there, in the bar and in the list.
#[test]
fn from_a_number_to_what_it_counts() {
    for (view, open) in VIEWS.into_iter().flat_map(|v| [(v, false), (v, true)]) {
        let (mut demo, mut ui) = counting(view);
        ui.counting = open;
        let items = ui.shown(&demo).items;
        let of = |shown| items.iter().filter(move |i| matches!(i.kind, Kind::Count { on, .. } if on == shown)).map(|i| i.at);
        let bar = of(None).zip([Counted::Carriers, Counted::Good(Good::Plank)]);
        // (the first one in the list that is not in the bar)
        let list = of(Some(false)).take(1).map(|at| (at, Counted::Diggers));
        let all: Vec<_> = bar.chain(list).collect();
        assert_eq!(all.len(), 2 + usize::from(open));
        for (at, what) in all {
            let at = middle(&ui, at);
            assert_eq!(click(&mut demo, &mut ui, at, Button::Right), [Action::Find(what)], "{view:?}");
        }
        assert_eq!(ui.counting, open);
    }
}

/// Every good has a name in files that stays the same.
#[test]
fn counted_by_name() {
    let ids: HashSet<String> = Counted::all().map(Counted::id).collect();
    assert_eq!(ids.len(), Counted::all().count());
    assert!(Counted::all().all(|c| Counted::from_id(&c.id()) == Some(c)));
    for id in ["carriers", "plank", "stone", "coal", "iron"] {
        assert!(Counted::from_id(id).is_some(), "{id}");
    }
    assert_eq!(Counted::from_id("nothing"), None);
}

/// No bar while a window or the table at the end has the view, or without the option.
#[test]
fn no_bar() {
    let (mut demo, mut ui) = counting((480, 270, Seat::Couch));
    ui.show(Page::Stock);
    assert_eq!(counted(&demo, &ui), []);
    let (_, ui) = counting((800, 600, Seat::Desk));
    demo.counted = None;
    assert_eq!(counted(&demo, &ui), []);
}
