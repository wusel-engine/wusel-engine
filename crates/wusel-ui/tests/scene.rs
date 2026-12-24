//! A page as a scene: boards at their places, houses that can be pressed,
//! things that light up and move, ways of the focus.

use std::rc::Rc;
use wusel_input::{
    action::{Action, Context},
    draw::Image,
    input::Out,
    mapper::{Act, Phase},
};
use wusel_ui::{
    draw::{Cmd, List, Pic},
    geom::{Dir, Rect},
    node::{Node, id},
    page::{Body, Item, Items, Page},
    scene::Scene,
    screen::{Room, Screen},
    skin::{self, Backdrop, Go, Skin},
    text::Fonts,
    theme::Theme,
    ui::{Spot, Ui, What},
};

const VILLAGE: &str = "
[layout wide]
picture = village
evening = night
near = near
size = 1600 900
keep = 200 130 1100 640
least = 1000 600
fade = 0.1 0.2
[place play]
at = 400 300
pin = 0.5 1
line = 200 300 600 300
area = 300,300 500,300 500,450 300,450
lit = painted 300 300 200 150 part
pressed = push 300 300 200 150
stand = 400,460,100
ways = right:options down:people
[place options]
at = 600 300
pin = 0.5 1
line = 500 300 1200 300
lit = glow 550 300 200 150 light
stand = 700 460
ways = left:play down:more
[place locked]
at = 1100 500
locked = closed 1000 500 200 100
[place people]
ways = up:play
[box more]
at = 200 660 500 110
[road play options]
through = 500,600
[moving carrier]
picture = carrier
frames = 4
rows = 8
size = 40 60
path = 0,800,100 1600,800,100
speed = 100
back = true
[moving smoke]
picture = smoke
size = 40 40
pin = 0.5 0.5
path = 1000,200
many = 4
";

struct Village(Theme, Rc<Scene>);

impl Skin for Village {
    fn theme(&self) -> &Theme {
        &self.0
    }
    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        (&*page.kind == "start").then(|| skin::scene(&self.1, page, room, &self.0, |i| skin::item_button(i, room)))?
    }
    fn backdrop(&self, _: &Page) -> Backdrop {
        Backdrop::Scene(self.1.clone())
    }
    fn go(&self, _: &str, _: &str) -> Go {
        Go::Cut
    }
    fn pictures(&self) -> Vec<(String, Image)> {
        let one = |w: u32, h: u32| Image { w, h, rgba: vec![255; (w * h * 4) as usize] };
        let names = ["village", "night", "lamps", "near", "painted", "push", "glow", "closed", "carrier", "smoke", "settler", "settler.seat"];
        names.iter().map(|n| (n.to_string(), if *n == "near" { one(200, 112) } else { one(16, 9) })).collect()
    }
}

fn page(play: &str) -> Page {
    let item = |i: &str, name: &str| Item { help: "Help".into(), ..Item::new(i, name) };
    let main = vec![Item { first: true, ..item("play", play) }, item("options", "Options"), Item { locked: true, ..item("locked", "Ranked") }];
    let more = vec![item("people", "People")];
    Page::new("start", "start", "Village").with("main", Body::Items(Items::new("main", main))).with("more", Body::Items(Items::new("m", more)))
}

fn village(play: &str, screen: Screen, marker: bool) -> Ui {
    with(VILLAGE, play, screen, marker)
}

fn with(scene: &str, play: &str, screen: Screen, marker: bool) -> Ui {
    let scene = Scene::read("village", scene).unwrap();
    assert_eq!(scene.check(), [""; 0]);
    let mut theme = Theme::default();
    theme.quick = 0.0;
    if marker {
        theme.read("marker.picture = settler\nmarker.frames = 4\nmarker.rows = 8\nmarker.w = 40\nmarker.h = 60\nmarker.speed = 1000").unwrap();
    }
    let mut ui = Ui::new(Rc::new(Village(theme, Rc::new(scene))), fonts(), screen);
    ui.open(page(play));
    ui.join(0);
    // the first push only shows where somebody is
    act(&mut ui, Action::Right);
    ui.tick(0.5);
    ui.paint(0.5);
    ui
}

fn fonts() -> Fonts {
    let mut f = Fonts::default();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf")] {
        f.add(name, std::fs::read(folder.join(file)).unwrap());
    }
    f
}

fn act(ui: &mut Ui, action: Action) {
    for phase in [Phase::Down, Phase::Up] {
        ui.take(0, &Out::Act(Act { context: Context::Menu, action, phase, amount: 1.0 }));
    }
}

fn sprites(list: &List, pic: &str) -> Vec<(Rect, u8)> {
    let pic: Pic = id(pic);
    list.cmds.iter().filter_map(|c| if let Cmd::Sprite { pic: p, at, tint, .. } = c { (*p == pic).then_some((*at, tint[3])) } else { None }).collect()
}

const SIZES: [(f32, f32); 6] = [(1920.0, 1080.0), (1280.0, 720.0), (1280.0, 800.0), (2560.0, 1080.0), (3840.0, 2160.0), (1024.0, 768.0)];

