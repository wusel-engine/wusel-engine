// SPDX-License-Identifier: GPL-3.0-or-later

//! What the installed 10th Anniversary (`WUSEL_DATA_S2NG`) has of all that is needed, and what our own houses
//! (`WUSEL_DATA_3D`) add to it: without it there is nothing to test.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use wusel_models_s2ng::Tenth;
use wusel_view_3d::free::Files;
use wusel_view_3d::set::{Found, Home, On, Set, Sets, Thing};
use wusel_view_3d::terms::{Beast, Doing, Folk, House, Puff, Trade, Ware, Who};

fn tenth() -> Option<&'static Tenth> {
    static TENTH: OnceLock<Option<Tenth>> = OnceLock::new();
    let open = || Some(Tenth::open(std::env::var_os("WUSEL_DATA_S2NG")?).expect("the game's files"));
    TENTH.get_or_init(open).as_ref()
}

const WORK: [Doing; 24] = [
    Doing::Idle(0),
    Doing::Idle(200),
    Doing::Pickup,
    Doing::PutDown,
    Doing::Chop,
    Doing::Quarry,
    Doing::Plant,
    Doing::Sow,
    Doing::Harvest,
    Doing::Fish,
    Doing::Shoot,
    Doing::Gut,
    Doing::Prospect,
    Doing::Shrug,
    Doing::Level,
    Doing::Build,
    Doing::BuildShip,
    Doing::Craft,
    Doing::Float,
    Doing::Row,
    Doing::Attack,
    Doing::Parry,
    Doing::Struck,
    Doing::Die,
];

/// The second game's own words: the first ones of each list, up to those that only others know.
fn trades() -> impl Iterator<Item = Trade> {
    Trade::ALL.iter().copied().take_while(|t| *t != Trade::CharBurner)
}

fn wares() -> impl Iterator<Item = Ware> {
    Ware::ALL.iter().copied().take_while(|w| *w != Ware::Sulfur)
}

#[test]
fn everybody_of_the_second_game_is_there() {
    let Some(tenth) = tenth() else { return };
    assert_eq!(tenth.folks(), [Folk::Roman, Folk::African, Folk::Chinese]);
    let mut clips = BTreeSet::new();
    for folk in tenth.folks() {
        for trade in trades() {
            let who = Who::Person(*folk, trade);
            let body = tenth.body(who).unwrap_or_else(|| panic!("{who:?}"));
            assert!(body.suits.is_some() && body.rig == "people");
            for doing in WORK {
                // Whoever does it, and with whatever: the same is done
                let held = tenth.tool(who, doing);
                let Some(done) = tenth.moves(who, doing, held) else {
                    assert_eq!(doing, Doing::Craft, "{who:?}");
                    continue;
                };
                clips.insert((done.clip, done.round));
            }
            for doing in [Doing::Stand, Doing::Walk] {
                for ware in wares().map(Some).chain([None]) {
                    let done = tenth.moves(who, doing, ware).unwrap();
                    assert!(done.round);
                    clips.insert((done.clip, true));
                }
            }
        }
    }
    let rig = tenth.rig("people").unwrap();
    assert!(rig.grip.is_some());
    println!("{} movements, {} bones", clips.len(), rig.bones.len());
    assert!((40..200).contains(&clips.len()), "{clips:?}");
    for (clip, round) in &clips {
        let clip = tenth.clip("people", clip, *round).unwrap();
        assert!(clip.bones == rig.bones.len() && clip.seconds > 0.2 && clip.seconds < 40.0, "{} {}", clip.name, clip.seconds);
    }
}

