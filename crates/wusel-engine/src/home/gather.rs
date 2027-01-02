// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages show: games, options, presets, savegames, replays, rooms.
//! Everything here only reads, but for the map that a player deletes.

use crate::neighbours::{Known, Neighbour};
use crate::online::{self, Browser, HostVis};
use crate::options::{self, Kind, Scope};
use crate::signals;
use crate::platform::RemoteSave;
use crate::replay::matches::{self, Listed};
use crate::savegame::Head;
use crate::{dates, releases, replay, savegame, settings, updater, whatsnew};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;
use wusel_catalog::{Campaign, Language, MapEntry, campaigns::Films};
use wusel_library::widelands;
use wusel_match::setup::Tribe;
use wusel_match::{GameId, copies, files};
use wusel_menu::world::*;
use wusel_options::{Game, Unit};

/// The number of each game's rules.
pub fn rules() -> Vec<(GameId, String)> {
    let part = |g: GameId| wusel_rules::number(if g == GameId::S1 { "s2" } else { tag(g) });
    GameId::ALL.into_iter().filter_map(|g| Some((g, wusel_rules::short(part(g)?)))).collect()
}

/// Presets are numbered like this everywhere.
pub const TAGS: [&str; 5] = ["s1", "s2", "s3", "s4", "wl"];

pub fn game_of(tag: &str) -> Option<GameId> {
    GameId::ALL.into_iter().find(|g| wusel_menu::world::tag(*g) == tag)
}

/// What the menu calls a game of the options.
fn tag_of(g: Game) -> &'static str {
    GameId::ALL.into_iter().find(|id| Game::from(*id) == g).map_or(g.name(), tag)
}

/// The language of the texts in the games' own files.
pub fn language() -> Language {
    Language::from_number(settings::language().0).unwrap_or(Language::English)
}

/// The Quest of the Amazons is installed: this copy of Settlers III has the pictures of its people. (Copies from a
/// disc may lack the add-on's missions and still have all that its maps need.)
fn has_amazons(folder: &Path) -> bool {
    let Some(graphics) = copies::at(folder, "GFX").and_then(|f| wusel_formats_s3::graphics::Graphics::open(&f).ok()) else { return false };
    // (their houses and settlers; a file without any picture has some 150 bytes)
    (40..=43).all(|n| graphics.path(n).and_then(|p| p.metadata().ok()).is_some_and(|m| m.len() > 1024))
}

/// Which add-ons the maps need: only those that are not there, by their names.
pub fn lacking(maps: &mut [MapEntry], campaigns: &[Campaign]) {
    // an add-on is there if the maps of its first campaign are, or what its people look like
    let of = |need: &str| {
        let id = match need {
            "s3:amazons" => "s3:amazon",
            "s4:add-on" => "s4:trojan",
            "s4:new-world" => "s4:md2_roman",
            _ => return None,
        };
        let c = campaigns.iter().find(|c| c.id == id)?;
        let there = c.missions.iter().any(|m| m.path().is_some_and(Path::exists))
            || need == "s3:amazons" && files::folder(GameId::S3).is_some_and(|f| has_amazons(&f));
        if !there {
            log::info!("{need}: not in this copy");
        }
        (!there).then(|| c.pack.as_ref().unwrap_or(&c.title).show(language()))
    };
    let mut names = HashMap::new();
    for m in maps {
        if let Some(need) = m.needs.take() {
            m.needs = names.entry(need).or_insert_with_key(|n| of(n)).clone();
        }
    }
}

/// The menu speaks of this game, see `World::offers`.
pub fn offered(g: GameId) -> bool {
    g != GameId::Wl || options::on("widelands")
}

/// Widelands is an add-on that somebody has to switch on. Whoever has used it before there was a switch
/// finds it on: this is decided once.
pub fn settle_widelands() {
    let kept = settings::get();
    if kept.widelands.is_some() {
        return;
    }
    let tag = tag(GameId::Wl);
    let of_it = |games: &[GameId]| games.contains(&GameId::Wl);
    let used = kept.original.as_deref() == Some(tag)
        || kept.last_tribe.is_some_and(|t| t.starts_with("wl-"))
        || has_progress(tag)
        || saves(&[]).iter().any(|s| of_it(&s.games))
        || replay::list().iter().any(|r| of_it(&r.games));
    settings::update(|s| s.widelands = Some(used));
}

/// Somebody has played a campaign of this game.
fn has_progress(tag: &str) -> bool {
    let of_it = format!("{tag}:");
    let left = crate::platform::get().save_dir().join(crate::table::KEPT);
    left.exists() || super::progress().campaigns.keys().any(|id| id.starts_with(&of_it))
}

pub fn can() -> Can {
    let caps = online::provider().caps();
    let phone = super::folders::phone();
    Can {
        quit: true,
        editor: files::installed().into_iter().any(offered),
        library: true,
        community: true,
        minds: true,
        generator: GameId::ALL.into_iter().any(|g| offered(g) && files::folder(g).is_some()),
        lan: caps.address,
        public: caps.visibility,
        friends: caps.friends,
        code: caps.code,
        ranked: caps.ranked,
        watch: caps.spectate,
        speak: true,
        folders: true,
        files: true,
        downloads: true,
        test_match: crate::options::started_with_debug(),
        phone,
        people: if phone { 1 } else { wusel_match::setup::MAX_LOCAL },
    }
}

/// Where people put modes for matches.
pub fn modes_folder() -> PathBuf {
    crate::paths::user_dir().join("modes")
}

/// Ours, and those in that folder. It is made here, so that people find it.
pub fn modes() -> Vec<wusel_match::modes::Found> {
    let folder = modes_folder();
    if let Err(e) = std::fs::create_dir_all(&folder) {
        log::warn!("{}: {e}", folder.display());
    }
    wusel_match::modes::all(Some(&folder))
}

/// What this machine can bear, as far as the system tells.
pub fn power() -> Power {
    Power { memory: wusel_match::repeat::memory_here(), speed: wusel_match::load::speed() }
}

/// What to tell about a copy in use that can be played but lacks something everybody would miss. (Settlers IV has its
/// own look at its files: [`crate::genuine`].)
pub fn incomplete(game: GameId) -> Option<String> {
    let copy = copies::look(game, files::folder(game).filter(|_| game != GameId::S4)?);
    let place = copy.folder.display().to_string();
    (!copy.lacks.is_empty()).then(|| tr!("folder-part", folder = place.as_str(), parts = copy.lacks.join(", ").as_str()))
}

