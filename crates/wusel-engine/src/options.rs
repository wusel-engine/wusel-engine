//! Engine options and presets: everything the engine does beyond the
//! original game sits behind an option, and a preset holds a value for each.
//!
//! - `Scope::Global` options are the machine's settings (settings.rs):
//!   language, display, volumes, controllers, updates, crash reports. No
//!   preset changes them.
//! - `Scope::Local` options change only what this player sees and does:
//!   in a network game every player keeps their own value.
//! - `Scope::Rule` options must be the same for every player of a network
//!   game (they change the game itself, or would give one player an edge):
//!   the host's values travel to every guest when the game starts
//!   (`session_rules`, `wusel_net::msg::Msg::Options`) and apply on every
//!   machine until it ends (`set_session_rules`); the settings screen marks
//!   them and does not change them meanwhile.
//!
//! Every option is declared with `local` or `rule`: a new one has to be
//! put in one of the two. When in doubt, `rule`.
//!
//! Value 0 is always the original game's behaviour, so the Vanilla preset
//! is all zeros. Three presets are built in (`BUILTIN`); the player's own
//! are JSON files in `paths::user_dir()/presets/` (`Store`): a name, the
//! built-in preset they started from and their values. Unknown keys are
//! ignored, missing ones take the base preset's value, values are clamped.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// The machine's settings, outside the presets.
    General,
    Display,
    Interface,
    Gameplay,
    Multiplayer,
    Advanced,
}

pub const CATEGORIES: [Category; 6] = [
    Category::General,
    Category::Display,
    Category::Interface,
    Category::Gameplay,
    Category::Multiplayer,
    Category::Advanced,
];

impl Category {
    /// Text key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Category::General => "optcat-general",
            Category::Display => "optcat-display",
            Category::Interface => "optcat-interface",
            Category::Gameplay => "optcat-gameplay",
            Category::Multiplayer => "optcat-multiplayer",
            Category::Advanced => "optcat-advanced",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    Local,
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    /// One of these (text keys of the value names).
    Choice(&'static [&'static str]),
    /// 0..=10, shown as tens of percent.
    Percent,
    /// An entry of `settings::LANGUAGES`.
    Language,
}

pub struct Opt {
    /// Key in preset files and reports; `opt-<key>` / `opt-<key>-desc`
    /// are its name and description.
    pub key: &'static str,
    pub cat: Category,
    pub scope: Scope,
    pub kind: Kind,
    /// Values of the built-in presets (`BUILTIN` order); unused for
    /// `Scope::Global`.
    pub presets: [i32; 3],
}

impl Opt {
    pub fn max(&self) -> i32 {
        match self.kind {
            Kind::Toggle => 1,
            Kind::Choice(v) => v.len() as i32 - 1,
            Kind::Percent => 10,
            Kind::Language => crate::settings::LANGUAGES.len() as i32 - 1,
        }
    }

    pub fn clamp(&self, v: i32) -> i32 {
        v.clamp(0, self.max())
    }

    pub fn name_key(&self) -> String {
        format!("opt-{}", self.key.replace('_', "-"))
    }

    pub fn desc_key(&self) -> String {
        format!("{}-desc", self.name_key())
    }

    /// The value as shown.
    pub fn label(&self, v: i32) -> String {
        match self.kind {
            Kind::Toggle => tr!(if v != 0 { "sp-on" } else { "sp-off" }),
            Kind::Choice(names) => tr!(names[self.clamp(v) as usize]),
            Kind::Percent => format!("{} %", self.clamp(v) * 10),
            Kind::Language => crate::settings::LANGUAGES[self.clamp(v) as usize].1.to_string(),
        }
    }

    /// The option is shown on this machine.
    pub fn offered(&self) -> bool {
        match self.key {
            // a platform that installs updates itself has no use for it
            "auto_updates" => !crate::platform::get().manages_updates(),
            "hd_graphics" | "hd_ground" | "hd_memory" => crate::hd::folder().is_some(),
            "fullscreen" | "resizable_window" | "fullscreen_key" | "controller" | "split_screen" => {
                !cfg!(target_os = "android")
            }
            _ => true,
        }
    }
}