#[test]
fn people_have_their_own_tools_and_dust() {
    let Some(tenth) = tenth() else { return };
    let roman = |trade| Who::Person(Folk::Roman, trade);
    assert_eq!(tenth.tool(roman(Trade::Woodcutter), Doing::Walk), Some(Ware::Axe));
    assert_eq!(tenth.tool(roman(Trade::Carrier), Doing::Walk), None);
    assert_eq!(tenth.tool(roman(Trade::Geologist), Doing::Prospect), Some(Ware::Hammer));
    assert_eq!(tenth.tool(roman(Trade::Private), Doing::Attack), Some(Ware::Sword));
    let dusty = |doing| !tenth.moves(roman(Trade::Forester), doing, tenth.tool(roman(Trade::Forester), doing)).unwrap().puffs.is_empty();
    assert!(dusty(Doing::Plant) && !dusty(Doing::Stand));
    // Who carries something walks another way, and somebody in a boat yet another one
    let walks = |doing, ware| tenth.moves(roman(Trade::Carrier), doing, ware).unwrap().clip;
    let all: BTreeSet<String> = [walks(Doing::Walk, None), walks(Doing::Walk, Some(Ware::Wood)), walks(Doing::Row, Some(Ware::Wood))].into();
    assert_eq!(all.len(), 3);
    let (mut most, suits) = (0, tenth.body(roman(Trade::Carrier)).unwrap().suits.unwrap());
    let mut choose = |many: usize| {
        most = most.max(many);
        many - 1
    };
    tenth.suit(&suits, &mut choose).unwrap();
    assert!(most > 3, "{most}");
}

#[test]
fn everybody_has_a_model() {
    let Some(tenth) = tenth() else { return };
    let beasts = [Beast::Rabbit, Beast::Deer, Beast::Elk].map(Who::Beast);
    let ships = [Folk::Roman, Folk::African, Folk::Chinese].map(Who::Ship);
    let people = trades().map(|t| Who::Person(Folk::African, t));
    for who in people.chain(beasts).chain(ships).chain([Who::Donkey, Who::Boat]) {
        let body = tenth.body(who).unwrap_or_else(|| panic!("{who:?}"));
        let (model, rig) = (tenth.model(&body).unwrap(), tenth.rig(&body.rig).unwrap());
        let [low, high] = model.bounds().unwrap();
        println!("{who:?} {low:.1?} {high:.1?}");
        assert_eq!(model.meshes.len(), 1, "{who:?}");
        assert_eq!(model.meshes[0].skin.len(), model.meshes[0].vertices.len(), "{who:?}");
        assert!(low[1] > -1.8 && high[1] > 0.2 && high[1] < 12.0, "{who:?} {low:?} {high:?}");
        assert!(!rig.bones.is_empty());
        for doing in [Doing::Stand, Doing::Walk] {
            let done = tenth.moves(who, doing, None);
            assert_eq!(done.is_none(), who == Who::Boat);
            done.iter().for_each(|m| drop(tenth.clip(&body.rig, &m.clip, m.round).unwrap()));
        }
    }
    assert!(tenth.moves(Who::Beast(Beast::Deer), Doing::Die, None).is_some());
    assert_ne!(tenth.moves(Who::Donkey, Doing::Walk, Some(Ware::Wood)), tenth.moves(Who::Donkey, Doing::Walk, None));
}