pub fn games() -> Vec<GameFiles> {
    // Widelands can be a download of ours, and others have been handed over
    files::add_folders(widelands::games(&library_folders()));
    let of = |tag: &str| {
        let folder = game_of(tag).and_then(files::folder);
        let problem = (tag == "s4" && super::folders::lacks_exe()).then(|| tr!("game-lacks-exe"));
        let damaged = folder.as_ref().and_then(|f| super::genuine::problem(game_of(tag)?, f));
        let made = folder.as_ref().is_some_and(|f| wusel_files::carry::origin(f).is_some_and(|o| o.made));
        let intro = game_of(tag).is_some_and(|g| crate::video::intro(g).is_some());
        let manual = folder.is_some() && game_of(tag).is_some_and(crate::outside::has_manual);
        let known = folder.as_ref().and_then(|f| Some(copies::look(game_of(tag)?, f.clone()).edition)).unwrap_or_default();
        let patch = folder.as_ref().filter(|_| tag == "s4").map(|f| super::patched::line(f, known)).unwrap_or_default();
        let incomplete = game_of(tag).filter(|_| problem.is_none() && damaged.is_none()).and_then(incomplete);
        GameFiles { tag: tag.into(), edition: super::sources::edition(known), patch, broken: damaged.is_some(), made, problem: damaged.or(problem), folder, incomplete, intro, manual }
    };
    TAGS.map(of).into()
}

/// The original games whose menus are made, whether they are here or not.
pub fn originals() -> Vec<GameId> {
    let mut all = wusel_skin_glass::GAMES.to_vec();
    all.sort_by_key(|g| tag(*g));
    all
}

/// Where downloaded maps and data of free games are, and the games that some of it belongs to.
pub fn library_folders() -> wusel_library::store::Folders {
    wusel_library::store::Folders {
        maps: crate::platform::get().save_dir().join("library"),
        data: crate::paths::user_dir().join("data"),
        // (a phone has one place for everything, and no copies of ours)
        games: (!cfg!(target_os = "android")).then(wusel_formats::home::copies),
    }
}

// ---- options and presets ----

/// Numbers of the options as the pages show them: an amount shows itself where
/// the table has 0 for "the original".
pub(super) fn shown(o: &options::Opt, v: i32) -> i32 {
    match o.kind {
        Kind::Amount(a) if v == 0 => a.original,
        // (a preset of somebody who has more here)
        Kind::Choice(_) => options::there(o, v),
        _ => v,
    }
}

/// And back.
pub fn meant(o: &options::Opt, v: i32) -> i32 {
    match o.kind {
        Kind::Amount(a) if v == a.original => 0,
        _ => v,
    }
}

/// Whom the values of an option name, if it is about peoples.
fn peoples(o: &options::Opt) -> Vec<Option<Tribe>> {
    let Kind::Choice(words) = o.kind else { return Vec::new() };
    let tribe = |(game, number)| Some(Tribe { game: game_of(tag_of(game))?, number });
    let all: Vec<_> = (0..words.len() as i32).map(|v| o.people(v).and_then(tribe)).collect();
    if all.iter().any(Option::is_some) { all } else { Vec::new() }
}

/// The values as people see them, if that is not simply one after the other.
fn row(o: &options::Opt) -> Vec<(i32, Vec<GameId>)> {
    let mut all = o.row(&[]);
    all.retain(|v| options::may_be(o.key, *v));
    let games = |v: i32| o.only(v).iter().filter_map(|g| game_of(tag_of(*g))).collect::<Vec<_>>();
    let usual = all.iter().enumerate().all(|(n, v)| n as i32 == *v && games(*v).is_empty());
    if usual { Vec::new() } else { all.into_iter().map(|v| (v, games(v))).collect() }
}

/// Which source has the pictures an option needs, if they are not here.
fn lacks(o: &options::Opt) -> Option<String> {
    let source = match o.key {
        "hd_graphics" | "hd_ground" if crate::hd::folder().is_none() && files::folder(GameId::S4).is_some() => super::sources::HD,
        "graphics_packs" if !super::sources::has_packs() => super::sources::PACK,
        "view_3d" => crate::solid::lacks()?,
        _ => return None,
    };
    Some(source.into())
}

/// Presets are about this option, as the pages show them.
fn decides(o: &options::Opt) -> bool {
    o.in_presets() && !o.personal
}

pub fn options() -> Vec<Opt> {
    // (a mission has the rules of its campaign, a network game those of its host)
    let why = if options::host_rules() { Some(tr!("opt-host-rules")) } else { options::campaign().then(|| tr!("options-of-mission")) };
    // (for the next time somebody asks)
    if cfg!(any(windows, target_os = "macos")) {
        wusel_sound::device::look_for_outputs();
    }
    let one = |o: &options::Opt| Opt {
        key: o.key.into(),
        category: o.cat.key().into(),
        games: o.games.iter().filter_map(|g| game_of(tag_of(*g))).collect(),
        kind: match o.kind {
            Kind::Switch => OptKind::Switch,
            // (which of them it is tells its size, or what it is now)
            Kind::Choice(words) if ["screen", "graphics", "drawing"].contains(&o.key) => {
                let named = |(v, w): (usize, &wusel_options::Word)| Named::is(w.0, &options::label(o, v as i32));
                OptKind::Choice(words[..options::choices(o)].iter().enumerate().map(named).collect())
            }
            Kind::Choice(words) => OptKind::Choice(words[..options::choices(o)].iter().map(|w| Named::key(w.0, w.1)).collect()),
            Kind::Listed if o.key == "sound_output" => OptKind::Choice(crate::outputs::names().iter().map(|n| Named::is(n, n)).collect()),
            Kind::Listed => OptKind::Choice(settings::LANGUAGES.iter().map(|l| Named::is(l.1, l.1)).collect()),
            Kind::Volume => OptKind::Amount { from: 0, to: 100, step: 5, unit: "%".into() },
            Kind::Amount(a) => OptKind::Amount {
                from: a.min.min(a.original),
                to: a.max.max(a.original),
                step: a.step,
                unit: if a.unit == Unit::Percent { "%".into() } else { " ".into() },
            },
        },
        presets: decides(o).then(|| o.presets.map(|v| shown(o, v))),
        value: shown(o, options::set_to(o.key)),
        rule: o.scope == Scope::Rule,
        lobby: o.scope == Scope::Rule,
        restart: o.key == "graphics",
        off: why.clone().filter(|_| o.scope == Scope::Rule),
        lacks: lacks(o),
        peoples: peoples(o),
        row: row(o),
    };
    let mut all: Vec<Opt> = options::OPTIONS.iter().filter(|o| options::offered(o) || lacks(o).is_some()).map(one).collect();
    // (an add-on of Settlers II: nobody begins with it without that. Whoever has it on already keeps it, and can turn it off.)
    if files::folder(GameId::S2).is_none() {
        all.iter_mut().filter(|o| o.key == "widelands" && o.value == 0).for_each(|o| o.off = Some(tr!("widelands-needs-s2")));
    }
    // over a match: whose signals are to be seen
    if let Some(n) = all.iter().position(|o| o.key == "signals") {
        let of = |(i, name): (usize, String)| {
            let key = format!("{}{i}", signals::SWITCH);
            Opt { key, games: Vec::new(), presets: None, value: (!signals::is_muted(&name)).into(), ..all[n].clone() }
        };
        let more: Vec<Opt> = signals::people().into_iter().enumerate().map(of).collect();
        all.splice(n + 1..n + 1, more);
    }
    all
}