/// An option only for this player (display, interface, tools that change
/// nothing for the others).
const fn local(key: &'static str, cat: Category, kind: Kind, presets: [i32; 3]) -> Opt {
    Opt { key, cat, scope: Scope::Local, kind, presets }
}

/// An option every player of a network game must share: the host's value
/// applies to everyone.
const fn rule(key: &'static str, cat: Category, kind: Kind, presets: [i32; 3]) -> Opt {
    Opt { key, cat, scope: Scope::Rule, kind, presets }
}

const fn global(key: &'static str, kind: Kind) -> Opt {
    Opt { key, cat: Category::General, scope: Scope::Global, kind, presets: [0; 3] }
}

/// Every option, in the order of the settings screen.
pub const OPTIONS: &[Opt] = &[
    global("language", Kind::Language),
    global("fullscreen", Kind::Toggle),
    global("fx_volume", Kind::Percent),
    global("music_volume", Kind::Percent),
    global("controller", Kind::Toggle),
    global("auto_updates", Kind::Toggle),
    global("show_changelog", Kind::Toggle),
    global("crash_reports", Kind::Toggle),
    local("resizable_window", Category::Display, Kind::Toggle, [0, 1, 1]),
    local("fullscreen_key", Category::Display, Kind::Toggle, [0, 1, 1]),
    local(
        "hd_graphics",
        Category::Display,
        Kind::Choice(&["opt-hd-graphics-off", "opt-hd-graphics-small", "opt-hd-graphics-full"]),
        [0, 0, 2],
    ),
    local(
        "hd_ground",
        Category::Display,
        Kind::Choice(&["opt-hd-ground-off", "opt-hd-ground-map", "opt-hd-ground-lava", "opt-hd-ground-snow"]),
        [0, 0, 1],
    ),
    local("touch_buttons", Category::Interface, Kind::Toggle, [0, 1, 1]),
    local("replays", Category::Interface, Kind::Toggle, [0, 0, 1]),
    local(
        "repeat_build",
        Category::Interface,
        Kind::Choice(&["sp-off", "opt-repeat-build-shift", "opt-repeat-build-always"]),
        [0, 1, 1],
    ),
    local("map_search", Category::Interface, Kind::Toggle, [0, 1, 1]),
    rule("transport_plus", Category::Gameplay, Kind::Toggle, [0, 1, 1]),
    rule(
        "settler_limit",
        Category::Gameplay,
        Kind::Choice(&["opt-settler-limit-original", "opt-settler-limit-double", "opt-settler-limit-quadruple"]),
        [0, 0, 0],
    ),
    rule("big_selection", Category::Gameplay, Kind::Toggle, [0, 0, 1]),
    local("game_speed", Category::Gameplay, Kind::Toggle, [0, 1, 1]),
    local("split_screen", Category::Multiplayer, Kind::Toggle, [0, 0, 1]),
    rule("shared_tribes", Category::Multiplayer, Kind::Toggle, [0, 0, 1]),
    rule("coop_campaign", Category::Multiplayer, Kind::Toggle, [0, 0, 1]),
    local(
        "frame_log",
        Category::Advanced,
        Kind::Choice(&["opt-frame-log-off", "opt-frame-log-auto", "opt-frame-log-on"]),
        [0, 1, 1],
    ),
    local(
        "hd_memory",
        Category::Advanced,
        Kind::Choice(&["opt-hd-memory-auto", "opt-hd-memory-128", "opt-hd-memory-256", "opt-hd-memory-512", "opt-hd-memory-1024"]),
        [0, 0, 0],
    ),
    rule("debug_build_key", Category::Advanced, Kind::Toggle, [0, 0, 0]),
];