/// No corner of it hangs on a bone that goes elsewhere: that would be a thread from the animal into the air, and another
/// one on the ground, where its shadow is.
#[test]
fn no_thread_hangs_on_a_donkey() {
    let Some(tenth) = tenth() else { return };
    let body = tenth.body(Who::Donkey).unwrap();
    let model = tenth.model(&body).unwrap();
    let mesh = &model.meshes[0];
    assert!(mesh.skin.iter().all(|hold| hold.parts.iter().map(|p| u32::from(*p)).sum::<u32>() == 255));
    let edges = |places: &[[f32; 3]]| -> Vec<f32> {
        let long = |a: u32, b: u32| (0..3).map(|i| (places[a as usize][i] - places[b as usize][i]).powi(2)).sum::<f32>().sqrt();
        mesh.indices.chunks_exact(3).flat_map(|t| [long(t[0], t[1]), long(t[1], t[2]), long(t[2], t[0])]).collect()
    };
    let still = edges(&mesh.vertices.iter().map(|v| v.place).collect::<Vec<_>>());
    println!("the longest edge: {:.2}", still.iter().fold(0.0f32, |a, b| a.max(*b)));
    let wares: Vec<_> = wares().map(Some).chain([None]).collect();
    let mut clips = BTreeSet::new();
    for doing in [Doing::Stand, Doing::Walk] {
        clips.extend(wares.iter().filter_map(|ware| Some(tenth.moves(Who::Donkey, doing, *ware)?.clip)));
    }
    for name in clips {
        let clip = tenth.clip(&body.rig, &name, true).unwrap();
        for step in 0..=clip.steps() {
            let moved = edges(&model.posed(0, clip.pose(step)));
            let longer = moved.iter().zip(&still).map(|(now, was)| now - was).fold(0.0f32, f32::max);
            assert!(longer < 0.5, "{name}, step {step}: {longer:.2} longer than at rest");
        }
    }
}

/// (In the files the earth has them at once, but the hunter still comes for them.)
#[test]
fn dead_animals_lie_on_the_ground() {
    let Some(tenth) = tenth() else { return };
    for beast in [Beast::Rabbit, Beast::Deer, Beast::Elk].map(Who::Beast) {
        let body = tenth.body(beast).unwrap();
        let model = tenth.model(&body).unwrap();
        let clip = tenth.clip(&body.rig, &tenth.moves(beast, Doing::Die, None).unwrap().clip, false).unwrap();
        let ends = |step: usize| {
            let heights = model.posed(0, clip.pose(step)).into_iter().map(|p| p[1]);
            heights.fold([f32::MAX, f32::MIN], |[low, high], y| [low.min(y), high.max(y)])
        };
        let ([_, stood], [low, high]) = (ends(0), ends(clip.steps()));
        println!("{beast:?}: {stood:.2} high, lies from {low:.2} to {high:.2} after {:.2} s", clip.seconds);
        assert!(high < stood / 2.0, "{beast:?} has not fallen");
        assert!(high > 0.25 && high > -low, "{beast:?} is more below the ground than above it");
    }
}

fn effects(tenth: &Tenth) -> Vec<String> {
    tenth.effects().unwrap().unwrap().1.into_iter().map(|e| e.name).collect()
}

/// What is true for every house, whoever made it.
fn sound(home: &Home, effects: &[String]) {
    let ([low, high], entry) = (home.ends, home.entry);
    println!("{low:.1?} {high:.1?}, in at {entry:.1?}, {} meshes, {} bursts", home.model.meshes.len(), home.bursts.len());
    assert!(high[1] > 2.0 && home.model.meshes.len() == 2 + usize::from(home.door.is_some()) + usize::from(home.work.is_some()));
    assert!((0..3).all(|i| entry[i] > low[i] - 2.5 && entry[i] < high[i] + 2.5));
    assert!(home.bursts.iter().all(|b| effects.contains(&b.effect)), "{:?}", home.bursts);
    assert!(home.door.iter().chain(&home.work).all(|p| p.clips.len() > 1 && p.clips[0].steps() < 2));
}

/// One people a test, so that they run beside each other.
fn houses_of(folk: Folk) {
    let Some(tenth) = tenth() else { return };
    let effects = effects(tenth);
    let (mut doors, mut works, mut frames) = (0, 0, 0);
    for house in House::ALL.iter().copied().take_while(|h| *h != House::Charburner) {
        if matches!(house, House::KnightsCastle | House::Tent | House::Training | House::Castle | House::SulfurMine | House::GemMine) {
            assert!(tenth.house(folk, house).unwrap().is_none());
            continue;
        }
        let home = tenth.house(folk, house).unwrap().unwrap_or_else(|| panic!("{folk:?} {house:?}"));
        println!("{house:?}:");
        sound(&home, &effects);
        assert_eq!(home.yard.is_some(), matches!(house, House::PigFarm | House::DonkeyBreeding), "{house:?}");
        doors += usize::from(home.door.is_some());
        works += usize::from(home.work.is_some());
        frames += usize::from(home.frame.is_some());
    }
    println!("{folk:?}: {doors} doors, {works} at work, {frames} frames");
    assert!(doors > 22 && works > 5 && frames == 31);
}

