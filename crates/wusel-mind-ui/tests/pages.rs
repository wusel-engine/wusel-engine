// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page of the editor in every language, size and skin, checked by what the toolkit knows
//! about it; and what the buttons do, with a controller, a mouse and keys.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, SKINS, sample, screens};
use wusel_input::{device::PadButton as B, key::Key};
use wusel_mind::recipe::Recipe;
use wusel_mind::words::LANGUAGES;
use wusel_mind_ui::{Out, PAGES};
use wusel_ui::page::Body;
use wusel_ui::screen::Screen;

/// One size per thread: every page, skin and language.
fn everywhere(check: impl Fn(&mut Desk) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |name: &'static str, screen: Screen| {
            move || {
                let mut out = Vec::new();
                for skin in SKINS {
                    for language in LANGUAGES {
                        for (page, tab, path) in PAGES {
                            // one skin says enough about the longer lists
                            if skin == "paper" && !path.is_empty() {
                                continue;
                            }
                            let mut d = Desk::new(skin, language, screen, sample());
                            d.plug_pad();
                            d.show(tab, path);
                            out.extend(check(&mut d).into_iter().map(|p| format!("{page} {skin} {name} {language}: {p}")));
                        }
                    }
                }
                out
            }
        };
        let all: Vec<_> = screens().into_iter().map(|(name, screen)| s.spawn(one(name, screen))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn nothing_is_cut_or_covered() {
    everywhere(|d| {
        let mut out = d.ui.problems();
        d.push(B::Down);
        d.wait(0.5);
        out.extend(d.ui.problems());
        out
    });
}

#[test]
fn everything_can_be_reached_with_a_stick() {
    everywhere(|d| {
        if !["de", "zh-Hans"].contains(&d.ui.language.as_str()) {
            return Vec::new();
        }
        d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")).collect()
    });
}

/// Everything that can be set, and every question and action, says what it is.
#[test]
fn everything_has_a_help() {
    let mut without = Vec::new();
    for language in LANGUAGES {
        for (page, tab, path) in PAGES {
            let mut d = Desk::new("night", language, screens()[0].1, sample());
            d.show(tab, path);
            for part in d.editor.page().parts {
                match part.body {
                    Body::Options(lines) => {
                        let silent = lines.iter().filter(|l| l.help.is_empty() && !matches!(l.value, wusel_ui::page::Value::Head));
                        without.extend(silent.map(|l| format!("{page} {language}: {}", l.name)));
                    }
                    // a building is what it is called
                    Body::Items(l) if part.slot == "list" && !["want", "ask-of"].contains(&page) => {
                        without.extend(l.items.iter().filter(|i| i.help.is_empty()).map(|i| format!("{page} {language}: {}", i.name)));
                    }
                    _ => {}
                }
            }
        }
    }
    assert_eq!(without, [""; 0]);
}

fn desk() -> Desk {
    Desk::new("night", "en", Screen::new(1920.0, 1080.0), Recipe { games: vec!["s4".into()], ..Recipe::default() })
}

/// From nothing to a rule that attacks, without a single key.
#[test]
fn a_mind_with_a_mouse() {
    let mut d = desk();
    d.click_word("Rules");
    d.click("new");
    d.click("when-new");
    d.click("one:soldiers");
    assert_eq!(d.editor.recipe().rules[0].when[0].ask, "soldiers");
    d.click_at("than", 0.9);
    let than = d.editor.recipe().rules[0].when[0].than;
    assert!(than > 100, "{than}");
    d.click("done");
    d.click("then-new");
    d.click("one:attack");
    // the arrow at the right: the next one
    d.click_at("of", 0.97);
    let rule = &d.editor.recipe().rules[0];
    assert_eq!((rule.then[0].act.as_str(), rule.then[0].of.as_str()), ("attack", "weakest"));
    d.click("done");
    d.click("done");
    assert!(d.reads("Attack"), "the card says what it does: {:?}", d.texts());
    assert!(!d.done);
    // it is written down as somebody goes up
    assert!(matches!(d.out.last(), Some(Out::Keep(r)) if r == &Box::new(d.editor.recipe().clone())));
    // and what is written can be read again without a complaint
    let (again, problems) = Recipe::read(&d.editor.recipe().to_text()).unwrap();
    assert_eq!((&again, problems.len()), (d.editor.recipe(), 0));
}

#[test]
fn a_stage_with_a_controller() {
    let mut d = desk();
    d.plug_pad();
    d.push(B::RightBumper);
    d.push(B::RightBumper);
    // the main button of the page
    d.push(B::West);
    assert_eq!(d.editor.recipe().plan.len(), 1);
    // (as long as nobody has moved it, the first press only shows where the focus is)
    d.push(B::Down);
    d.go("want-new".into());
    d.push(B::South);
    d.wait(0.3);
    assert!(d.go("one:sawmill".into()).is_some(), "{:?}", d.texts());
    d.push(B::South);
    d.wait(0.3);
    let want = |d: &Desk| d.editor.recipe().plan[0].want.iter().map(|w| (w.what.clone(), w.count)).collect::<Vec<_>>();
    assert_eq!(want(&d), [("sawmill".to_owned(), 1)], "{:?}", d.texts());
    d.go("want:0".into());
    d.push(B::Right);
    d.push(B::Right);
    assert_eq!(want(&d)[0].1, 3);
    // back out: a level at a time, then the page is left
    d.push(B::East);
    assert!(!d.done && d.reads("Sawmill"));
    d.push(B::East);
    assert!(d.done);
}

/// One movement of a slider is one step back; everything can be done again.
#[test]
fn undo_and_redo() {
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), sample());
    let begin = d.editor.recipe().clone();
    d.show(1, &[]);
    d.plug_pad();
    d.push(B::Down);
    d.go("trait:attack".into());
    for _ in 0..3 {
        d.push(B::Left);
    }
    let after = d.editor.recipe().clone();
    assert!(after != begin);
    d.click("undo");
    assert_eq!(d.editor.recipe(), &begin);
    d.click("redo");
    assert_eq!(d.editor.recipe(), &after);
    // a stage that is deleted while somebody looks at it comes back
    d.show(2, &[("stage", 0)]);
    d.click("delete");
    assert_eq!(d.editor.recipe().plan.len(), begin.plan.len() - 1);
    d.click("undo");
    assert_eq!(d.editor.recipe().plan, after.plan);
}