pub fn find(key: &str) -> Option<&'static Opt> {
    OPTIONS.iter().find(|o| o.key == key)
}

/// The built-in presets: Vanilla, Vanilla+, Recommended.
pub const BUILTIN: [&str; 3] = ["vanilla", "vanilla-plus", "recommended"];
pub const VANILLA: usize = 0;
pub const DEFAULT: &str = "recommended";

/// A preset: built in (`custom` false) or the player's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub id: String,
    /// The player's name for it (built-in ones are named by `tr`).
    pub name: String,
    pub custom: bool,
    /// The built-in preset it started from (`BUILTIN` index).
    pub base: usize,
    pub values: BTreeMap<String, i32>,
}

impl Preset {
    pub fn builtin(i: usize) -> Preset {
        Preset { id: BUILTIN[i].into(), name: String::new(), custom: false, base: i, values: BTreeMap::new() }
    }

    pub fn by_id(id: &str) -> Option<Preset> {
        BUILTIN.iter().position(|b| *b == id).map(Preset::builtin)
    }

    /// The name to show, in the current language for built-in ones.
    pub fn title(&self) -> String {
        if self.custom { self.name.clone() } else { tr!(&format!("preset-{}", self.id)) }
    }

    pub fn description(&self) -> String {
        if self.custom {
            tr!("preset-custom-desc", base = tr!(&format!("preset-{}", BUILTIN[self.base])).as_str())
        } else {
            tr!(&format!("preset-{}-desc", self.id))
        }
    }

    /// The value of a preset option (`Scope::Global` ones are not in presets).
    pub fn value(&self, o: &Opt) -> i32 {
        match self.values.get(o.key) {
            Some(&v) if self.custom => o.clamp(v),
            _ => o.presets[self.base.min(2)],
        }
    }

    /// Everything that differs from its base, as `key=value` (reports).
    pub fn changes(&self) -> Vec<String> {
        OPTIONS
            .iter()
            .filter(|o| o.scope != Scope::Global && self.value(o) != o.presets[self.base.min(2)])
            .map(|o| format!("{}={}", o.key, self.value(o)))
            .collect()
    }

    fn to_json(&self) -> String {
        let values: serde_json::Map<String, serde_json::Value> = OPTIONS
            .iter()
            .filter(|o| o.scope != Scope::Global)
            .map(|o| (o.key.to_string(), self.value(o).into()))
            .collect();
        let v = serde_json::json!({
            "name": self.name,
            "base": BUILTIN[self.base.min(2)],
            "values": values,
        });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }

    fn from_json(id: &str, text: &str) -> Option<Preset> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let name = clean_name(v.get("name")?.as_str()?);
        let base = v.get("base").and_then(|b| b.as_str()).and_then(|b| BUILTIN.iter().position(|x| *x == b)).unwrap_or(2);
        let mut values = BTreeMap::new();
        if let Some(m) = v.get("values").and_then(|m| m.as_object()) {
            for (k, x) in m {
                let (Some(o), Some(n)) = (find(k), x.as_i64().or_else(|| x.as_bool().map(i64::from))) else {
                    continue;
                };
                if o.scope != Scope::Global {
                    values.insert(o.key.to_string(), o.clamp(n.clamp(i32::MIN as i64, i32::MAX as i64) as i32));
                }
            }
        }
        // a preset without its keys takes its base preset's values
        for o in OPTIONS.iter().filter(|o| o.scope != Scope::Global) {
            values.entry(o.key.to_string()).or_insert(o.presets[base]);
        }
        Some(Preset { id: id.into(), name: if name.is_empty() { id.into() } else { name }, custom: true, base, values })
    }
}

/// A preset name as typed: printable, at most 32 characters.
pub fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(32).collect::<String>().trim().to_string()
}

