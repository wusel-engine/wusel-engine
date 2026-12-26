//! Boxes of several pictures and letters of metal, without a graphics card:
//! what is to be drawn.

use std::rc::Rc;
use wusel_input::{
    action::{Action, Context},
    draw::Image,
    input::Out,
    mapper::{Act, Phase},
};
use wusel_ui::{
    art::Slant,
    draw::{Cmd, List, Pic},
    geom::Rect,
    node::*,
    page::{Body, Page},
    screen::Screen,
    skin::Plain,
    text::Fonts,
    theme::Plate,
    ui::Ui,
};

const LOOKS: &str = "
button.picture = plank
button.picture_focus = lit
button.edges = 40 12 40 12
button.repeat = x
button.variants = 3
button.letters = cut
button.letters_focus = gilded
button.over1 = rim
button.over1_paint = true
button.evening = 808080
look.stone.picture = stone
look.stone.letters = gilded
look.sign = button
look.sign.picture = plain
look.sign.picture_focus =
look.sign.picture_chosen = green
look.sign.variants = 0
look.wall.picture = plain
look.wall.repeat = both
look.wall.wide = wall
look.wall.wide_dusk = 0.3
look.wall.wide_edge = 26
look.wall.wide_scale = 0.5
look.wall.edge = 8
look.bare.picture = plain
look.bare.wide = nowhere
look.chain.picture = chain
look.chain.repeat = y
letters.cut.bevel = 2
letters.cut.upper = 000000c0
letters.gilded.top = ffffff
letters.gilded.ink = ffcc00
letters.gilded.halo = 6
letters.gilded.halo_color = 000000a0
ring_picture = ring
switch.picture = lever
switch.frames = 5
";

/// A page with these nodes at noon or in the evening, seen for three seconds;
/// the first has the focus.
fn shown(hour: f32, nodes: impl Fn() -> Vec<Node> + 'static) -> Ui {
    let one = || Image { w: 200, h: 100, rgba: vec![255; 80000] };
    let names = ["plain", "green", "plank.1", "plank.2", "plank.3", "lit", "rim", "stone", "chain", "ring", "lever", "wall"];
    let skin = Plain::read(LOOKS, names.iter().map(|n| (n.to_string(), one())).collect()).unwrap();
    let mut fonts = Fonts::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf")] {
        fonts.add(name, std::fs::read(dir.join(file)).unwrap());
    }
    let mut ui = Ui::new(Rc::new(skin), fonts, Screen::new(1920.0, 1080.0));
    ui.hour = hour;
    let nodes = Rc::new(nodes);
    ui.open(Page::new("p", "own", "").with("main", Body::Own(Rc::new(move |_| column(nodes()).align(Align::Start, Align::Start)))));
    ui.join(0);
    ui.focus(0, "first", 0);
    // shown to whoever uses a controller
    for phase in [Phase::Down, Phase::Up] {
        ui.take(0, &Out::Act(Act { context: Context::Menu, action: Action::Down, phase, amount: 1.0 }));
    }
    for n in 1..90 {
        ui.tick(n as f64 / 30.0);
        ui.paint(n as f64 / 30.0);
    }
    ui
}

/// What is painted for them, what is wrong with it, and where the `last` is.
fn painted(hour: f32, nodes: impl Fn() -> Vec<Node> + 'static) -> (List, Vec<String>, Rect) {
    let mut ui = shown(hour, nodes);
    let at = ui.rect(id("last")).unwrap_or_default();
    let mut list = List::default();
    list.append(ui.paint(3.0).list);
    (list, ui.problems(), at)
}

fn frames(l: &List) -> Vec<(Pic, Rect, wusel_ui::draw::Color)> {
    l.cmds.iter().filter_map(|c| if let Cmd::Nine { pic, at, tint, .. } = c { Some((*pic, *at, *tint)) } else { None }).collect()
}

fn board(name: &str) -> Node {
    press(name, row(vec![label("Free play")]).width(Len::Units(400.0)))
}

#[test]
fn an_entry_has_its_own_plank_and_layers() {
    let (l, wrong, _) = painted(12.0, || (0..12).map(|n| board(&format!("b{n}")).plate(Plate::Button).paint([1, 2, 3, 255])).collect());
    assert!(wrong.is_empty(), "{wrong:?}");
    let all = frames(&l);
    let kinds: Vec<usize> = ["plank.1", "plank.2", "plank.3"].iter().map(|n| all.iter().filter(|f| f.0 == id(n)).count()).collect();
    // (the first has the focus)
    assert!(kinds.iter().sum::<usize>() == 11 && kinds.iter().all(|k| *k > 0), "{kinds:?}");
    let rims: Vec<_> = all.iter().filter(|f| f.0 == id("rim")).collect();
    assert!(rims.len() == 12 && rims.iter().all(|r| r.2 == [1, 2, 3, 255]), "{rims:?}");
    // the same at the next picture: nothing jumps
    assert_eq!(frames(&painted(12.0, || (0..12).map(|n| board(&format!("b{n}")).plate(Plate::Button).paint([1, 2, 3, 255])).collect()).0), all);
}