/// The keys of a list. A phone has no window, no letters to hold and no edge to push the mouse against:
/// whoever has them there finds these options among all the others.
fn keys(all: &[&str]) -> Vec<String> {
    const DESKTOP: [&str; 5] = ["fullscreen", "wasd_scroll", "edge_scroll", "own_pointer", "pointer_size"];
    let phone = super::folders::phone();
    all.iter().filter(|k| !phone || !DESKTOP.contains(k)).map(|k| k.to_string()).collect()
}

/// Options that belong together, by what they are called.
pub fn together(all: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    all.iter().map(|(name, of)| (name.to_string(), keys(of))).collect()
}

/// The tabs of the settings.
pub fn groups() -> Vec<OptTab> {
    let one = |g: &wusel_options::Group| OptTab {
        name: Game::from_name(g.name).map_or(g.name, tag_of).into(),
        first: together(g.first),
        more: keys(g.more),
    };
    wusel_options::GROUPS.iter().map(one).collect()
}

/// A preset as the pages show it: only what is not as in its base, so that thousands need little.
/// `offered`: the options there are here; what others say goes along unseen, as what older versions
/// have written about the player's screen.
fn preset(p: &options::Preset, mark: Mark, offered: &[(&'static options::Opt, bool)]) -> Preset {
    let (mut values, mut unknown) = (BTreeMap::new(), p.unknown());
    for (o, here) in offered {
        let v = p.value(o);
        let usual = v == o.presets[p.base.min(options::RECOMMENDED)];
        if *here && !usual {
            values.insert(o.key.to_string(), shown(o, v));
        }
        // (a choice that is not here, too, even the usual one: shown is what it comes to, kept is
        // what was meant)
        let gone = options::there(o, v) != v;
        if (gone || !here && !usual)
            && let Some(all) = unknown.entry("values").or_insert_with(|| serde_json::json!({})).as_object_mut()
        {
            all.insert(o.key.into(), p.written(o));
        }
    }
    // (a game of a later version keeps its name)
    let tag = |name: &String| Game::from_name(name).map_or(name.clone(), |g| tag_of(g).into());
    Preset {
        id: p.id.clone(),
        name: if p.custom { p.name.clone() } else { String::new() },
        author: p.author.clone(),
        description: p.description.clone(),
        built_in: !p.custom,
        since: options::balances::of(&p.id).map_or(String::new(), |(b, _)| dates::day_of(&b.date)),
        stays: options::balances::of(&p.id).is_some_and(|(_, stays)| stays),
        base: p.base,
        values,
        numbers: p.all_numbers().iter().map(|(name, c)| (tag(name), c.clone())).collect(),
        unknown,
        mark,
        ..Preset::default()
    }
}

/// The three built in, the player's own, which one counts, and what was deleted lately.
pub fn presets(w: &mut World) {
    let begun = std::time::Instant::now();
    options::tidy();
    let store = options::store();
    let (own, mut deleted, mut marks) = (store.own(), store.deleted(), store.marks());
    if !own.broken.is_empty() {
        log::warn!("no presets: {}", own.broken.join(", "));
    }
    let offered: Vec<_> = options::OPTIONS.iter().filter(|o| o.in_presets()).map(|o| (o, decides(o) && options::offered(o))).collect();
    let mut show = |p: &options::Preset, time: u64| {
        let mut mark = marks.remove(&p.id).unwrap_or_default();
        // (before there were marks the file is all that has a time)
        if mark.added == 0 {
            mark.added = time;
        }
        preset(p, mark, &offered)
    };
    let built_in = (0..=options::RECOMMENDED).map(options::Preset::builtin);
    let has_s4 = !files::folders(GameId::S4).is_empty();
    let balances = options::balances::newest().chain(options::balances::versions()).filter(|_| has_s4);
    let mut all: Vec<options::Preset> = built_in.chain(balances).collect();
    // (in a mission, too, whose rules are those of another one: the pages change the player's own)
    let active = options::own();
    // (a balance that is not offered any more is there as long as somebody has it)
    let had = options::balances::preset(wusel_options::working(&active.id).unwrap_or(&active.id)).filter(|_| has_s4);
    if let Some(had) = had.filter(|had| all.iter().all(|p| p.id != had.id)) {
        all.push(had);
    }
    w.presets = all.into_iter().map(|p| (p, 0)).chain(own.presets).map(|(p, time)| show(&p, time)).collect();
    deleted.sort_by(|a, b| b.1.cmp(&a.1));
    w.deleted = deleted.iter().map(|(p, time)| show(p, *time)).collect();
    w.preset = w.presets.iter().position(|p| p.id == active.id).unwrap_or(options::RECOMMENDED);
    log::info!("{} presets and {} deleted ones are read after {:?}", w.presets.len(), w.deleted.len(), begun.elapsed());
}

/// Write what the page made of a preset.
pub fn save_preset(p: &Preset) -> std::io::Result<options::Preset> {
    let own = kept_preset(p);
    options::store().save(&own)?;
    Ok(own)
}

fn kept_preset(p: &Preset) -> options::Preset {
    let mut own = options::Preset::own(&p.name, p.base);
    own.id.clone_from(&p.id);
    own.author.clone_from(&p.author);
    own.description.clone_from(&p.description);
    for (key, v) in &p.values {
        if let Some(o) = options::find(key) {
            own.set(o, meant(o, *v));
        }
    }
    let name = |tag: &String| Game::ALL.into_iter().find(|g| tag_of(*g) == tag).map_or(tag.clone(), |g| g.name().into());
    own.set_all_numbers(p.numbers.iter().map(|(tag, c)| (name(tag), c.clone())));
    own.set_unknown(p.unknown.clone());
    own
}

/// All campaigns, but those of a game that cannot be played as it is.
pub fn campaigns(language: Language) -> Vec<Campaign> {
    let mut all = wusel_catalog::campaigns::all(language);
    all.retain(|c| c.game != GameId::S4 || !super::folders::lacks_exe());
    for c in &mut all {
        for m in &mut c.missions {
            let film = |won| crate::video::of(&c.id, &m.id, won).is_some();
            m.films = Films { before: film(false), after: film(true) };
        }
    }
    all
}

/// What its files call buildings, people, goods and spells: they name them on the buttons of the
/// interface, a soldier of any level with the same word.
fn titles_of_s4(folder: &Path) -> HashMap<String, String> {
    let mut titles = crate::ui::tables::titles(folder);
    for (of, title) in titles.iter_mut().filter(|t| t.0.starts_with("SETTLER_")) {
        if let Some(level) = of.rsplit_once("_0").and_then(|(_, n)| n.parse::<u32>().ok()) {
            *title = tr!("own-soldier", name = title.as_str(), level = level);
        }
    }
    titles.extend(crate::ui::dark_titles_of_numbers());
    titles.extend(crate::ui::own_titles());
    titles
}

/// The numbers that can be changed, of all games that are here. To read them takes longer than all
/// the rest the menu shows, and they are the same every time somebody comes back to it.
pub fn numbers(language: Language) -> Vec<Numbers> {
    /// What they were read from, in which languages, and what came of it.
    type Kept = ((Language, String, Vec<Vec<PathBuf>>, Option<SystemTime>), Vec<Numbers>);
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let folders: Vec<_> = GameId::ALL.into_iter().map(files::folders).collect();
    let changed = files::folder(GameId::S4).and_then(|f| changed(&f));
    let of = (language, crate::tr::language(), folders, changed);
    // (whoever comes while they are read waits for them)
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, all)) = kept.as_ref().filter(|k| k.0 == of) {
        return all.clone();
    }
    let all = read_numbers(language);
    *kept = Some((of, all.clone()));
    all
}

