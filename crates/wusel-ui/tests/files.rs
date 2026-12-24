//! Large pictures from files: a tiny one first, then the whole one, and the
//! picture before stays until the next is there.

use std::rc::Rc;
use wusel_ui::{
    draw::{Cmd, Pic},
    files::{self, Bytes, Change},
    node::id,
    page::Page,
    screen::Screen,
    skin::{Backdrop, Go, Skin},
    text::Fonts,
    theme::Theme,
    ui::Ui,
};

struct Rooms(Theme, Vec<(String, Bytes)>);

impl Skin for Rooms {
    fn theme(&self) -> &Theme {
        &self.0
    }
    fn backdrop(&self, page: &Page) -> Backdrop {
        Backdrop::Picture(page.kind.to_string())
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