/// The player's presets: JSON files in one folder.
pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn user() -> Store {
        Store { dir: crate::paths::user_dir().join("presets") }
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// The built-in presets, then the player's by name.
    pub fn list(&self) -> Vec<Preset> {
        let mut own: Vec<Preset> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "json") {
                    return None;
                }
                let id = p.file_stem()?.to_str()?.to_string();
                if !valid_id(&id) {
                    return None;
                }
                Preset::from_json(&id, &std::fs::read_to_string(&p).ok()?)
            })
            .collect();
        own.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        (0..3).map(Preset::builtin).chain(own).collect()
    }

    pub fn load(&self, id: &str) -> Option<Preset> {
        if let Some(p) = Preset::by_id(id) {
            return Some(p);
        }
        if !valid_id(id) {
            return None;
        }
        Preset::from_json(id, &std::fs::read_to_string(self.path(id)).ok()?)
    }

    pub fn save(&self, p: &Preset) -> std::io::Result<()> {
        if !p.custom || !valid_id(&p.id) {
            return Err(std::io::Error::other("not a custom preset"));
        }
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.path(&p.id), p.to_json())
    }

    /// A personal copy of `from` named `name` (saved).
    pub fn copy(&self, from: &Preset, name: &str) -> std::io::Result<Preset> {
        let name = clean_name(name);
        let mut values = BTreeMap::new();
        for o in OPTIONS.iter().filter(|o| o.scope != Scope::Global) {
            values.insert(o.key.to_string(), from.value(o));
        }
        let p = Preset { id: self.new_id(&name), name, custom: true, base: from.base, values };
        self.save(&p)?;
        Ok(p)
    }

    pub fn rename(&self, id: &str, name: &str) -> std::io::Result<Preset> {
        let mut p = self.load(id).filter(|p| p.custom).ok_or_else(|| std::io::Error::other("no such preset"))?;
        let name = clean_name(name);
        if !name.is_empty() {
            p.name = name;
        }
        self.save(&p)?;
        Ok(p)
    }

    pub fn delete(&self, id: &str) -> std::io::Result<()> {
        if Preset::by_id(id).is_some() || !valid_id(id) {
            return Err(std::io::Error::other("a built-in preset"));
        }
        std::fs::remove_file(self.path(id))
    }

    /// A file id for a new preset named `name`.
    fn new_id(&self, name: &str) -> String {
        let mut slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        slug.truncate(24);
        if slug.is_empty() {
            slug = "preset".into();
        }
        let mut id = format!("my-{slug}");
        let mut n = 2;
        while self.path(&id).exists() {
            id = format!("my-{slug}-{n}");
            n += 1;
        }
        id
    }
}

/// Ids are file names: letters, digits and dashes.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The active preset and the rules of the running network game.
struct Active {
    preset: Preset,
    /// The host's `Scope::Rule` values while a network game runs.
    session: Option<BTreeMap<String, i32>>,
}

static ACTIVE: RwLock<Option<Active>> = RwLock::new(None);

fn with_active<T>(f: impl FnOnce(&Active) -> T) -> T {
    if let Some(a) = ACTIVE.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return f(a);
    }
    let id = crate::settings::get().preset;
    let preset = Store::user().load(&id).unwrap_or_else(|| Preset::builtin(2));
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let a = w.get_or_insert(Active { preset, session: None });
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
    if forced_vanilla() { Preset::builtin(VANILLA) } else { active() }
}

