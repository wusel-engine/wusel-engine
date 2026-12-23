//! The active preset, and whose options count now.
//!
//! Everything the engine does beyond the original games is an option in the
//! table of `wusel_options`, which also has the presets, their files and texts.
//! Here is what only the client knows:
//!
//! - which preset is active (settings.cfg), and that a launcher can ask for the
//!   original game;
//! - `Scope::Global` options are the machine's settings (settings.rs);
//! - `Scope::Rule` options must be the same for every player: a match begins
//!   with those of its host's preset ([`rules`], `wusel_match::options`), and in
//!   a network game they travel to every guest (`Msg::Options`) and apply on
//!   every machine until it ends ([`set_session_rules`]); the settings screen
//!   marks them and does not change them meanwhile;
//! - which options this machine can offer, and how their values are shown.

use std::sync::RwLock;
use wusel_match::{GameId, Match};
use wusel_options::{Amount, Difference, Game, Unit};
pub use wusel_options::{
    BUILTIN, CATEGORIES, Category, DEFAULT, Kind, OPTIONS, Opt, Preset, RECOMMENDED, Scope, Store, VANILLA, clean_name, find,
};

/// The player's own presets.
pub fn store() -> Store {
    Store { dir: crate::paths::user_dir().join("presets") }
}

/// The name of a preset, in the current language for built-in ones.
pub fn title(p: &Preset) -> String {
    if p.custom { p.name.clone() } else { tr!(&format!("preset-{}", p.id)) }
}

pub fn description(p: &Preset) -> String {
    if !p.custom {
        return tr!(&format!("preset-{}-desc", p.id));
    }
    let made_from = tr!("preset-custom-desc", base = tr!(&format!("preset-{}", BUILTIN[p.base])).as_str());
    if p.description.is_empty() { made_from } else { format!("{}\n\n{made_from}", p.description) }
}

/// The option is shown on this machine.
pub fn offered(o: &Opt) -> bool {
    match o.key {
        // a platform that installs updates itself has no use for it
        "auto_updates" => !crate::platform::get().manages_updates(),
        "hd_graphics" | "hd_ground" | "hd_memory" => crate::hd::folder().is_some(),
        "look_tribes" => wusel_match::files::folder(GameId::S3).is_some(),
        "fullscreen" | "resizable_window" | "fullscreen_key" | "controller" | "split_screen" => !cfg!(target_os = "android"),
        _ => true,
    }
}

/// The value as shown.
pub fn label(o: &Opt, v: i32) -> String {
    let v = o.clean(v);
    match o.kind {
        Kind::Switch => tr!(if v != 0 { "sp-on" } else { "sp-off" }),
        Kind::Choice(words) => tr!(words[v as usize].1),
        Kind::Volume => format!("{} %", v * 10),
        Kind::Language => language(v).1.to_string(),
        Kind::Amount(a) if v == 0 => tr!("opt-amount-original", n = amount(&a, a.original).as_str()),
        Kind::Amount(a) => amount(&a, v),
    }
}

fn amount(a: &Amount, n: i32) -> String {
    if a.unit == Unit::Percent { format!("{n} %") } else { n.to_string() }
}

fn language(v: i32) -> (u32, &'static str) {
    let all = crate::settings::LANGUAGES;
    all[(v.max(0) as usize).min(all.len() - 1)]
}

/// The value after `v` (`dir` 1) or before it (−1), round and round.
pub fn step(o: &Opt, v: i32, dir: i32) -> i32 {
    match o.kind {
        Kind::Language => (v + dir).rem_euclid(crate::settings::LANGUAGES.len() as i32),
        _ => o.step(v, dir),
    }
}

/// The host's rules while a network game runs.
type Session = Option<Vec<(String, i32)>>;

struct Active {
    preset: Preset,
    session: Session,
    /// A campaign mission runs: the built-in preset of all campaigns.
    campaign: Option<usize>,
}

static ACTIVE: RwLock<Option<Active>> = RwLock::new(None);

fn with_active<T>(f: impl FnOnce(&Active) -> T) -> T {
    if let Some(a) = ACTIVE.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return f(a);
    }
    let id = crate::settings::get().preset;
    let preset = store().load(&id).unwrap_or_else(|| Preset::builtin(RECOMMENDED));
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let a = w.get_or_insert(Active { preset, session: None, campaign: None });
    f(a)
}

/// The active preset (as chosen; a launcher may still force Vanilla).
pub fn active() -> Preset {
    with_active(|a| a.preset.clone())
}

/// A launcher asks for the original game: the Vanilla preset applies,
/// whatever was chosen.
pub fn forced_vanilla() -> bool {
    crate::platform::get().vanilla()
}

/// The preset whose values apply now.
pub fn effective() -> Preset {
    if forced_vanilla() { Preset::builtin(VANILLA) } else { with_active(|a| applied(a).into_owned()) }
}

fn applied(a: &Active) -> std::borrow::Cow<'_, Preset> {
    use std::borrow::Cow;
    a.campaign.map_or(Cow::Borrowed(&a.preset), |n| Cow::Owned(Preset::builtin(n)))
}