/// When the files with the rules of Settlers IV were changed last: somebody may be working on them.
fn changed(folder: &Path) -> Option<SystemTime> {
    let files = ["GameData", "Config"].into_iter().filter_map(|f| std::fs::read_dir(folder.join(f)).ok()).flatten().flatten();
    files.filter_map(|f| f.metadata().ok()?.modified().ok()).max()
}

fn read_numbers(language: Language) -> Vec<Numbers> {
    use wusel_match::{Rulebook, stats};
    let mut book = Rulebook::default();
    let mut all = Vec::new();
    // people who have several games most likely want the newest first
    for game in GameId::ALL.into_iter().rev() {
        let folders = files::folders(game);
        let Some(folder) = folders.first() else { continue };
        if game == GameId::S4 {
            match wusel_game::rules::Rules::load(folder, false) {
                Ok(r) => book.s4 = Some(r.into()),
                Err(e) => log::warn!("no numbers of Settlers IV: {e:#}"),
            }
        }
        let stats = stats::stats(game, &book);
        if stats.is_empty() {
            continue;
        }
        let tribes: std::collections::BTreeSet<u8> = stats.iter().filter_map(|s| s.tribe).collect();
        let bases = stats::bases(game).into_iter().map(|(option, base)| (option.to_string(), base)).collect();
        all.push(Numbers { tribes: tribes.into_iter().collect(), bases, ..with_words(game, stats, &folders, language) });
    }
    all
}

/// What the game calls everything these numbers are about. `folders`: all copies of it, the one in
/// use first.
pub(super) fn with_words(game: GameId, stats: Vec<wusel_match::stats::Stat>, folders: &[PathBuf], language: Language) -> Numbers {
    let words = wusel_catalog::numbers::words(game, &stats, folders, language);
    let mut titles = words.titles;
    if let Some(folder) = folders.first().filter(|_| game == GameId::S4) {
        titles.extend(titles_of_s4(folder));
    }
    // (what they never talk about, such as ornaments)
    for s in &stats {
        let key = wusel_catalog::numbers::title_key(s);
        if titles.contains_key(&key) || titles.contains_key(&s.of) {
            continue;
        }
        if let Some(name) = wusel_catalog::numbers::own_name(s.subject, &s.of, language) {
            titles.insert(key, name);
        }
    }
    Numbers { tag: tag(game).into(), stats, titles, fields: words.fields, helps: words.helps, ..Numbers::default() }
}

// ---- savegames and replays ----

/// `elsewhere`: those of the player's that are not on this machine. What somebody has not saved
/// before leaving comes first, and then the newest. Those of other builds on this machine are
/// among them.
pub fn saves(elsewhere: &[RemoteSave]) -> Vec<Save> {
    let own = crate::paths::saves_dir();
    savegame::rename_earlier(&own);
    let mut all = saves_in(&own);
    with_neighbours(&mut all, &crate::neighbours::shown());
    for s in elsewhere {
        let when = dates::moment(s.updated_at);
        all.push(Save { id: s.name.clone(), name: s.title.clone(), when, elsewhere: true, written: s.updated_at.max(0) as u64, ..Save::default() });
    }
    all.sort_by_key(|s| std::cmp::Reverse((s.unsaved, s.written)));
    all
}

fn with_neighbours(all: &mut Vec<Save>, neighbours: &[Neighbour]) {
    if neighbours.is_empty() {
        return;
    }
    let known = Known::new(all.iter().map(|s| Path::new(&s.id)));
    for n in neighbours {
        let build = n.build.words();
        let theirs = saves_in(&n.folder.join("saves")).into_iter().filter(|s| !known.has(Path::new(&s.id)));
        // (what was left unsaved there is nothing that somebody has to look after here)
        all.extend(theirs.map(|s| Save { build: Some(build.clone()), unsaved: false, ..s }));
    }
}