#[test]
fn houses_of_the_romans() {
    houses_of(Folk::Roman);
}

#[test]
fn houses_of_the_africans() {
    houses_of(Folk::African);
}

#[test]
fn houses_of_the_chinese() {
    houses_of(Folk::Chinese);
}

/// The houses of the second game's later version, which came after the 10th Anniversary had been made.
#[test]
fn our_own_houses_fit_the_peoples() {
    let (Some(tenth), Some(free)) = (tenth(), std::env::var_os("WUSEL_DATA_3D")) else { return };
    let (own, effects) = (tenth.painted(Files::folder(free)), effects(tenth));
    let (ours, last) = (House::ALL.iter().skip_while(|h| **h != House::Charburner), House::SmallTemple);
    let ours: Vec<House> = ours.copied().take_while(|h| *h != last).chain([last]).collect();
    assert_eq!(ours.len(), 7);
    for (folk, house) in tenth.folks().iter().flat_map(|f| ours.iter().map(move |h| (*f, *h))) {
        println!("{folk:?} {house:?}:");
        assert!(tenth.house(folk, house).unwrap().is_none());
        let home = own.house(folk, house).unwrap().unwrap_or_else(|| panic!("{folk:?} {house:?}"));
        sound(&home, &effects);
        assert!(home.door.is_some() && home.frame.is_some());
        // All pictures are there: the game's for the paint, ours for the light
        let (materials, pictures) = (&home.model.materials, home.model.pictures.len());
        let painted = materials.iter().filter(|m| m.name.starts_with("paint:"));
        assert!(painted.count() > 2 && materials.iter().all(|m| m.colour_map.is_some_and(|c| c.picture < pictures) && m.shade_map.is_some_and(|s| s.second)));
        let triangles: usize = home.model.meshes[1].indices.len() / 3;
        assert!((1000..5000).contains(&triangles), "{triangles} triangles");
        // What it hangs on, its scaffold, is as large as it is
        let ([low, high], [from, to]) = (home.ends, home.frame.unwrap().model.bounds().unwrap());
        assert!([0, 2].iter().all(|i| (low[*i] + high[*i] - from[*i] - to[*i]).abs() < 0.1) && to[1] > high[1] * 0.3, "{from:?} {to:?}");
    }
    // Castle and tent are there for the Romans only, who play the first game and the first mission
    for (house, flags) in [(House::KnightsCastle, 3), (House::Tent, 1)] {
        let home = own.house(Folk::Roman, house).unwrap().unwrap_or_else(|| panic!("{house:?}"));
        sound(&home, &effects);
        let high = home.ends[1][1];
        assert!(home.flags.len() >= flags && home.flags.iter().all(|(at, size)| at[1] > -0.1 && at[1] < high + 1.0 && (0.3..1.5).contains(size)), "{:?}", home.flags);
    }
    assert!(own.house(Folk::Viking, House::Winery).unwrap().is_none() && own.house(Folk::Roman, House::Mill).unwrap().is_none());
    for broken in [None, Some(b"{}".to_vec())] {
        assert!(tenth.painted(Files::new(move |_| broken.clone())).house(Folk::Roman, House::Winery).unwrap().is_none());
    }
}

