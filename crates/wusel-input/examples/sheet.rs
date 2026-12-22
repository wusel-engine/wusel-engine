//! All button pictures on one sheet: `cargo run --example sheet -- out.png`.
//! A second argument picks one size and enlarges it.

use wusel_input::{
    chord::{Chord, DIRS, Stick},
    device::{MouseButton, PAD_BUTTONS},
    draw::{Canvas, Image, Shape},
    icon::{Icon, Theme, icons, render, render_row},
    key::{Key, Labels},
    kind::PadKind,
};

fn rows(size: u32, theme: Theme) -> Vec<Vec<Image>> {
    let mut rows = Vec::new();
    for kind in [PadKind::Xbox, PadKind::PlayStation5, PadKind::SwitchPro, PadKind::SteamDeck, PadKind::Generic] {
        rows.push(PAD_BUTTONS.iter().map(|b| render(&Icon::Pad(*b), kind, size, theme)).collect::<Vec<_>>());
    }
    let one = |i: Icon| render(&i, PadKind::Xbox, size, theme);
    let mut v = Vec::new();
    for s in [Stick::Left, Stick::Right] {
        v.push(one(Icon::Stick(s, None)));
        v.extend(DIRS.map(|d| one(Icon::Stick(s, Some(d)))));
    }
    v.push(one(Icon::DPad));
    rows.push(v);
    let buttons = [
        MouseButton::Left,
        MouseButton::Right,
        MouseButton::Middle,
        MouseButton::Back,
        MouseButton::Forward,
        MouseButton::Other(6),
    ];
    let mut v: Vec<Image> = buttons.map(|b| one(Icon::Mouse(b))).into();
    v.extend(DIRS.map(|d| one(Icon::Wheel(d))));
    v.extend([MouseButton::Left, MouseButton::Right, MouseButton::Middle].map(|b| one(Icon::Drag(b))));
    v.push(one(Icon::MouseMove));
    rows.push(v);
    let labels = Labels::default();
    let keys = |k: &[Key]| k.iter().map(|k| one(Icon::Key(*k, labels.label(*k)))).collect::<Vec<_>>();
    use Key::*;
    rows.push(keys(&[KeyW, KeyA, KeyS, KeyD, KeyQ, KeyG, KeyM, KeyN, KeyB, KeyR, Digit0, Digit1, Digit2, Digit3, Digit5, Digit6, Digit8, Digit9]));
    rows.push(keys(&[ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Enter, Space, Escape, Tab, F1, F11, ShiftLeft]));
    rows.push(keys(&[ControlLeft, AltLeft, Delete, Backspace, PageUp, NumpadAdd, Comma, BracketLeft]));
    let row = |s: &str, k| render_row(&icons(&Chord::parse(s).unwrap(), &labels, &|_| None), k, size, theme);
    rows.push(vec![row("Ctrl+'z'", PadKind::Xbox), row("Shift+MouseRight", PadKind::Xbox), row("Ctrl+'ö'", PadKind::Xbox)]);
    rows.push(vec![
        row("PadLeftTrigger+PadRightStickUp", PadKind::Xbox),
        row("PadLeftBumper+PadWest", PadKind::PlayStation4),
        row("PadLeftTrigger+PadLeft", PadKind::SwitchPro),
    ]);
    rows
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "sheet.png".into());
    let only: Option<u32> = args.next().and_then(|s| s.parse().ok());
    let mut blocks = Vec::new();
    for size in only.map_or(vec![16, 24, 32, 64], |s| vec![s]) {
        for (theme, ground) in [(Theme::Dark, [92, 120, 70]), (Theme::Light, [92, 120, 70])] {
            let rows = rows(size, theme);
            let gap = 4;
            let w = rows.iter().map(|r| r.iter().map(|i| i.w + gap).sum::<u32>()).max().unwrap_or(0) + gap;
            let h = rows.len() as u32 * (size + gap) + gap;
            let mut c = Canvas::new(w, h);
            c.fill(&Shape::Box { x: -1.0, y: -1.0, w: w as f32 + 2.0, h: h as f32 + 2.0, r: 0.0 }, ground);
            for (n, r) in rows.iter().enumerate() {
                let mut x = gap;
                for i in r {
                    c.put(i, x, gap + n as u32 * (size + gap));
                    x += i.w + gap;
                }
            }
            blocks.push(c.image());
        }
    }
    let w = blocks.iter().map(|b| b.w).max().unwrap_or(1);
    let mut all = Canvas::new(w, blocks.iter().map(|b| b.h).sum());
    let mut y = 0;
    for b in &blocks {
        all.put(b, 0, y);
        y += b.h;
    }
    let mut i = all.image();
    if let Some(size) = only {
        // large pixels, to see each of them
        let k = (96 / size).max(1);
        let mut big = Vec::with_capacity((i.w * i.h * k * k * 4) as usize);
        for y in 0..i.h * k {
            for x in 0..i.w * k {
                big.extend(&i.rgba[((y / k * i.w + x / k) * 4) as usize..][..4]);
            }
        }
        i = Image { w: i.w * k, h: i.h * k, rgba: big };
    }
    let file = std::io::BufWriter::new(std::fs::File::create(&path).expect("cannot write"));
    let mut e = png::Encoder::new(file, i.w, i.h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut w| w.write_image_data(&i.rgba)).expect("cannot write");
    println!("{path}: {}x{}", i.w, i.h);
}