fn saves_in(folder: &Path) -> Vec<Save> {
    let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
    let seconds = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let one = |path: &Path, name: String, date: String, at, head: Head| Save {
        id: path.to_string_lossy().into_owned(),
        auto: name.starts_with("autosave"),
        name,
        games: head.listed_under(),
        map: head.map,
        when: date,
        seconds: head.seconds.into(),
        picture: head.mission.map(|(campaign, mission)| Picture::Mission(campaign, mission)),
        cheated: head.cheated,
        players: head.players,
        rules: head.rules,
        unsaved: savegame::is_unsaved(path),
        written: seconds(at),
        ..Save::default()
    };
    let mut all: Vec<Save> = Vec::new();
    for s in savegame::list_s4_in(folder) {
        // (those of earlier versions say nothing about themselves, but whose they are is known)
        let head = savegame::head_at(&s.path).unwrap_or(Head { game: Some(GameId::S4), ..Head::default() });
        all.push(one(&s.path, s.name, s.date, s.modified, head));
    }
    for (path, head, date) in savegame::list_matches_in(folder) {
        all.push(one(&path, savegame::display_name(&path), date, when(&path), head));
    }
    // (somebody who got one from a friend may have put it beside the others)
    for within in [folder.join("network"), folder.into()] {
        for path in std::fs::read_dir(within).into_iter().flatten().flatten().map(|f| f.path()) {
            if !savegame::is_named(&path) || !savegame::is_network(&path) {
                continue;
            }
            let at = when(&path);
            // (only The Settlers IV had those that say nothing about themselves)
            let head = savegame::head_at(&path).unwrap_or(Head { game: Some(GameId::S4), ..Head::default() });
            let secret = matches::glance(&path).is_some_and(|g| g.closed);
            all.push(Save { network: true, secret, ..one(&path, savegame::display_name(&path), dates::moment(seconds(at) as i64), at, head) });
        }
    }
    let (before, matches): (Vec<Listed>, Vec<Listed>) = matches::list_in(&folder.join("matches")).into_iter().partition(|l| l.older);
    all.retain(|s| !matches.iter().any(|m| has_as_well(m, s)));
    for l in matches {
        let courses = before.iter().filter(|b| b.of() == l.of()).count();
        let (at, network) = (l.played().1, l.about.chapter.header.multiplayer);
        let at_that = std::time::UNIX_EPOCH + std::time::Duration::from_secs(at.max(0) as u64);
        all.push(Save { network, whole: true, secret: l.about.closed, courses, auto: false, ..one(&l.path, l.name, dates::moment(at), at_that, l.about.note.head) });
    }
    all
}

/// Whether a match that is listed has what one of these savegames has: the match has written that by itself,
/// beside its own file. (They stay on the disk, and are shown again if the file is damaged.)
fn has_as_well(m: &Listed, s: &Save) -> bool {
    /// Until the thread that writes the savegame is done, in seconds.
    const LATER: i64 = 180;
    let (began, last) = m.played();
    let head = &m.about.note.head;
    (s.auto || s.unsaved)
        && (began..=last + LATER).contains(&(s.written as i64))
        && (&s.map, s.network, &s.games) == (&head.map, m.about.chapter.header.multiplayer, &head.listed_under())
        && !matches::is_broken(&m.path)
        && !matches::is_open(&m.path)
}

/// What "Continue" goes on with: the newest savegame that is here, and ours. In the menu of one game (`of`)
/// the newest of that game, however late somebody has played another one.
pub fn last(saves: &[Save], of: Option<GameId>) -> Option<Last> {
    let offered = |s: &&Save| s.games.is_empty() || s.games.iter().any(|g| offered(*g));
    let here = || saves.iter().filter(|s| !s.elsewhere && s.build.is_none()).filter(offered).rev();
    let own = of.and_then(|g| here().filter(|s| s.games.contains(&g)).max_by_key(|s| s.written));
    let s = own.or_else(|| here().max_by_key(|s| s.written))?;
    let title = if s.map.is_empty() { s.name.clone() } else { s.map.clone() };
    Some(Last { title, note: s.when.clone(), save: Some(s.id.clone()) })
}

pub fn replays() -> Vec<Replay> {
    let one = |e: replay::Entry| Replay {
        name: if e.name.is_empty() { e.map.clone() } else { e.name },
        map: e.map,
        games: e.games,
        when: dates::moment(e.started),
        seconds: e.seconds,
        network: e.multiplayer,
        players: e.players,
        kept: e.kept || replay::is_kept(&e.path),
        needs: e.needs.map(|v| releases::needs(&v, true)),
        parent: e.parent.map(|(began, at)| (if began > 0 { dates::moment(began) } else { String::new() }, at)),
        still: match crate::secret::own().still(&e.path) {
            crate::secret::Still::Here => Still::Here,
            _ if e.secret => Still::Secret,
            crate::secret::Still::Over => Still::Over,
            crate::secret::Still::Left(_) => Still::Left,
        },
        cheated: e.cheated,
        id: e.path.to_string_lossy().into_owned(),
        picture: None,
    };
    replay::list().into_iter().map(one).collect()
}

/// Savegames and replays get the picture of the map they are from, if it is here. Replays and
/// most savegames know no more of it than its name, some another one than the lists have (the title
/// in its file, say): they get that of the lists.
pub fn previews(w: &mut World) {
    let shown: HashSet<(GameId, String)> = w.maps.iter().map(|m| (m.game, m.name.show(w.language))).collect();
    let mut other: HashMap<(GameId, &str), String> = HashMap::new();
    for m in &w.maps {
        for t in &m.titles {
            other.entry((m.game, t)).or_insert_with(|| m.name.show(w.language));
        }
    }
    let in_lists = |map: &mut String, games: &[GameId]| {
        let title = wusel_catalog::plain(map);
        let of = |g: &GameId| if shown.contains(&(*g, map.clone())) { None } else { other.get(&(*g, title.as_str())) };
        if let Some(name) = games.iter().find_map(of).cloned() {
            *map = name;
        }
    };
    w.saves.iter_mut().for_each(|s| in_lists(&mut s.map, &s.games));
    for r in &mut w.replays {
        let nameless = r.name == r.map;
        in_lists(&mut r.map, &r.games);
        if nameless {
            r.name.clone_from(&r.map);
        }
    }
    let mut all: HashMap<String, Vec<(GameId, Picture)>> = HashMap::new();
    let mut add = |name: &wusel_catalog::Text, game, picture| all.entry(name.show(w.language)).or_default().push((game, picture));
    for m in &w.maps {
        if let Some(path) = m.path() {
            add(&m.name, m.game, Picture::Map(path.into()));
        }
    }
    for c in &w.campaigns {
        for (n, m) in c.missions.iter().enumerate().filter(|(_, m)| m.path().is_some()) {
            add(&m.title, c.game, Picture::Mission(c.id.clone(), m.id.clone()));
            // (the lessons of IV were only counted once, by the game and by us)
            if c.id == "s4:tutorial" {
                let title = m.title.show(w.language);
                let word = title.split(" · ").next().unwrap_or_default();
                for old in [word.to_string(), tr!("flow-tutorial", n = n + 1), format!("Tutorial {}", n + 1)] {
                    add(&wusel_catalog::Text::Game(old), c.game, Picture::Mission(c.id.clone(), m.id.clone()));
                }
            }
        }
    }
    // `games`: empty if nobody knows, and then a name that several games have says nothing
    let find = |map: &str, games: &[GameId]| {
        let found = all.get(map).filter(|_| !map.is_empty())?;
        let (game, first) = found.iter().find(|m| games.is_empty() || games.contains(&m.0))?;
        (!games.is_empty() || found.iter().all(|m| m.0 == *game)).then(|| first.clone())
    };
    let is_here = |p: &Picture| match p {
        Picture::Mission(campaign, mission) => {
            let campaign = w.campaigns.iter().find(|c| c.id == *campaign);
            campaign.and_then(|c| c.mission(mission)?.path()).is_some()
        }
        _ => false,
    };
    for s in &mut w.saves {
        s.picture = s.picture.take().filter(is_here).or_else(|| find(&s.map, &s.games));
    }
    for r in &mut w.replays {
        r.picture = find(&r.map, &r.games);
    }
}