#[test]
fn boards_stand_at_their_places_and_make_room() {
    for (w, h) in SIZES {
        for play in ["Play", "Ein ziemlich langes Wort", "Spielen und noch viel länger als alles andere"] {
            let mut ui = village(play, Screen::new(w, h), false);
            // (nobody has to draw a match behind it)
            assert!(!ui.live());
            ui.paint(1.0);
            assert_eq!(ui.problems(), [""; 0], "{w}x{h} {play}");
            assert_eq!(ui.unreachable(0), [], "{w}x{h}");
            let (a, b) = (ui.rect(id("play")).unwrap(), ui.rect(id("options")).unwrap());
            assert!(!a.overlaps(&b, 0.5) && (a.bottom() - b.bottom()).abs() < 2.0, "{a:?} {b:?}");
            // on the picture, not somewhere on the page
            let k = (w / 1600.0).max(h / 900.0);
            let y = (h - 900.0 * k) / 2.0 + 300.0 * k;
            assert!((a.bottom() - y).abs() < 2.0, "{a:?} {y}");
        }
    }
}

#[test]
fn where_the_window_does_not_suit_the_usual_arrangement_comes() {
    let mut ui = village("Play", Screen::new(900.0, 1600.0), false);
    let list = ui.paint(1.0).list.clone();
    assert!(ui.texts().iter().any(|t| t.text.contains("Play")) && ui.texts().iter().any(|t| t.text.contains("People")));
    assert_eq!(ui.problems(), [""; 0]);
    // the picture is still behind it, without what moves
    assert!(list.pictures().any(|p| p == id("village")) && sprites(&list, "carrier").is_empty());
}

#[test]
fn the_house_belongs_to_the_board() {
    let mut ui = village("Play", Screen::new(1600.0, 900.0), false);
    ui.paint(1.0);
    let tap = |ui: &mut Ui, x: f32, y: f32| {
        ui.take(0, &Out::Pointer { x, y, warp: false });
        act(ui, Action::Click);
        ui.tick(1.1).into_iter().filter(|e| e.what == What::Press).map(|e| e.id).collect::<Vec<_>>()
    };
    assert_eq!(tap(&mut ui, 310.0, 440.0), [id("play")]);
    assert_eq!(tap(&mut ui, 290.0, 440.0), []);
}

#[test]
fn ways_lead_where_the_scene_says() {
    let ui = village("Play", Screen::new(1600.0, 900.0), false);
    let mut ui = ui;
    ui.paint(1.0);
    let at = |i: &str| Spot { id: id(i), index: 0 };
    let go = |ui: &Ui, from: &str, d: Dir| ui.neighbour(0, 0, at(from), d, false);
    assert_eq!(go(&ui, "play", Dir::Right), Some(at("options")));
    assert_eq!(go(&ui, "options", Dir::Left), Some(at("play")));
    // by the name of the entry, and by that of the box it is in
    let people = go(&ui, "play", Dir::Down);
    assert!(people.is_some() && people == go(&ui, "options", Dir::Down) && people != Some(at("locked")), "{people:?}");
    // nothing is said: what is nearest there
    assert_eq!(go(&ui, "options", Dir::Right), Some(at("locked")));
}

#[test]
fn what_somebody_is_at_is_lit_and_goes_out_again() {
    let mut ui = village("Play", Screen::new(1600.0, 900.0), false);
    ui.paint(1.0);
    act(&mut ui, Action::Right);
    ui.tick(1.0);
    let lit = |ui: &mut Ui, now: f64| {
        let f = ui.paint(now);
        let (list, again) = (f.list.clone(), f.again);
        (sprites(&list, "painted").first().map(|s| s.1), sprites(&list, "glow").first().map(|s| s.1), again)
    };
    assert_eq!(ui.focused(0).unwrap().id, id("options"));
    // however long nothing has moved before, it begins now
    let (_, half, again) = lit(&mut ui, 1.09);
    assert!(half.is_some_and(|t| t > 20 && t < 255) && again, "{half:?}");
    lit(&mut ui, 1.18);
    assert_eq!(lit(&mut ui, 1.27).1, Some(255));
    let still = (0..8).map(|n| lit(&mut ui, 1.4 + 0.1 * f64::from(n))).last().unwrap();
    assert_eq!(still, (None, Some(255), false));
    act(&mut ui, Action::Left);
    ui.tick(5.0);
    lit(&mut ui, 5.0);
    let (play, options, _) = lit(&mut ui, 5.05);
    assert!(play.is_some_and(|t| t > 120 && t < 220) && options.is_some_and(|t| t > 120 && t < 220), "{play:?} {options:?}");
    assert_eq!(lit(&mut ui, 5.15).0, Some(255));
    let (play, options, again) = (0..8).map(|n| lit(&mut ui, 5.25 + 0.1 * f64::from(n))).last().unwrap();
    assert_eq!((play, options, again), (Some(255), None, false));
    // what cannot be used looks like it
    assert_eq!(sprites(ui.paint(7.0).list, "closed").len(), 1);
}