#[test]
fn the_focus_has_its_picture_its_letters_and_its_ring() {
    let (l, _, _) = painted(12.0, || vec![board("first").plate(Plate::Button), board("other").plate(Plate::Button), note("Small text")]);
    let count = |n: &str| frames(&l).iter().filter(|f| f.0 == id(n)).count();
    assert_eq!((count("lit"), count("ring")), (1, 1));
    let made: Vec<_> = l.cmds.iter().filter_map(|c| if let Cmd::Letters { made, .. } = c { Some(made.clone()) } else { None }).collect();
    assert_eq!(made.len(), 2, "small text stays plain");
    assert!(made[0].halo > 0.0 && made[0].ink[0] == [255; 4] && made[0].ink[1] == [255, 204, 0, 255]);
    assert!(made[1].halo == 0.0 && made[1].bevel == 2.0 && made[1].ink[0] == made[1].ink[2]);
}

/// Without a picture for the focus a box keeps the one of its state.
#[test]
fn chosen_and_in_focus_at_once() {
    let (l, _, _) = painted(12.0, || vec![board("first").look("sign").chosen(true), board("other").look("sign")]);
    let count = |n: &str| frames(&l).iter().filter(|f| f.0 == id(n)).count();
    assert_eq!((count("green"), count("plain"), count("ring")), (1, 1, 1));
}

#[test]
fn a_board_gets_dark_but_its_light_does_not() {
    let (l, _, _) = painted(0.0, || vec![board("a").plate(Plate::Button)]);
    assert!(frames(&l).iter().any(|f| f.2[0] == 128), "{:?}", frames(&l));
}

#[test]
fn a_chain_needs_no_room() {
    let stone = || press("last", label("A stone")).look("stone");
    let chain = || space().look("chain").width(Len::Units(20.0)).height(Len::Units(300.0)).hangs((0.5, 0.0), (0.5, 1.0), (0.0, 10.0));
    let (_, _, plain) = painted(12.0, move || vec![stone()]);
    let (l, wrong, at) = painted(12.0, move || {
        let mut n = stone();
        n.kids.push(chain());
        vec![n]
    });
    assert_eq!(at, plain);
    assert!(wrong.is_empty(), "{wrong:?}");
    let all = frames(&l);
    let (c, s) = (all.iter().position(|f| f.0 == id("chain")).unwrap(), all.iter().position(|f| f.0 == id("stone")).unwrap());
    // it ends 10 behind the stone
    assert!(c < s && (all[c].1.bottom() - at.y - 10.0).abs() < 1.5 && all[c].1.h == 300.0, "{:?} {at:?}", all[c].1);
}

#[test]
fn a_lever_shows_where_it_is() {
    for on in [false, true] {
        let (l, _, _) = painted(12.0, move || vec![switch(on).id("s")]);
        let part = l.cmds.iter().find_map(|c| if let Cmd::Picture { pic, part, .. } = c { (*pic == id("lever")).then_some(*part) } else { None }).unwrap();
        assert!((part.x - if on { 0.8 } else { 0.0 }).abs() < 0.001 && (part.w - 0.2).abs() < 0.001, "{part:?}");
    }
}

#[test]
fn the_help_covers_neither_words_nor_buttons() {
    let help = "An empty land of the size you want.";
    for wide in [400.0, 1880.0] {
        let button = move |name: &str| press(name, row(vec![label("New map")]).width(Len::Units(wide)));
        // on the narrow page beside the button, on the wide one below them all
        let ui = shown(12.0, move || vec![title("Map editor").id(id("title")), button("first").help(help), button("second")]);
        let at = ui.floating().iter().find(|t| &*t.text == help).expect("the help is shown").at;
        for name in ["title", "first", "second"] {
            assert_eq!(at.cut(&ui.rect(id(name)).unwrap()).area(), 0.0, "{name}, {wide} wide");
        }
    }
}