/// A mission of a campaign begins (`Some`: the preset of all campaigns), or
/// it is over.
pub fn set_campaign(preset: Option<usize>) {
    if with_active(|a| a.campaign == preset) {
        return;
    }
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.campaign = preset;
    }
}

/// A campaign mission runs: its preset stays as it is.
pub fn campaign() -> bool {
    with_active(|a| a.campaign.is_some())
}

/// The value of an option `o` in `preset`, with the host's rules of a
/// running network game over the preset's `Scope::Rule` values.
fn resolve(o: &Opt, preset: &Preset, session: &Session) -> i32 {
    let hosts = session.iter().flatten().find(|(k, _)| k == o.key);
    match (o.scope, hosts) {
        (Scope::Rule, Some((_, v))) => o.clean(*v),
        _ => preset.value(o),
    }
}

/// The current value of option `key` (0 for unknown keys).
pub fn value(key: &str) -> i32 {
    let Some(o) = find(key) else {
        debug_assert!(false, "unknown option {key}");
        return 0;
    };
    if o.scope == Scope::Global {
        return global_value(o, &crate::settings::get());
    }
    if forced_vanilla() {
        return o.presets[VANILLA];
    }
    with_active(|a| match a.campaign {
        // (asked many times per frame: no preset is made for it)
        Some(n) if a.session.is_none() => o.presets[n.min(2)],
        _ => resolve(o, &applied(a), &a.session),
    })
}

/// The option `key` is on (not 0).
pub fn on(key: &str) -> bool {
    value(key) != 0
}

/// Choose the active preset (kept in settings.cfg).
pub fn set_active(p: Preset) {
    crate::settings::update(|s| s.preset = p.id.clone());
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let (session, campaign) = w.take().map_or((None, None), |a| (a.session, a.campaign));
    *w = Some(Active { preset: p, session, campaign });
}

/// Change an option. A preset option changes the active preset; a
/// built-in one is copied first (the copy becomes the active one).
pub fn set(key: &str, v: i32) -> std::io::Result<()> {
    let Some(o) = find(key) else { return Ok(()) };
    let v = o.clean(v);
    if o.scope == Scope::Global {
        crate::settings::update(|s| set_global(o, v, s));
        return Ok(());
    }
    let mut p = active();
    if p.value(o) == v {
        return Ok(());
    }
    if !p.custom {
        p = store().copy(&p, &tr!("preset-copy-name", name = title(&p).as_str()))?;
    }
    p.set(o, v);
    store().save(&p)?;
    set_active(p);
    Ok(())
}

/// The value of a machine setting.
pub fn global_value(o: &Opt, s: &crate::settings::Settings) -> i32 {
    let a = s.audio(crate::audio::Settings { master: 100, fx: 100, music: 100, user_mp3: false });
    match o.key {
        "language" => crate::settings::LANGUAGES.iter().position(|l| l.0 == s.language).unwrap_or(0) as i32,
        "fullscreen" => s.fullscreen.or(crate::platform::get().defaults().fullscreen).unwrap_or(true) as i32,
        "fx_volume" => (a.fx as i32 + 5) / 10,
        "music_volume" => (a.music as i32 + 5) / 10,
        "controller" => s.controller as i32,
        "auto_updates" => s.auto_updates as i32,
        "show_changelog" => s.show_changelog as i32,
        "crash_reports" => s.crash_reports as i32,
        _ => 0,
    }
}

fn set_global(o: &Opt, v: i32, s: &mut crate::settings::Settings) {
    let on = v != 0;
    match o.key {
        "language" => s.language = language(v).0,
        "fullscreen" => s.fullscreen = Some(on),
        "fx_volume" => s.fx = Some((v * 10) as u8),
        "music_volume" => s.music = Some((v * 10) as u8),
        "controller" => s.controller = on,
        "auto_updates" => s.auto_updates = on,
        "show_changelog" => s.show_changelog = on,
        "crash_reports" => s.crash_reports = on,
        _ => {}
    }
}

/// The options that every player of a match of these games shares, for
/// `wusel_match::setup::Setup::options`.
pub fn rules(games: &[GameId]) -> Vec<(String, i32)> {
    effective().rules(&games.iter().map(|&g| Game::from(g)).collect::<Vec<_>>())
}

/// The same for a new match of Settlers IV that is made without a setup.
pub fn tweaks() -> wusel_game::game::Tweaks {
    wusel_match::options::s4(&rules(&[GameId::S4]))
}

/// The changed numbers of a game's buildings and units a new match begins
/// with, from the active preset: single player and the set-up of a lobby ask
/// here.
pub fn numbers(game: GameId) -> wusel_match::Changes {
    effective().numbers(game.into()).clone()
}