/// The value of an option `o` in `preset`, with the host's rules of a
/// running network game over the preset's `Scope::Rule` values.
pub fn resolve(o: &Opt, preset: &Preset, session: Option<&BTreeMap<String, i32>>) -> i32 {
    match (o.scope, session.and_then(|s| s.get(o.key))) {
        (Scope::Rule, Some(&v)) => o.clamp(v),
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
    with_active(|a| resolve(o, &a.preset, a.session.as_ref()))
}

/// The option `key` is on (not 0).
pub fn on(key: &str) -> bool {
    value(key) != 0
}

/// Choose the active preset (kept in settings.cfg).
pub fn set_active(p: Preset) {
    crate::settings::update(|s| s.preset = p.id.clone());
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let session = w.take().and_then(|a| a.session);
    *w = Some(Active { preset: p, session });
}

/// Change an option. A preset option changes the active preset; a
/// built-in one is copied first (the copy becomes the active one).
pub fn set(key: &str, v: i32) -> std::io::Result<()> {
    let Some(o) = find(key) else { return Ok(()) };
    let v = o.clamp(v);
    if o.scope == Scope::Global {
        crate::settings::update(|s| set_global(o, v, s));
        return Ok(());
    }
    let mut p = active();
    if p.value(o) == v {
        return Ok(());
    }
    let store = Store::user();
    if !p.custom {
        p = store.copy(&p, &tr!("preset-copy-name", name = p.title().as_str()))?;
    }
    p.values.insert(o.key.to_string(), v);
    store.save(&p)?;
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
        "language" => s.language = crate::settings::LANGUAGES[o.clamp(v) as usize].0,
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

/// The options whose text (name or description, through `text`) contains
/// every word of `query`, case-insensitively.
pub fn search(query: &str, text: impl Fn(&str) -> String) -> Vec<&'static Opt> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    OPTIONS
        .iter()
        .filter(|o| o.offered())
        .filter(|o| {
            let hay = format!("{} {} {}", text(&o.name_key()), text(&o.desc_key()), o.key).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// The gameplay options a new game starts with (they go into its state,
/// so savegames, replays and network snapshots keep them).
pub fn tweaks() -> wusel_game::game::Tweaks {
    wusel_game::game::Tweaks {
        transport_plus: on("transport_plus"),
        settler_limit: value("settler_limit") as u8,
        big_selection: on("big_selection"),
    }
}

/// The changed numbers of a game's buildings and units a new match begins
/// with, from the active preset: single player and the set-up of a lobby ask
/// here. (No preset has any yet.)
pub fn numbers(_game: wusel_match::GameId) -> wusel_match::Changes {
    wusel_match::Changes::default()
}

/// The values of the `Scope::Rule` options a host sends with the session
/// start (those of its effective preset).
pub fn session_rules() -> Vec<(String, i32)> {
    let p = effective();
    OPTIONS.iter().filter(|o| o.scope == Scope::Rule).map(|o| (o.key.to_string(), p.value(o))).collect()
}

/// A network game starts with the host's rules (`None`: it ended); unknown
/// keys are ignored.
pub fn set_session_rules(rules: Option<&[(String, i32)]>) {
    let session: Option<BTreeMap<String, i32>> = rules.map(|r| {
        r.iter()
            .filter_map(|(k, v)| find(k).filter(|o| o.scope == Scope::Rule).map(|o| (o.key.to_string(), o.clamp(*v))))
            .collect()
    });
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

pub fn summary_of(p: &Preset) -> String {
    let mut s = if p.custom {
        format!("preset=custom base={}", BUILTIN[p.base.min(2)])
    } else {
        format!("preset={}", p.id)
    };
    let changes = p.changes();
    if !changes.is_empty() {
        s.push_str(": ");
        s.push_str(&changes.join(" "));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("wusel-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store { dir }
    }

    fn catalog(lang: &str) -> crate::tr::Catalogs {
        let mut c = crate::tr::Catalogs::new(lang);
        for (l, ftl) in crate::tr::CATALOGS {
            if l == lang {
                c.add(l, ftl).unwrap();
            }
        }
        c
    }

    #[test]
    fn registry() {
        let mut keys = std::collections::BTreeSet::new();
        for o in OPTIONS {
            assert!(keys.insert(o.key), "{} twice", o.key);
            assert!(o.key.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{}", o.key);
            assert_eq!(o.scope == Scope::Global, o.cat == Category::General, "{}", o.key);
            if o.scope != Scope::Global {
                // value 0 is the original game: the Vanilla preset has all off
                assert_eq!(o.presets[VANILLA], 0, "{} in Vanilla", o.key);
                for v in o.presets {
                    assert_eq!(o.clamp(v), v, "{}", o.key);
                }
            }
            if let Kind::Choice(v) = o.kind {
                assert!(v.len() >= 2);
            }
        }
        // every category has options
        for c in CATEGORIES {
            assert!(OPTIONS.iter().any(|o| o.cat == c), "{c:?}");
        }
    }

    #[test]
    fn texts_in_every_language() {
        for (lang, _) in crate::tr::CATALOGS {
            let c = catalog(lang);
            let mut keys: Vec<String> = Vec::new();
            for o in OPTIONS {
                keys.push(o.name_key());
                keys.push(o.desc_key());
                if let Kind::Choice(v) = o.kind {
                    keys.extend(v.iter().map(|s| s.to_string()));
                }
            }
            for c in CATEGORIES {
                keys.push(c.key().into());
            }
            for k in ["opt-scope-rule-tag", "opt-scope-rule", "opt-scope-local", "settings-host-rules"] {
                keys.push(k.into());
            }
            for b in BUILTIN {
                keys.push(format!("preset-{b}"));
                keys.push(format!("preset-{b}-desc"));
            }
            // the language's own catalog only: no English fallback
            for k in keys {
                assert!(c.has(&k), "{lang}: {k}");
            }
        }
    }

    #[test]
    fn builtin_presets() {
        let v = Preset::builtin(VANILLA);
        let rec = Preset::builtin(2);
        for o in OPTIONS.iter().filter(|o| o.scope != Scope::Global) {
            assert_eq!(v.value(o), 0);
            assert_eq!(rec.value(o), o.presets[2]);
        }
        // Vanilla+ and Recommended add something
        assert!(OPTIONS.iter().any(|o| o.presets[1] != 0));
        assert!(OPTIONS.iter().any(|o| o.presets[2] > o.presets[1]));
        assert_eq!(Preset::by_id("vanilla-plus").unwrap().base, 1);
        assert!(Preset::by_id("mine").is_none());
    }

    #[test]
    fn store_copy_rename_delete() {
        let s = temp_store("store");
        assert_eq!(s.list().len(), 3);
        let base = Preset::builtin(1);
        let mut p = s.copy(&base, "  My game\n").unwrap();
        assert_eq!(p.name, "My game");
        assert_eq!(p.id, "my-my-game");
        assert!(p.custom);
        assert_eq!(p.base, 1);
        let o = find("replays").unwrap();
        assert_eq!(p.value(o), 0);
        p.values.insert("replays".into(), 1);
        s.save(&p).unwrap();
        let again = s.load(&p.id).unwrap();
        assert_eq!(again, p);
        // a second copy of the same name gets its own file
        let q = s.copy(&p, "My game").unwrap();
        assert_ne!(q.id, p.id);
        assert_eq!(q.value(o), 1);
        assert_eq!(s.list().len(), 5);
        let r = s.rename(&q.id, "Another").unwrap();
        assert_eq!(s.load(&q.id).unwrap().name, "Another");
        assert_eq!(r.id, q.id);
        assert!(s.rename("vanilla", "x").is_err());
        assert!(s.delete("recommended").is_err());
        assert!(s.delete("../etc").is_err());
        s.delete(&q.id).unwrap();
        assert!(s.load(&q.id).is_none());
        assert_eq!(s.list().len(), 4);
        let _ = std::fs::remove_dir_all(&s.dir);
    }

    #[test]
    fn preset_files_are_forgiving() {
        let s = temp_store("forgiving");
        std::fs::create_dir_all(&s.dir).unwrap();
        std::fs::write(
            s.dir.join("odd.json"),
            r#"{"name":"Odd","base":"vanilla","values":{"replays":7,"frame_log":-3,"nonsense":1,"language":5,"split_screen":true}}"#,
        )
        .unwrap();
        std::fs::write(s.dir.join("broken.json"), "{").unwrap();
        let p = s.load("odd").unwrap();
        assert_eq!(p.base, 0);
        assert_eq!(p.value(find("replays").unwrap()), 1);
        assert_eq!(p.value(find("frame_log").unwrap()), 0);
        assert_eq!(p.value(find("split_screen").unwrap()), 1);
        // missing keys: the base preset's values
        assert_eq!(p.value(find("fullscreen_key").unwrap()), 0);
        assert!(!p.values.contains_key("nonsense") && !p.values.contains_key("language"));
        assert!(s.load("broken").is_none());
        assert_eq!(s.list().len(), 4);
        let _ = std::fs::remove_dir_all(&s.dir);
    }

    #[test]
    fn search_names_and_descriptions() {
        let en = catalog("en");
        let hits = search("replay", |k| en.text(k));
        assert!(hits.iter().any(|o| o.key == "replays"));
        assert!(search("", |k| en.text(k)).is_empty());
        assert!(search("zzzz-nothing", |k| en.text(k)).is_empty());
        // in the current language
        let de = catalog("de");
        let name = de.text("opt-split-screen");
        let word = name.split_whitespace().next().unwrap().to_uppercase();
        assert!(search(&word, |k| de.text(k)).iter().any(|o| o.key == "split_screen"));
    }

    #[test]
    fn report_summary() {
        assert_eq!(summary_of(&Preset::builtin(2)), "preset=recommended");
        let s = temp_store("summary");
        let mut p = s.copy(&Preset::builtin(2), "Mine").unwrap();
        assert_eq!(summary_of(&p), "preset=custom base=recommended");
        p.values.insert("replays".into(), 0);
        p.values.insert("frame_log".into(), 2);
        assert_eq!(summary_of(&p), "preset=custom base=recommended: replays=0 frame_log=2");
        let _ = std::fs::remove_dir_all(&s.dir);
    }

    #[test]
    fn host_rules_override_rule_options_only() {
        let rule = Opt { key: "test_rule", cat: Category::Advanced, scope: Scope::Rule, kind: Kind::Toggle, presets: [0, 0, 1] };
        let local = find("replays").unwrap();
        let mine = Preset::builtin(2);
        let host: BTreeMap<String, i32> = [("test_rule".to_string(), 0), ("replays".to_string(), 0)].into();
        assert_eq!(resolve(&rule, &mine, None), 1);
        assert_eq!(resolve(&rule, &mine, Some(&host)), 0);
        // display and interface options stay the player's own
        assert_eq!(resolve(local, &mine, Some(&host)), 1);
    }

    /// Which options every player of a network game shares. A new option
    /// goes into one of the lists: think about whether a player could
    /// change the game for the others, or gain an edge, with it.
    #[test]
    fn shared_or_personal() {
        let rule = ["transport_plus", "settler_limit", "big_selection", "shared_tribes", "coop_campaign", "debug_build_key"];
        // game speed: single player only
        let local = [
            "resizable_window",
            "fullscreen_key",
            "hd_graphics",
            "hd_ground",
            "hd_memory",
            "touch_buttons",
            "replays",
            "repeat_build",
            "map_search",
            "game_speed",
            "split_screen",
            "frame_log",
        ];
        for o in OPTIONS.iter().filter(|o| o.scope != Scope::Global) {
            let want = if rule.contains(&o.key) {
                Scope::Rule
            } else {
                assert!(local.contains(&o.key), "{}: shared by every player or only for one? (rule or local)", o.key);
                Scope::Local
            };
            assert_eq!(o.scope, want, "{}", o.key);
        }
        // the host sends exactly these (`session_rules`)
        let shared: Vec<&str> = OPTIONS.iter().filter(|o| o.scope == Scope::Rule).map(|o| o.key).collect();
        assert_eq!(shared, rule);
    }
}
