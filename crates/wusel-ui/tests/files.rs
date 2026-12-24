//! Large pictures from files: a tiny one first, then the whole one, and the
//! picture before stays until the next is there.

use std::rc::Rc;
use wusel_ui::{
    draw::{Cmd, Pic},
    files::{self, Bytes, Change},
    node::id,
    page::Page,
    screen::{Room, Screen},
    skin::{Backdrop, Go, Skin},
    text::Fonts,
    theme::Theme,
    ui::{Source, Ui},
};

/// The page "hall" builds its walls itself.
struct Rooms(Theme, Vec<(String, Bytes)>);

impl Skin for Rooms {
    fn theme(&self) -> &Theme {
        &self.0
    }
    fn backdrop(&self, page: &Page) -> Backdrop {
        if &*page.kind == "hall" { Backdrop::Live } else { Backdrop::Picture(page.kind.to_string()) }
    }
    fn first(&self, page: &Page, _: &Room) -> Vec<String> {
        if &*page.kind == "hall" { vec!["wall".into(), "gate".into()] } else { Vec::new() }
    }
    fn go(&self, _: &str, _: &str) -> Go {
        Go::Cut
    }
    fn files(&self) -> Vec<(String, Bytes)> {
        self.1.clone()
    }
}

fn webp(w: u32, h: u32) -> Bytes {
    let mut out = Vec::new();
    let rgba = [90, 120, 60, 255].repeat((w * h) as usize);
    image_webp::WebPEncoder::new(&mut out).encode(&rgba, w, h, image_webp::ColorType::Rgba8).unwrap();
    out.into()
}

fn shown(ui: &mut Ui, now: f64) -> Vec<(Pic, u8)> {
    let list = ui.paint(now).list;
    list.cmds.iter().filter_map(|c| if let Cmd::Picture { pic, tint, .. } = c { Some((*pic, tint[3])) } else { None }).collect()
}