/// What the host of a running match tells its guests: the rules the match was
/// begun with (a savegame may be older than the preset), and what else its
/// players share.
pub fn session_rules(m: &Match) -> Vec<(String, i32)> {
    let mut all = rules(&m.games());
    for (key, v) in wusel_match::options::of(m) {
        if let Some(r) = all.iter_mut().find(|r| r.0 == key) {
            r.1 = v;
        }
    }
    all
}

/// A network game starts with the host's rules (`None`: it ended); unknown
/// keys are ignored.
pub fn set_session_rules(rules: Option<&[(String, i32)]>) {
    let known = |(k, v): &(String, i32)| find(k).filter(|o| o.scope == Scope::Rule).map(|o| (o.key.to_string(), o.clean(*v)));
    let session: Session = rules.map(|r| r.iter().filter_map(known).collect());
    // called every frame: only a change takes the lock for writing
    if with_active(|a| a.session == session) {
        return;
    }
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.session = session;
    }
}

/// A network game runs with the host's values of the `Scope::Rule`
/// options: they cannot be changed here until it ends.
pub fn host_rules() -> bool {
    with_active(|a| a.session.is_some())
}

/// For crash reports: the preset and what differs from its built-in base,
/// without waiting for a lock.
pub fn summary() -> String {
    let p = if forced_vanilla() {
        Some(Preset::builtin(VANILLA))
    } else {
        ACTIVE.try_read().ok().and_then(|a| a.as_ref().map(|a| a.preset.clone()))
    };
    let Some(p) = p else {
        return format!("preset={}", crate::settings::try_get().map_or(DEFAULT.to_string(), |s| s.preset));
    };
    summary_of(&p)
}

/// (Names, descriptions and authors are the player's own business.)
fn summary_of(p: &Preset) -> String {
    if !p.custom {
        return format!("preset={}", p.id);
    }
    let base = Preset::builtin(p.base);
    let mut numbers = 0;
    let mut changes: Vec<String> = Vec::new();
    for d in p.differences(&base) {
        match d {
            Difference::Option { option, here, .. } => changes.push(format!("{}={here}", option.key)),
            Difference::Number { .. } => numbers += 1,
        }
    }
    if numbers > 0 {
        changes.push(format!("numbers={numbers}"));
    }
    let colon = if changes.is_empty() { "" } else { ": " };
    format!("preset=custom base={}{colon}{}", base.id, changes.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts of the options and presets are tested in `wusel-options`;
    /// these are the client's own around them.
    #[test]
    fn texts_in_every_language() {
        for (lang, ftl) in crate::tr::CATALOGS {
            let mut c = crate::tr::Catalogs::new(lang);
            c.add(lang, ftl).unwrap();
            // the language's own catalog only: no English fallback
            for k in [
                "opt-scope-rule-tag",
                "opt-scope-rule",
                "opt-scope-local",
                "opt-next-game",
                "opt-original",
                "opt-amount-original",
                "settings-host-rules",
                "preset-custom-desc",
            ] {
                assert!(c.has(k), "{lang}: {k}");
            }
        }
    }

    #[test]
    fn labels() {
        let shown = |key: &str, v| label(find(key).unwrap(), v);
        assert_eq!([shown("fire_duration", 150), shown("fx_volume", 7), shown("woodcutter_range", 9)], ["150 %", "70 %", "9"]);
        assert!(shown("fire_duration", 0).contains("100 %"), "{}", shown("fire_duration", 0));
        for o in OPTIONS {
            for v in [o.clean(0), o.clean(1), o.clean(1000)] {
                let text = label(o, v);
                assert!(!text.is_empty() && !text.contains("opt-"), "{}: {text}", o.key);
            }
        }
        let languages = find("language").unwrap();
        let n = crate::settings::LANGUAGES.len() as i32;
        assert_eq!([step(languages, n - 1, 1), step(languages, 0, -1)], [0, n - 1]);
    }

    #[test]
    fn report_summary() {
        assert_eq!(summary_of(&Preset::builtin(2)), "preset=recommended");
        let mut p = Preset::own("Mine", 2);
        p.author = "Somebody".into();
        assert_eq!(summary_of(&p), "preset=custom base=recommended");
        p.set(find("replays").unwrap(), 0);
        p.set(find("frame_log").unwrap(), 2);
        assert_eq!(summary_of(&p), "preset=custom base=recommended: replays=0 frame_log=2");
        p.set_numbers(Game::S4, wusel_options::Changes([("tower.health".to_string(), 5)].into()));
        assert_eq!(summary_of(&p), "preset=custom base=recommended: replays=0 frame_log=2 numbers=1");
    }

    #[test]
    fn host_rules_override_rule_options_only() {
        let (rule, local) = (find("big_selection").unwrap(), find("replays").unwrap());
        let mine = Preset::builtin(2);
        let host: Session = Some(vec![(rule.key.into(), 0), (local.key.into(), 0)]);
        assert_eq!(resolve(rule, &mine, &None), 1);
        assert_eq!(resolve(rule, &mine, &host), 0);
        // display and interface options stay the player's own
        assert_eq!(resolve(local, &mine, &host), 1);
    }
}