#[test]
fn cards_move_and_copy_and_switch_off() {
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), sample());
    let begin = d.editor.recipe().rules.clone();
    d.show(3, &[]);
    // the card somebody is at is the chosen one
    d.go("rule:0".into());
    d.click("later");
    let rules = |d: &Desk| d.editor.recipe().rules.clone();
    assert_eq!((&rules(&d)[1], &rules(&d)[0]), (&begin[0], &begin[1]));
    // the chosen one went along
    d.click("earlier");
    assert_eq!(rules(&d), begin);
    // to its place from its own page, which stays open; the first of three goes to the end
    d.click("rule:0");
    d.click_at("place", 0.97);
    d.click_at("place", 0.97);
    assert_eq!((&rules(&d)[2], &rules(&d)[0]), (&begin[0], &begin[1]));
    d.click("undo");
    d.click("undo");
    assert_eq!(rules(&d), begin);
    d.click("done");
    d.click("rule:0");
    d.click("on");
    assert!(!rules(&d)[0].on);
    d.click("copy");
    assert_eq!(rules(&d).len(), begin.len() + 1);
    assert_eq!(rules(&d)[1], rules(&d)[0]);
    assert!(d.reads("switched off"));
    // stages have numbers that rules lead to: a copy gets its own
    d.show(2, &[("stage", 0)]);
    d.click("copy");
    let keys: std::collections::BTreeSet<u16> = d.editor.recipe().plan.iter().map(|s| s.key).collect();
    assert_eq!(keys.len(), d.editor.recipe().plan.len());
}

#[test]
fn a_name_is_typed() {
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), sample());
    d.click("name");
    for k in [Key::KeyA, Key::KeyB] {
        d.key(k);
    }
    d.key(Key::Enter);
    assert!(d.editor.recipe().name.ends_with("ab"), "{}", d.editor.recipe().name);
    let name = d.editor.recipe().name.clone();
    d.click("name");
    d.key(Key::KeyC);
    d.key(Key::Escape);
    assert_eq!(d.editor.recipe().name, name, "taken back");
    assert!(!d.done);
}

/// As text and back, on another machine.
#[test]
fn sharing() {
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), sample());
    d.click("share");
    let Some(Out::Copy(text)) = d.out.pop() else { panic!("{:?}", d.out) };
    assert!(text.contains("WuselAi1-"));
    let mut other = desk();
    let id = other.editor.recipe().id.clone();
    other.click("paste");
    assert_eq!(other.out.pop(), Some(Out::Paste));
    other.editor.paste(&mut other.ui, "nothing of ours");
    other.wait(0.3);
    assert_eq!(other.editor.recipe().plan.len(), 0);
    other.editor.paste(&mut other.ui, &format!("look: {text} :-)"));
    other.wait(0.3);
    let (a, b) = (d.editor.recipe(), other.editor.recipe());
    assert_eq!((&a.plan, &a.rules, &a.character, &a.cheats), (&b.plan, &b.rules, &b.character, &b.cheats));
    assert_eq!(b.id, id, "it stays the one of the list");
    other.click("undo");
    assert_eq!(other.editor.recipe().plan.len(), 0);
}

#[test]
fn a_style_to_start_from() {
    let mut d = desk();
    d.click("name");
    d.key(Key::KeyX);
    d.key(Key::Enter);
    d.click("style");
    d.click("one:style-turtle");
    let r = d.editor.recipe();
    assert!(!r.plan.is_empty() && !r.rules.is_empty() && r.has_own_id() && r.name.ends_with('x'), "{r:?}");
}

/// What nobody knows is told and kept.
#[test]
fn unknown_things() {
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), sample());
    assert!(d.editor.page().part("main").is_some());
    d.go("problem:0".into());
    d.wait(0.3);
    assert!(d.reads("humour"), "{:?}", d.texts());
    assert!(d.editor.recipe().to_text().contains("humour"));
}

/// A mind has to stay small enough to be sent.
#[test]
fn full() {
    let mut recipe = sample();
    let rule = recipe.rules[0].clone();
    recipe.rules = vec![rule; wusel_mind::recipe::MOST_RULES];
    let mut d = Desk::new("night", "en", Screen::new(1920.0, 1080.0), recipe);
    d.show(3, &[]);
    assert!(d.ui.rect("new".into()).is_none(), "no button that does nothing");
}