// ---- others ----

pub fn vis(door: Door) -> HostVis {
    match door {
        Door::Here | Door::Lan => HostVis::Local,
        Door::Friends => HostVis::Friends,
        Door::Public => HostVis::Public,
        Door::Code => HostVis::Private,
    }
}

/// The rooms and friends as they are now.
pub fn rooms(b: &Browser, to: &mut Online) {
    let room = |r: &online::RoomEntry| Room {
        id: r.id.clone(),
        name: r.name.clone(),
        map: r.map.clone(),
        games: vec![r.game],
        players: r.players,
        most: r.max_players,
        version: r.version.clone(),
        lan: r.lan,
        friends: r.friends,
        modded: r.modded,
        watchable: r.watchable,
        running: false,
        replay: r.replay,
        cheats: r.cheats,
        needs: r.other().map(|o| releases::needs(&o.release.version, false)),
        people: r.people.iter().map(|(name, since)| (name.clone(), dates::month(*since))).collect(),
    };
    to.rooms = b.rooms.iter().map(room).collect();
    to.state = match b.trouble() {
        Some(e) => Net::Failed(e.to_string()),
        None if !b.is_loaded() => Net::Busy,
        None => Net::Ready,
    };
    let Some(f) = &b.friends else { return };
    let friend = |f: &online::friends::Friend| Friend {
        id: f.name.clone(),
        name: f.name.clone(),
        since: dates::month(f.since),
        away: f.away,
        state: match (&f.room, &f.other_game) {
            (Some(r), _) => Presence::In(Room {
                id: r.id.clone(),
                name: f.name.clone(),
                map: r.map.clone(),
                players: r.players,
                most: r.max_players,
                version: r.version.clone(),
                games: vec![r.game],
                needs: r.other().map(|o| releases::needs(&o.release.version, false)),
                friends: true,
                ..Room::default()
            }),
            (None, Some(other)) => Presence::Elsewhere(other.clone()),
            _ if f.in_this_game => Presence::Here,
            _ if f.online => Presence::Online,
            _ => Presence::Offline,
        },
    };
    let request = |r: &(i64, String)| (r.0.to_string(), r.1.clone());
    to.since = f.since.iter().map(|(name, t)| (name.clone(), dates::month(*t))).filter(|s| !s.1.is_empty()).collect();
    to.friends = f.friends.iter().map(friend).collect();
    to.incoming = f.incoming.iter().map(request).collect();
    to.outgoing = f.outgoing.iter().map(request).collect();
    to.friend_code = f.code.clone();
    to.seen = f.seen;
}

pub fn update() -> Update {
    match updater::status() {
        updater::Status::There(v) => Update::There(v),
        updater::Status::Loading(v, percent) => Update::Loading(v, f32::from(percent) / 100.0),
        updater::Status::Ready(v) => Update::Ready(v),
        updater::Status::Closed(v) => Update::Closed(v),
        updater::Status::Full(v, missing) => Update::Full(v, missing),
        _ => Update::None,
    }
}

/// What every version brought, also the one that comes next.
pub fn news(update: &Update) -> Vec<News> {
    let next = update.version();
    let tell = settings::changelog_on();
    let news = |r: whatsnew::Release| News { lines: whatsnew::plain(&r.text), changes: r.lines.iter().map(whatsnew::Line::change).collect(), new: r.new && tell, version: r.version, date: dates::day_of(&r.date) };
    whatsnew::all(settings::last_seen_version().as_deref(), next).into_iter().map(news).collect()
}

/// How it is with the platform's service.
pub fn service() -> Service {
    let Some(s) = crate::platform::get().online() else { return Service::None };
    match crate::settings::get().online_service {
        false => Service::Off,
        true if s.opened() => Service::On,
        true => Service::New { about: s.about(), name: s.asks_name() },
    }
}

/// Who is signed in at the platform's service.
pub fn account() -> Option<Account> {
    let a = crate::platform::get().accounts()?;
    let nameless = a.nameless.map(|(about, name)| Nameless { about, name });
    Some(Account { names: a.names, at: a.at, keeps: a.keeps.map(|k| Keeps { on: k.on, full: k.full }), nameless })
}

/// Folders with the player's own maps.
pub fn own_maps() -> Vec<PathBuf> {
    vec![crate::paths::user_dir().join("maps")]
}