/// The match in a frame: the page keeps a place for it, and what is there instead stays below it
/// until it can be seen.
#[test]
fn a_page_has_the_match_in_a_frame() {
    let seen = |ui: &mut Ui, now: f64| -> Vec<(Pic, u8)> {
        let of = |c: &Cmd| if let Cmd::Picture { pic, tint, .. } = c { Some((*pic, tint[3])) } else { None };
        ui.paint(now).list.cmds.iter().filter_map(of).collect()
    };
    let instead = id("plain");
    let mut ui = shown(12.0, || vec![board("first"), live(picture("plain", 1.0, 1.0).fill()).width(Len::Units(400.0)).height(Len::Units(200.0))]);
    let at = ui.live_at().expect("a place for it");
    assert_eq!((at.w, at.h), (400.0, 200.0));
    assert_eq!(seen(&mut ui, 3.0), [(instead, 255)]);
    assert!(!ui.take_wanted().contains(&LIVE), "nobody can be asked for it");
    // it comes out of the picture, and the page is only painted anew while it does
    ui.set_live(Some((400, 200)), 0.5);
    assert_eq!(ui.due(), 0.0);
    assert_eq!(seen(&mut ui, 3.1), [(instead, 255), (LIVE, 128)]);
    ui.set_live(Some((400, 200)), 1.0);
    assert_eq!(seen(&mut ui, 3.2), [(instead, 255), (LIVE, 255)]);
    ui.set_live(Some((400, 200)), 1.0);
    assert!(ui.due() > 0.0);
    // nobody needs it below a question
    ui.open_sheet("sure", Page::new("sure", "message", "Sure?"), None, wusel_ui::ui::Place::Center);
    ui.tick(3.3);
    assert_eq!(ui.live_at(), None);
    ui.close("sure");
    ui.tick(3.4);
    assert!(ui.live_at().is_some());
    ui.set_live(None, 1.0);
    assert_eq!(seen(&mut ui, 3.5), [(instead, 255)]);
}

/// A map as Settlers III and IV lay it out: each row begins further to the left than the one above.
fn slanted(w: u32, h: u32, wide: u32) -> Image {
    let mut rgba = vec![0; (w * h * 4) as usize];
    for y in 0..h {
        let from = (w - wide) * (h - 1 - y) / (h - 1);
        for x in from..from + wide {
            rgba[((y * w + x) * 4) as usize..][..4].copy_from_slice(&[90, 140, 60, 255]);
        }
    }
    Image { w, h, rgba }
}

#[test]
fn a_frame_is_filled_with_land() {
    let map = slanted(600, 225, 400);
    // wide, square and narrow frames, and one in the shape of the picture
    for (w, h) in [(700.0, 300.0), (300.0, 300.0), (200.0, 400.0), (400.0, 150.0)] {
        let mut ui = shown(12.0, move || vec![press("first", picture("map", w, h))]);
        ui.picture("map", 600.0, 225.0);
        ui.land("map", &map);
        ui.tick(9.0);
        let list = ui.paint(9.0).list;
        let (at, part) = list.cmds.iter().find_map(|c| if let Cmd::Picture { pic, at, part, .. } = c { (*pic == id("map")).then_some((*at, *part)) } else { None }).unwrap();
        // never drawn out of shape
        let shape = (part.w * 600.0) / (part.h * 225.0);
        assert!((shape / (at.w / at.h) - 1.0).abs() < 0.02, "{w} x {h}: {part:?} in {at:?}");
        if (w, h) == (400.0, 150.0) {
            assert_eq!(part, Rect::new(0.0, 0.0, 1.0, 1.0), "the whole map");
            continue;
        }
        for (x, y) in [(part.x, part.y), (part.right(), part.y), (part.x, part.bottom()), (part.right(), part.bottom())] {
            let (x, y) = ((x * 600.0) as usize, (y * 225.0) as usize);
            assert_eq!(map.rgba[(y * 600 + x) * 4 + 3], 255, "{w} x {h}: an empty corner at {x}, {y}");
        }
        assert!(part.h > 0.4, "{w} x {h}: more than needed is cut, {part:?}");
    }
    // a map without empty corners and anything else that is not a land stay as they are
    assert_eq!(Slant::of(&Image { w: 200, h: 100, rgba: vec![255; 80000] }), None);
    let mut round = slanted(200, 200, 200);
    for (n, p) in round.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n % 200) as i32 - 100, (n / 200) as i32 - 100);
        p[3] = if x * x + y * y < 9000 { 255 } else { 0 };
    }
    assert_eq!(Slant::of(&round), None);
}

/// A box as large as a page has a ground of its own, if there is one.
#[test]
fn a_large_box_has_another_ground() {
    let of = |look: &'static str, w: f32, h: f32| {
        let (l, _, _) = painted(12.0, move || vec![board("first"), column(vec![]).look(look).width(Len::Units(w)).height(Len::Units(h))]);
        let one = |c: &Cmd| if let Cmd::Nine { pic, tile, edge, .. } = c { Some((*pic, tile.dusk, edge.left)) } else { None };
        l.cmds.iter().filter_map(one).find(|n| n.0 == id("wall") || n.0 == id("plain"))
    };
    assert_eq!(of("wall", 1000.0, 600.0), Some((id("wall"), 0.3, 26.0)));
    assert_eq!(of("wall", 1000.0, 100.0), Some((id("plain"), 0.0, 8.0)));
    assert_eq!(of("wall", 300.0, 600.0), Some((id("plain"), 0.0, 8.0)));
    assert_eq!(of("bare", 1000.0, 600.0).map(|n| n.0), Some(id("plain")));
}