#[test]
fn moving_pictures_are_few_a_second_and_none_when_calm() {
    let mut ui = village("Play", Screen::new(1600.0, 900.0), false);
    ui.paint(9.0);
    let (mut changed, mut last) = (0, f64::INFINITY);
    for n in 1..=600 {
        let f = ui.paint(10.0 + f64::from(n) / 60.0);
        changed += i32::from(f.changed);
        assert!(!f.again && f.next <= 0.067, "{}", f.next);
        last = f.next;
    }
    assert!((149..=151).contains(&changed) && last > 0.0, "{changed}");
    let list = ui.paint(21.0).list.clone();
    assert_eq!((sprites(&list, "carrier").len(), sprites(&list, "smoke").len()), (1, 4));
    // it is hidden by what is nearer
    assert!(list.cmds.iter().any(|c| matches!(c, Cmd::Sprite { pic, behind: Some(b), .. } if *pic == id("carrier") && b.pic == id("near") && b.near == 100.0)));
    ui.calm = true;
    ui.paint(22.0);
    let f = ui.paint(23.0);
    assert!(!f.changed && !f.again && f.next == f64::INFINITY);
}

#[test]
fn the_evening_comes_over_the_picture() {
    let mut ui = village("Play", Screen::new(1600.0, 900.0), false);
    let shown = |ui: &mut Ui, now: f64| {
        let list = ui.paint(now).list;
        let of = |p: &str| list.cmds.iter().find_map(|c| if let Cmd::Picture { pic, tint, .. } = c { (*pic == id(p)).then_some(tint[3]) } else { None });
        (of("village"), of("night"))
    };
    assert_eq!(shown(&mut ui, 1.0), (Some(255), None));
    ui.hour = 18.75;
    assert_eq!(shown(&mut ui, 2.0), (Some(255), Some(128)));
    ui.hour = 23.0;
    assert_eq!(shown(&mut ui, 3.0), (None, Some(255)));
}

#[test]
fn the_lamps_are_lit_as_it_gets_dark() {
    let scene = VILLAGE.replace("evening = night", "dusk = 808080\nlamps = lamps") + "\n[moving flames]\npicture = glow\nsize = 20 20\npath = 500,500\nlight = true\n";
    let mut ui = with(&scene, "Play", Screen::new(1600.0, 900.0), false);
    let shown = |ui: &mut Ui, now: f64| {
        let list = ui.paint(now).list;
        let land = list.cmds.iter().find_map(|c| if let Cmd::Picture { pic, tint, .. } = c { (*pic == id("village")).then_some(*tint) } else { None });
        let lamps = list.cmds.iter().find_map(|c| if let Cmd::Sprite { pic, at, tint, light, .. } = c { (*pic == id("lamps")).then_some((*at, tint[3], *light)) } else { None });
        (land.unwrap(), lamps)
    };
    let all = Rect::new(0.0, 0.0, 1600.0, 900.0);
    assert_eq!(shown(&mut ui, 1.0), ([255; 4], None));
    ui.hour = 18.75;
    assert_eq!(shown(&mut ui, 2.0).1, Some((all, 128, true)));
    ui.hour = 23.0;
    assert_eq!(shown(&mut ui, 3.0), ([128, 128, 128, 255], Some((all, 255, true))));
    // who walks there is in the dark, what glows is not
    let list = ui.paint(3.1).list;
    let tint = |p: &str| list.cmds.iter().find_map(|c| if let Cmd::Sprite { pic, tint, .. } = c { (*pic == id(p)).then_some(*tint) } else { None });
    assert_eq!((tint("carrier"), tint("glow")), (Some([128, 128, 128, 255]), Some([255; 4])));
}

#[test]
fn a_settler_walks_along_the_road() {
    let mut ui = village("Play", Screen::new(1600.0, 900.0), true);
    ui.paint(1.0);
    let feet = |ui: &mut Ui, now: f64| {
        let list = ui.paint(now).list.clone();
        assert_eq!(sprites(&list, "settler").len(), 1);
        assert_eq!(sprites(&list, "settler.seat").len(), 1);
        let r = sprites(&list, "settler")[0].0;
        (r.center().0.round(), r.bottom().round())
    };
    assert_eq!(feet(&mut ui, 1.1), (400.0, 460.0));
    act(&mut ui, Action::Right);
    ui.tick(1.2);
    let start = feet(&mut ui, 1.2);
    assert_eq!(start, (400.0, 460.0));
    // down to the bend and up again
    let bend = (0..40).map(|n| feet(&mut ui, 1.2 + f64::from(n) / 60.0)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!(bend.1 > 570.0 && (bend.0 - 500.0).abs() < 30.0, "{bend:?}");
    assert_eq!(feet(&mut ui, 2.0), (700.0, 460.0));
    // at something without a place of its own nobody stands: it waits
    act(&mut ui, Action::Down);
    ui.tick(2.1);
    let at = ui.focused(0).unwrap().id;
    assert!(at != id("options") && at != id("play") && at != id("locked"));
    assert_eq!(feet(&mut ui, 3.0), (700.0, 460.0));
}