/// Deletes a map that lies in one of these folders, and nothing anywhere else. What the map editor has written of the same map
/// for the original game goes with it: it would stand in the list instead. Any other file of that name is another map.
pub fn delete_map(path: &Path, folders: &[PathBuf]) -> anyhow::Result<()> {
    let inside = |p: &Path| p.canonicalize().is_ok_and(|p| folders.iter().filter_map(|f| f.canonicalize().ok()).any(|f| p != f && p.starts_with(f)));
    use anyhow::Context;
    anyhow::ensure!(inside(path), "{}", path.display());
    use wusel_map::{file, formats::Format};
    let ends = |p: &Path, ending: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending));
    let files = std::fs::read_dir(path.parent().unwrap_or(path))?.flatten().map(|e| e.path());
    let beside: Vec<PathBuf> = files.filter(|p| p != path && p.with_extension("") == path.with_extension("")).collect();
    let own = std::iter::once(path).chain(beside.iter().map(PathBuf::as_path)).find(|p| ends(p, file::EXTENSION));
    let written = own.and_then(|p| file::peek_file(p).ok()).and_then(|h| Format::for_game(h.ground)).map(Format::extension);
    let of_editor = |p: &Path| ends(p, file::EXTENSION) || written.is_some_and(|e| ends(p, e));
    let mut all = vec![path.to_path_buf()];
    if of_editor(path) {
        all.extend(beside.iter().filter(|p| of_editor(p)).cloned());
    }
    for p in all {
        let gone = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        gone.with_context(|| p.display().to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pictures tell it, in whatever letters they are written; files without a picture do not.
    #[test]
    fn amazons_without_their_missions() {
        let copy = std::env::temp_dir().join(format!("wusel-amazons-{}", std::process::id()));
        std::fs::create_dir_all(copy.join("Gfx")).unwrap();
        let write = |n: u8, size: usize| std::fs::write(copy.join(format!("Gfx/SIEDLER3_{n}.F8007E01F.DAT")), vec![0; size]).unwrap();
        assert!(!has_amazons(&copy));
        (10..=13).for_each(|n| write(n, 5000));
        assert!(!has_amazons(&copy));
        (40..=43).for_each(|n| write(n, 156));
        assert!(!has_amazons(&copy));
        (40..=43).for_each(|n| write(n, 5000));
        assert!(has_amazons(&copy));
        std::fs::remove_dir_all(copy).unwrap();
    }

    /// What the editor has written for the original game goes along; maps of others and those outside our folder stay.
    #[test]
    fn a_map_is_deleted_whole_and_alone() {
        let place = std::env::temp_dir().join(format!("wusel-delete-map-{}", std::process::id()));
        let ours = place.join("maps");
        std::fs::create_dir_all(&ours).unwrap();
        let file = |p: PathBuf| {
            std::fs::write(&p, b"map").unwrap();
            p
        };
        let own = ours.join("Valley.wuselmap");
        wusel_map::file::save(&wusel_map::doc::Document::new(wusel_map::doc::Game::S4, 16, 256, 256).unwrap(), &own).unwrap();
        // (one for Settlers II was never written of a map for IV)
        let (for_game, note, namesake) = (file(ours.join("Valley.map")), file(ours.join("Valley.txt")), file(ours.join("Valley.swd")));
        let (other, abroad) = (file(ours.join("Hill.map")), file(place.join("Valley.map")));
        let folders = [ours.clone()];
        delete_map(&own, &folders).unwrap();
        assert!(!own.exists() && !for_game.exists() && note.exists() && namesake.exists() && other.exists() && abroad.exists());
        assert!(delete_map(&abroad, &folders).is_err() && delete_map(&ours.join("../Valley.map"), &folders).is_err() && delete_map(&ours, &folders).is_err());
        assert!(abroad.exists() && other.exists());
        std::fs::remove_dir_all(place).unwrap();
    }

    /// Those of another build are listed with its name. Copies of ours are not, and "Continue" and
    /// what comes first stay our own.
    #[test]
    fn savegames_of_a_neighbour() {
        use crate::neighbours::Build;
        let all = std::env::temp_dir().join(format!("wusel-neighbour-saves-{}", std::process::id()));
        let (own, theirs) = (all.join("own/saves"), all.join("theirs"));
        let write = |p: PathBuf, what: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, what).unwrap();
        };
        write(own.join("Winter.s4save"), "the same");
        write(own.join("Spring.s4save"), "of ours");
        for (name, what) in [("Winter.s4save", "the same"), ("Spring.s4save", "of theirs"), ("unsaved-s4.s4save", "left there"), ("network/Us.s4mp", "all of us"), ("From a friend.s4mp", "of them")] {
            write(theirs.join("saves").join(name), what);
        }
        let mut list = saves_in(&own);
        with_neighbours(&mut list, &[]);
        assert_eq!(list.len(), 2);
        let n = Neighbour { folder: theirs.clone(), build: Build::Of("Launcher".into()) };
        with_neighbours(&mut list, &[n]);
        let from: Vec<&Save> = list.iter().filter(|s| s.build.is_some()).collect();
        assert_eq!((list.len(), from.len()), (6, 4), "{list:?}");
        assert!(from.iter().all(|s| Path::new(&s.id).starts_with(&theirs) && !s.unsaved && s.build.as_ref().is_some_and(|b| b.contains("Launcher"))));
        assert_eq!(from.iter().filter(|s| s.network).count(), 2);
        assert!(last(&list, None).and_then(|l| l.save).is_some_and(|id| Path::new(&id).starts_with(&own)));
        // (an old network game says nothing about itself, and is in the menu of The Settlers IV all the same)
        assert!(from.iter().all(|s| s.games == [GameId::S4]), "{from:?}");
        std::fs::remove_dir_all(&all).unwrap();
    }

    /// Each game's menu goes on with its own last match.
    #[test]
    fn continue_is_of_the_game_whose_menu_it_is() {
        let save = |id: &str, game, written| Save { id: id.into(), games: vec![game], written, ..Save::default() };
        let list = [save("old", GameId::S2, 1), save("two", GameId::S2, 5), save("four", GameId::S4, 9)];
        let of = |g| last(&list, g).and_then(|l| l.save);
        assert_eq!(of(Some(GameId::S2)).as_deref(), Some("two"));
        assert_eq!(of(Some(GameId::S4)).as_deref(), Some("four"));
        assert_eq!(of(None).as_deref(), Some("four"));
    }

    /// What a match has saved by itself beside its own file is in that one as well: there is one line for it, and the
    /// others stay.
    #[test]
    fn a_match_is_listed_once() {
        use crate::replay::matches::tests::{Folder, played};
        let folder = Folder::new("listed");
        let (then, game, path) = played(&folder.0.join("matches"));
        for (name, map) in [("autosave", "Meadow"), ("autosave-2", "Hill"), ("By hand", "Meadow")] {
            let desk = savegame::Desk { map: map.into(), ..Default::default() };
            let crew = wusel_match::ai::Crew::default().to_bytes();
            savegame::save_with(&folder.0.join(format!("{name}.{}", savegame::EXT)), &game, &crew, 0, &desk).unwrap();
        }
        let all = saves_in(&folder.0);
        let mut names: Vec<_> = all.iter().map(|s| (&*s.name, s.whole, s.auto)).collect();
        names.sort();
        assert_eq!(names, [("By hand", false, false), ("Meadow", true, false), ("autosave-2", false, true)]);
        let whole = all.iter().find(|s| s.whole).unwrap();
        assert_eq!((Path::new(&whole.id), &*whole.map, whole.seconds, whole.network), (&*path, "Meadow", then.seconds(), false));
        assert_eq!(whole.games, [GameId::S2]);
        // somebody has gone back in it: still one line, which knows of how it went before
        assert_eq!(whole.courses, 0);
        let before = path.with_file_name("before.wuselmatch");
        std::fs::copy(&path, &before).unwrap();
        assert_eq!(saves_in(&folder.0).iter().filter(|s| s.whole).map(|s| s.courses).collect::<Vec<_>>(), [1]);
        std::fs::remove_file(&before).unwrap();
        // as long as somebody plays it, all of them are there
        let m = &matches::list_in(&folder.0.join("matches"))[0];
        let save = |written: i64| Save { auto: true, written: written as u64, network: false, ..whole.clone() };
        let (began, last) = m.played();
        assert!(has_as_well(m, &save(last)) && has_as_well(m, &save(began)));
        assert!(!has_as_well(m, &save(began - 1)) && !has_as_well(m, &save(last + 3600)), "that was another match");
        assert!(!has_as_well(m, &Save { network: true, ..save(last) }));
    }
    use wusel_catalog::{Text, What};

    fn map(game: GameId, name: &str, path: &str) -> MapEntry {
        MapEntry { name: Text::Game(name.into()), what: What::File(path.into()), ..wusel_catalog::random_maps(game) }
    }

    /// The page of all numbers: nobody can tell two things with one name apart, and nobody knows
    /// what "1" is. Of the games that are here.
    #[test]
    fn everything_with_a_number_has_a_name_of_its_own() {
        for n in numbers(Language::English) {
            let mut names = BTreeMap::<_, std::collections::BTreeSet<&str>>::new();
            let mut nameless = std::collections::BTreeSet::new();
            for s in &n.stats {
                let key = wusel_catalog::numbers::title_key(s);
                let own = s.tribe.and_then(|t| n.titles.get(&format!("{}@{t}", s.of)));
                if s.of.starts_with("SPELL_") && own.is_none() {
                    nameless.insert(format!("{key}@{:?}", s.tribe));
                }
                let Some(title) = n.titles.get(&key).or_else(|| n.titles.get(&s.of)) else {
                    nameless.insert(key);
                    continue;
                };
                assert!(title.chars().any(char::is_alphabetic) && !title.contains(['_', '\n']), "{} {key}: {title}", n.tag);
                names.entry((s.subject, title)).or_default().insert(&s.of);
            }
            assert!(nameless.is_empty(), "{} has no name for {nameless:?}", n.tag);
            let twice: Vec<_> = names.iter().filter(|n| n.1.len() > 1).collect();
            assert!(twice.is_empty(), "{}: {twice:?}", n.tag);
        }
    }

    /// Everything a preset means, whatever is written down and whatever is as usual.
    fn all_of(p: &options::Preset) -> (Vec<i32>, String) {
        let values = options::OPTIONS.iter().filter(|o| o.in_presets()).map(|o| p.value(o)).collect();
        (values, format!("{} {} {} {} {:?} {:?}", p.name, p.base, p.author, p.description, p.all_numbers(), p.unknown()))
    }

    /// The menu reads codes with a table of its own: every code people have shared must give the same
    /// preset there, and lose nothing on the way to its file and back.
    #[test]
    fn the_menu_reads_codes_like_everybody_else() {
        let codes = include_str!("../../../wusel-options/tests/codes.txt");
        let table = options();
        let offered: Vec<_> = options::OPTIONS.iter().filter(|o| o.in_presets()).map(|o| (o, decides(o) && options::offered(o))).collect();
        let mut n = 0;
        for code in codes.lines().filter(|l| l.starts_with("WuselPreset")) {
            let (right, _) = wusel_options::text::from_text(code).unwrap();
            let read = wusel_menu::shared::presets(code, &table, &[]);
            let p = &read.presets[0].preset;
            let mut own = kept_preset(p);
            assert_eq!(all_of(&own), all_of(&right), "{code}");
            // and once more, as it comes from the file
            own.id = "own-1".into();
            let again = kept_preset(&preset(&own, Mark::default(), &offered));
            assert_eq!(all_of(&again), all_of(&right), "{code}");
            // what the menu shares is the same preset, too
            let code = wusel_menu::shared::code(&preset(&own, Mark::default(), &offered), &table, "0");
            assert_eq!(all_of(&wusel_options::text::from_text(&code).unwrap().0), all_of(&right), "{code}");
            n += 1;
        }
        assert!(n >= 5, "only {n} codes");
    }

    /// Those of a lesson kept while lessons were only counted have its picture, like those of today.
    #[test]
    fn savegames_of_a_lesson() {
        let mut campaigns = wusel_catalog::campaigns::of(GameId::S4, None, Language::German);
        let c = campaigns.iter_mut().find(|c| c.id == "s4:tutorial").unwrap();
        c.missions.iter_mut().for_each(|m| m.map.path = Some(m.map.name.clone().into()));
        let save = |map: &str| Save { map: map.into(), games: vec![GameId::S4], ..Save::default() };
        let saves = ["Tutorial 3", "Tutorial 3 · Nahrung", "Tutorial 13"].map(save).to_vec();
        let mut w = World { campaigns, saves, language: Language::German, ..World::default() };
        previews(&mut w);
        let third = Some(Picture::Mission("s4:tutorial".into(), "3".into()));
        assert_eq!(w.saves.iter().map(|s| s.picture.clone()).collect::<Vec<_>>(), [third.clone(), third, None]);
    }

    #[test]
    fn savegames_show_the_map_they_are_from() {
        let save = |map: &str, games: &[GameId], picture| Save { map: map.into(), games: games.to_vec(), picture, ..Save::default() };
        let replay = |map: &str| Replay { map: map.into(), ..Replay::default() };
        let gone = Picture::Mission("s4:roman".into(), "1".into());
        let mut w = World {
            maps: vec![
                wusel_catalog::random_maps(GameId::S4),
                map(GameId::S3, "Two Islands", "/s3/islands.map"),
                map(GameId::S4, "Two Islands", "/s4/islands.map"),
                map(GameId::S4, "Green Valley", "/s4/valley.map"),
                MapEntry { titles: vec!["Carthage".into()], ..map(GameId::S4, "Karthago", "/s4/karthago.map") },
            ],
            saves: vec![
                save("Two Islands", &[GameId::S4], None),
                save("Two Islands", &[GameId::S2], None),
                save("Green Valley", &[GameId::S4], Some(gone)),
                save("Somewhere", &[GameId::S4], None),
                save("", &[GameId::S4], None),
                save("Carthage", &[GameId::S4], None),
            ],
            replays: vec![replay("Green Valley"), replay("Two Islands")],
            ..World::default()
        };
        for _ in 0..2 {
            previews(&mut w);
            let of = |path: &str| Some(Picture::Map(path.into()));
            let saves: Vec<_> = w.saves.iter().map(|s| s.picture.clone()).collect();
            assert_eq!(saves, [of("/s4/islands.map"), None, of("/s4/valley.map"), None, None, of("/s4/karthago.map")]);
            assert_eq!(w.saves[5].map, "Karthago", "as all lists show it");
            let replays: Vec<_> = w.replays.iter().map(|r| r.picture.clone()).collect();
            assert_eq!(replays, [of("/s4/valley.map"), None], "two games have such a map");
        }
        // the map is gone
        w.maps.clear();
        previews(&mut w);
        assert!(w.saves.iter().all(|s| s.picture.is_none()) && w.replays.iter().all(|r| r.picture.is_none()));
    }
}