fn wait(ui: &mut Ui, now: f64) {
    while ui.large().1 {
        let again = ui.paint(now).again;
        assert!(again || !ui.large().1, "it has to ask again");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn first_the_tiny_one_then_all_of_it() {
    let files = [("harbour", webp(640, 360)), ("harbour.tiny", webp(16, 9)), ("attic", webp(640, 360))];
    let skin = Rooms(Theme::default(), files.into_iter().map(|(n, b)| (n.into(), b)).collect());
    let mut ui = Ui::new(Rc::new(skin), Fonts::default(), Screen::new(640.0, 360.0));
    let (harbour, tiny, attic) = (id("harbour"), id("harbour.tiny"), id("attic"));
    assert_eq!(ui.take_pictures().iter().map(|p| p.0).collect::<Vec<_>>(), [tiny]);
    ui.open(Page::new("a", "harbour", "Harbour"));
    assert_eq!(shown(&mut ui, 1.0), [(tiny, 255)]);
    wait(&mut ui, 2.0);
    let both = shown(&mut ui, 2.05);
    assert!(both[0] == (tiny, 255) && both[1].0 == harbour && both[1].1 < 255, "{both:?}");
    assert_eq!(shown(&mut ui, 4.0), [(harbour, 255)]);
    assert!(matches!(&ui.take_large()[..], [Change::Set(p, l)] if *p == harbour && (l.w, l.h) == (640, 360)));
    // no tiny one: the page before is still behind it
    ui.open(Page::new("b", "attic", "Attic"));
    assert_eq!(shown(&mut ui, 5.0), [(harbour, 255)]);
    wait(&mut ui, 6.0);
    assert!(shown(&mut ui, 8.0).contains(&(attic, 255)));
    // back: it is still there
    ui.back();
    assert_eq!(shown(&mut ui, 9.0), [(harbour, 255)]);
    assert!(!ui.paint(10.0).again);
    // twice as fine as this window needs
    ui.set_screen(Screen::new(320.0, 180.0));
    ui.take_large();
    wait(&mut ui, 11.0);
    ui.paint(11.0);
    let small = ui.take_large();
    assert!(small.iter().any(|c| matches!(c, Change::Set(p, l) if *p == harbour && l.w == 320)), "{}", small.len());
}

#[test]
fn read_before_there_is_an_interface() {
    let file = webp(640, 360);
    let early = files::read(&file, (640, 360)).unwrap();
    let skin = Rooms(Theme::default(), vec![("harbour".into(), file)]);
    let mut ui = Ui::new(Rc::new(skin), Fonts::default(), Screen::new(640.0, 360.0));
    ui.give("harbour", early);
    ui.open(Page::new("a", "harbour", "Harbour"));
    assert_eq!(shown(&mut ui, 0.0), [(id("harbour"), 255)]);
    assert!(!ui.large().1 && ui.large().0 > 640 * 360 * 4);
}

/// What a page needs at once is its backdrop and what the skin names.
#[test]
fn what_the_first_page_needs() {
    let files = ["harbour", "wall", "gate", "attic"].map(|n| (n.to_string(), webp(64, 36)));
    let skin = Rooms(Theme::default(), files.into());
    let read = |kind: &str| {
        let page = Page::new("a", kind, "");
        files::behind(&skin, &page, &Screen::new(640.0, 360.0), 12.0).into_iter().map(|f| f.0).collect::<Vec<_>>()
    };
    assert_eq!(read("harbour"), ["harbour"]);
    assert_eq!(read("hall"), ["wall", "gate"]);
}

/// Small versions of hundreds of maps: those nobody sees any more go, and come
/// back when somebody returns to them.
#[test]
fn pictures_that_were_lent_go_and_come_back() {
    use wusel_ui::node::picture;
    let mut ui = Ui::new(Rc::new(wusel_ui::skin::Plain::read("", Vec::new()).unwrap()), Fonts::default(), Screen::new(640.0, 360.0));
    ui.calm = true;
    let map = |n: usize| id("map").at(n);
    let show = |ui: &mut Ui, n: usize, now: f64| {
        ui.open_as(id("page").at(n), "map", Source::Made(Rc::new(move |_, _| picture(map(n), 64.0, 48.0))));
        ui.forget_below();
        ui.paint(now);
        let wanted = ui.take_wanted();
        for pic in &wanted {
            ui.lend(*pic, 640.0, 480.0);
        }
        ui.paint(now + 0.5);
        wanted == [map(n)]
    };
    ui.picture("flag", 640.0, 480.0);
    let mut gone = Vec::new();
    for n in 0..100 {
        assert!(show(&mut ui, n, n as f64 * 3.0), "{n} is asked for");
        gone.extend(ui.take_large().into_iter().map(|c| if let Change::Remove(p) = c { p } else { panic!("nothing is read here") }));
        assert!(ui.memory().lent <= files::kept(&ui.screen()) + 2 * 640 * 480 * 6);
    }
    assert!(gone.len() > 50 && gone[..50] == (0..50).map(map).collect::<Vec<_>>(), "{}", gone.len());
    assert!(!show(&mut ui, 99, 400.0) && show(&mut ui, 0, 410.0));
    // what is on the screen stays for as long as somebody looks at it
    ui.paint(1000.0);
    assert!(!ui.take_large().contains(&Change::Remove(map(0))));
}

/// A box marks the place of a map that is being made. What the look brings along is there in a
/// moment, and a figure has no box.
#[test]
fn only_what_the_application_makes_has_a_box_before() {
    use wusel_ui::node::picture;
    let boxes = |name: &'static str| {
        let skin = Rooms(Theme::default(), vec![("guest".into(), webp(64, 48))]);
        let mut ui = Ui::new(Rc::new(skin), Fonts::default(), Screen::new(640.0, 360.0));
        ui.open_as(id("page"), "hall", Source::Made(Rc::new(move |_, _| picture(id(name), 64.0, 48.0))));
        ui.paint(1.0).list.cmds.iter().filter(|c| matches!(c, Cmd::Shape(_))).count()
    };
    assert_eq!(boxes("map"), boxes("guest") + 1);
}

/// A list between other things in a column that may only be so high takes what they leave.
#[test]
fn a_window_takes_the_height_that_is_left() {
    use wusel_ui::node::{column, scroll, space};
    let of = |rows: f32| {
        let mut ui = Ui::new(Rc::new(Rooms(Theme::default(), Vec::new())), Fonts::default(), Screen::new(1920.0, 1080.0));
        let make = move |_: &Room, _: &Theme| {
            let part = |name: &str, h: f32| space().id(id(name)).width(wusel_ui::node::Len::Units(200.0)).height(wusel_ui::node::Len::Units(h));
            let list = scroll("list", part("rows", rows)).height(wusel_ui::node::Len::Fit);
            column(vec![column(vec![part("name", 90.0), list, part("foot", 60.0)]).gap(0.0).most(0.0, 400.0)]).fill()
        };
        ui.open_as(id("page"), "hall", Source::Made(Rc::new(make)));
        ui.paint(1.0);
        let k = ui.measures().k;
        let high = |name: &str| (ui.rect(id(name)).unwrap().h / k).round();
        (high("name"), high("list"), high("foot"))
    };
    assert_eq!(of(2000.0), (90.0, 250.0, 60.0));
    assert_eq!(of(100.0), (90.0, 100.0, 60.0));
}