#[test]
fn everything_else_is_there() {
    let Some(tenth) = tenth() else { return };
    for ware in wares().filter(|w| w.like().is_none()) {
        for on in [On::Ground, On::Hand, On::Back, On::Boat] {
            let model = tenth.ware(ware, on).unwrap().unwrap_or_else(|| panic!("{ware:?} {on:?}"));
            assert_eq!(model.meshes.len(), 1);
        }
    }
    for load in [Ware::Cargo, Ware::Expedition] {
        assert!(tenth.ware(load, On::Deck).unwrap().is_some() && tenth.ware(load, On::Hand).unwrap().is_none());
    }
    let signs = [Found::Stones, Found::Coal, Found::Iron, Found::Gold].map(|f| [0, 1, 2].map(|n| Thing::Sign(f, n)));
    let ruins = [0, 1, 2].map(|n| Thing::Ruin(Folk::Roman, n));
    let others = [Thing::Flag, Thing::Border, Thing::Buoy, Thing::Sign(Found::Nothing, 0), Thing::Sign(Found::Water, 0)];
    let many = (0..6).map(Thing::Soldiers).chain((0..3).map(Thing::Near)).chain((0..5).map(Thing::Bones));
    let mut hung = Vec::new();
    for thing in signs.into_iter().flatten().chain(ruins).chain(others).chain(many) {
        let model = tenth.thing(thing).unwrap().unwrap_or_else(|| panic!("{thing:?}"));
        let triangles: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
        println!("{thing:?} {triangles} {:.1?}", model.bounds().unwrap());
        if let Thing::Soldiers(_) = thing {
            hung.push(triangles);
        }
    }
    assert!(hung.is_sorted_by(|a, b| a < b), "{hung:?}");
    // Cloth goes to the east
    let [low, high] = tenth.thing(Thing::Flag).unwrap().unwrap().bounds().unwrap();
    assert!(high[0] > 0.8 && low[0] > -0.4, "{low:?} {high:?}");
    for folk in tenth.folks() {
        let site = tenth.ship_site(*folk).unwrap().unwrap();
        assert!(site.clip.steps() == 47 && site.at(1.0) == site.clip.seconds);
    }
    let (picture, effects) = tenth.effects().unwrap().unwrap();
    assert!(picture.width > 0);
    for puff in Puff::ALL {
        let name = tenth.puff(*puff).unwrap();
        assert!(effects.iter().any(|e| e.name == name), "{puff:?}");
    }
}

/// Whatever any game asks for, something is shown.
#[test]
fn nobody_and_nothing_of_any_game_is_missing() {
    let Some(_) = tenth() else { return };
    let sets = Sets::new(vec![Box::new(Tenth::open(std::env::var_os("WUSEL_DATA_S2NG").unwrap()).unwrap())]);
    for folk in Folk::ALL {
        for trade in Trade::ALL {
            assert!(sets.body(Who::Person(*folk, *trade)).is_some(), "{folk:?} {trade:?}");
        }
        assert!(sets.body(Who::Ship(*folk)).is_some());
        assert!(sets.thing(Thing::Ruin(*folk, 1)).unwrap().is_some());
    }
    let wares = |on| sets.wares(on, true).unwrap();
    let (lying, held, decks) = (wares(On::Ground), wares(On::Hand), wares(On::Deck));
    for ware in Ware::ALL.iter().filter(|w| !matches!(w, Ware::Cargo | Ware::Expedition)) {
        assert!([&lying, &held].iter().all(|there| ware.chain().any(|w| there.contains_key(&w))), "{ware:?}");
    }
    assert_eq!(decks.keys().copied().collect::<Vec<_>>(), [Ware::Cargo, Ware::Expedition]);
    let shown = |house: House| sets.house(Folk::Viking, house).unwrap().unwrap().1;
    assert_eq!([House::Castle, House::SulfurMine, House::Winery].map(shown), [House::Headquarters, House::CoalMine, House::Brewery]);
    let mine: BTreeSet<_> = House::ALL.iter().map(|h| h.chain().last().unwrap()).collect();
    assert!(mine.iter().all(|h| h.like().is_none()));
}
