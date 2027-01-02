//! The active preset, and whose options count now.
//!
//! Everything the engine does beyond the original games is an option in the
//! table of `wusel_options`, which also has the presets, their files and texts.
//! Here is what only the client knows:
//!
//! - which preset is active (settings.cfg), and that a launcher can ask for the
//!   original game;
//! - `Scope::Global` options are the machine's settings (settings.rs);
//! - what a player has chosen of those that are a matter of the screen or of the person
//!   (`Opt::personal`) is kept there, too, beside every preset; until then the preset's value counts,
//!   and Vanilla always begins with its own menu ([`place`]);
//! - `Scope::Rule` options must be the same for every player: a match begins
//!   with those of its host's preset ([`rules`], `wusel_match::options`), and in
//!   a network game they travel to every guest (`Msg::Options`) and apply on
//!   every machine until it ends ([`set_session_rules`]); the settings screen
//!   marks them and does not change them meanwhile;
//! - which options this machine can offer, and how their values are shown;
//! - the key that shows other pictures for now ([`show_pictures`]).

use crate::replay::space;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use wusel_match::{GameId, Match};
use wusel_options::{Amount, Difference, Unit, of_game, shared};
pub use wusel_options::{
    BUILTIN, CATEGORIES, Category, DEFAULT, FIRST, Game, Kind, OPTIONS, Opt, Preset, RECOMMENDED, Scope, Store, VANILLA, balances, clean_name, find,
};

/// The player's own presets.
pub fn store() -> Store {
    Store { dir: crate::paths::set_in(crate::paths::user_dir()).join("presets") }
}

/// The name of a preset, in the current language for built-in ones and for those that are only
/// changed for now.
pub fn title(p: &Preset) -> String {
    match wusel_options::working(&p.id) {
        Some(built_in) => changed_title(built_in),
        None if p.custom => p.name.clone(),
        None => built_in_title(&p.id),
    }
}

fn built_in_title(id: &str) -> String {
    match balances::of(id) {
        Some((b, stays)) => balance_title(b, stays),
        None => tr!(&format!("preset-{id}")),
    }
}

/// "Wusel (Preseason) 4.0.6". `dated`: also since when there is this version.
pub fn balance_title(b: &balances::Balance, dated: bool) -> String {
    let name = tr!(&format!("page-preset-{}", b.family.tag()));
    let day = crate::dates::day_of(&b.date);
    let words = [name.as_str(), &b.version].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if dated { format!("{words}, {day}") } else { words }
}

fn changed_title(built_in: &str) -> String {
    tr!("page-preset-own", name = built_in_title(built_in).as_str())
}

pub fn description(p: &Preset) -> String {
    if let (false, Some((b, _))) = (p.custom, balances::of(&p.id)) {
        return format!("{} {}", tr!(&format!("page-preset-{}-desc", b.family.tag())), tr!("page-preset-since", date = crate::dates::day_of(&b.date).as_str()));
    }
    if !p.custom {
        return tr!(&format!("preset-{}-desc", p.id));
    }
    let made_from = tr!("preset-custom-desc", base = built_in_title(&p.origin().id).as_str());
    if p.description.is_empty() { made_from } else { format!("{}\n\n{made_from}", p.description) }
}

/// The option is shown on this machine.
pub fn offered(o: &Opt) -> bool {
    #[cfg(test)]
    if EVERY.get().is_some() {
        return true;
    }
    match o.key {
        key if wusel_options::SETTLED.contains(&key) => false,
        // a platform that installs updates itself has no use for it
        "auto_updates" | "test_versions" => !crate::platform::get().manages_updates(),
        // (what is installed has asked before)
        "desktop_entry" => crate::desktop::offered(),
        "offer_warpzone" => crate::platform::get().offers_warpzone(),
        "online_service" => crate::platform::get().online().is_some(),
        "join_copies" => GameId::ALL.into_iter().any(|g| wusel_match::files::folders(g).len() > 1),
        "hd_graphics" | "hd_ground" | "hd_memory" => crate::hd::folder().is_some(),
        "graphics_packs" => crate::home::sources::has_packs(),
        "ground_set" => crate::landscape::sets_to_choose() || crate::hd::folder().is_some(),
        "view_3d" => crate::solid::offered(),
        "view_3d_detail" | "view_3d_days" => wants_solid() && value("view_3d") > 0,
        "sound_output" => crate::outputs::offered(),
        "graphics" => choices(o) > 1,
        "look_tribes" => wusel_match::files::folder(GameId::S3).is_some(),
        // (a Mac has nothing to keep a pointer in a window)
        "keep_pointer" => !cfg!(any(target_os = "android", target_os = "macos")),
        "pause_away" | "replay_film" => !cfg!(target_os = "android"),
        "screen" => !cfg!(target_os = "android") && crate::desk_window::sizes().len() > 1,
        "fullscreen" | "resizable_window" | "fullscreen_key" | "controller" | "split_screen" => !cfg!(target_os = "android"),
        _ => true,
    }
}

/// So many of its choices there are on this machine.
pub fn choices(o: &Opt) -> usize {
    match (o.kind, o.key) {
        (Kind::Choice(_), "pointer") if crate::hd::folder().is_none() => 3,
        (Kind::Choice(_), "graphics") => crate::interface::choices(),
        (Kind::Choice(words), key) if is_land(key) => words.len().min(1 + crate::pictures::lenders(o.games)),
        (Kind::Choice(words), "screen") => words.len().min(1 + crate::desk_window::sizes().len()),
        (Kind::Choice(words), _) => words.len(),
        _ => 0,
    }
}

/// What a choice comes to on this machine: a preset may want one that is not here, which is as the
/// first then, the original's.
pub fn there(o: &Opt, v: i32) -> i32 {
    match o.kind {
        Kind::Choice(_) if v as usize >= choices(o) => 0,
        _ => v,
    }
}

/// The value as shown.
pub fn label(o: &Opt, v: i32) -> String {
    let v = there(o, o.clean(v));
    match o.kind {
        Kind::Switch => tr!(if v != 0 { "sp-on" } else { "sp-off" }),
        Kind::Choice(words) if o.key == "screen" && v > 0 => {
            let size = crate::desk_window::sizes().get(v as usize - 1).map(|(w, h)| format!(" ({w} × {h})"));
            tr!(words[v as usize].1) + &size.unwrap_or_default()
        }
        Kind::Choice(_) if o.key == "graphics" && v == 0 => crate::interface::by_itself(),
        Kind::Choice(_) if o.key == "drawing" && v == 0 => crate::simple::by_itself(),
        Kind::Choice(words) => tr!(words[v as usize].1),
        Kind::Volume => format!("{v} %"),
        Kind::Listed if o.key == "sound_output" => crate::outputs::names().into_iter().nth(v as usize).unwrap_or_else(|| tr!("opt-sound-output-system")),
        Kind::Listed => language(v).1.to_string(),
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
    let next = step_to(o, v, dir);
    if may_be(o.key, next) { next } else { step_to(o, next, dir) }
}

fn step_to(o: &Opt, v: i32, dir: i32) -> i32 {
    match o.kind {
        Kind::Listed if o.key == "sound_output" => (v + dir).rem_euclid(crate::outputs::names().len() as i32),
        Kind::Listed => (v + dir).rem_euclid(crate::settings::LANGUAGES.len() as i32),
        _ => o.step(v, dir),
    }
}

/// The host's rules while a network game runs.
type Session = Option<Vec<(String, i32)>>;

struct Active {
    preset: Preset,
    /// The same with the player's own choices over it, for what is seen.
    look: Preset,
    session: Session,
    /// A campaign mission runs: the built-in preset whose rules all campaigns have. What the player
    /// sees is the player's own there, too.
    campaign: Option<usize>,
    /// What the key for the pictures says, for each of [`Pictures`].
    shown: [Option<Shown>; PICTURES.len()],
    /// What the player has mixed for this match only, over what they have chosen for always: [`Shown::Others`] are
    /// these then. Nothing of it is kept.
    mixed: Option<Preset>,
}

#[cfg(test)]
thread_local! {
    /// (tests of whole pages) In this thread every option is there and has this value, or the
    /// nearest it can have.
    pub static EVERY: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    /// As if a match of Settlers IV ran.
    pub static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// See [`as_it_comes`].
    static AS_IT_COMES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whatever `what` does in this thread shows a game with its own pictures, peoples and ground, if
/// `own`: nothing of another game and no pack that was handed over, whatever the player has chosen.
/// (Finer pictures of the same things stay.)
pub fn as_it_comes<T>(own: bool, what: impl FnOnce() -> T) -> T {
    /// (also when `what` panics)
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            AS_IT_COMES.set(self.0);
        }
    }
    let _before = Before(AS_IT_COMES.replace(own || AS_IT_COMES.get()));
    what()
}

/// Whose look the tribes of The Settlers IV have.
const TRIBES: [&str; 4] = ["look_romans_s4", "look_vikings_s4", "look_mayans_s4", "look_trojans_s4"];

/// An option that gives a game other pictures than its own.
fn is_guise(key: &str) -> bool {
    is_land(key) || PEOPLES.contains(&key) || TRIBES.contains(&key) || matches!(key, "look_tribes" | "graphics_packs" | "ground_set")
}

/// Raised when values may have changed, see [`version`].
static VERSION: AtomicU32 = AtomicU32::new(0);

/// Another number than before: options or settings may have other values, and
/// whoever keeps some looks at them again.
pub fn version() -> u32 {
    VERSION.load(Ordering::Relaxed)
}

/// As many threads for matches as the option `threads` says, also when it has just changed, and new random maps
/// whose rivers reach the sea: for everybody who lets a match go on or chooses one.
pub(crate) fn use_cores() {
    const THREADS: [usize; 6] = [0, 1, 2, 4, 8, 16];
    static SEEN: AtomicU32 = AtomicU32::new(u32::MAX);
    let now = version();
    if SEEN.swap(now, Ordering::Relaxed) != now {
        wusel_threads::pool::set(THREADS.get(value("threads") as usize).copied().unwrap_or(0));
        wusel_mapkeys::rivers_reach_the_sea(true);
    }
}

pub(crate) fn changed() {
    VERSION.fetch_add(1, Ordering::Relaxed);
}

impl Active {
    fn new(preset: Preset) -> Self {
        Active { look: preset.clone(), preset, session: None, campaign: None, shown: Default::default(), mixed: None }
    }

    /// See [`lend`].
    fn lend(&mut self, pictures: Option<(Pictures, Shown)>) {
        (self.shown, self.mixed) = Default::default();
        if let Some((kind, shown)) = pictures {
            self.shown[kind as usize] = Some(shown);
        }
    }

    /// The player's own pictures in this match.
    fn own(&self) -> &Preset {
        self.mixed.as_ref().unwrap_or(&self.look)
    }

    /// See [`mix_pictures`].
    fn mix(&mut self, values: &[(&str, i32)]) {
        let mut all = self.own().clone();
        for (o, v) in values.iter().filter_map(|(key, v)| Some((find(key)?, *v))) {
            all.set(o, v);
        }
        for kind in PICTURES.into_iter().filter(|kind| kind.has_one_of(values)) {
            let others = kind.values(&all).any(|v| v != 0);
            self.shown[kind as usize] = Some(if others { Shown::Others } else { Shown::Originals });
        }
        self.mixed = Some(all);
    }
}

static ACTIVE: RwLock<Option<Active>> = RwLock::new(None);

fn with_active<T>(f: impl FnOnce(&Active) -> T) -> T {
    if let Some(a) = ACTIVE.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return f(a);
    }
    let id = crate::settings::get().preset;
    let preset = store().load(&id).unwrap_or_else(|| Preset::builtin(RECOMMENDED));
    let look = with_own(&preset);
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let a = w.get_or_insert(Active { look, ..Active::new(preset) });
    f(a)
}

/// Where the settings keep the player's own choice of an option while a preset made from this built-in
/// one counts. Whoever chooses Vanilla gets a menu without a land behind it and the ground the map says, and what they had
/// before when they come back.
fn place(o: &Opt, base: usize) -> String {
    let vanilla = base == VANILLA && ["menu_match", "ground_set"].contains(&o.key);
    if vanilla { format!("vanilla_{}", o.key) } else { o.key.into() }
}

/// The options that are the player's own choice, whatever the preset.
fn personal() -> impl Iterator<Item = &'static Opt> {
    OPTIONS.iter().filter(|o| o.personal)
}

/// A preset with the player's own choices over it.
fn with_own(preset: &Preset) -> Preset {
    let kept = crate::settings::get().own;
    let mut look = preset.clone();
    look.custom = true;
    for o in personal() {
        if let Some(v) = kept.get(&place(o, preset.base)).and_then(|word| read(o, word)) {
            look.set(o, v);
        }
    }
    look
}

/// A value as the settings have it: choices go by their words, as in presets.
fn written(o: &Opt, v: i32) -> String {
    match o.kind {
        Kind::Choice(words) => words[o.clean(v) as usize].0.into(),
        _ => v.to_string(),
    }
}

fn read(o: &Opt, word: &str) -> Option<i32> {
    match o.kind {
        // (a number is from when it was a switch)
        Kind::Choice(words) => words.iter().position(|w| w.0 == word).map(|n| n as i32).or_else(|| word.parse().ok().map(|v| o.clean(v))),
        _ => word.parse().ok().map(|v| o.clean(v)),
    }
}

/// Nobody has ever said which ground of Settlers IV they want to see, neither here nor in the preset.
pub fn ground_is_open() -> bool {
    let kept = crate::settings::get().own;
    ![RECOMMENDED, VANILLA].iter().any(|base| find("ground_set").is_some_and(|o| kept.contains_key(&place(o, *base)))) && value("ground_set") == 0
}

/// What of this belongs to the player when the preset `new` follows on `old`: nothing on the screen
/// changes with it but what `new` may bring along ([`place`]).
fn kept_for(old: &Active, new: &Preset) -> Vec<(String, String)> {
    let differs = |o: &&Opt| {
        let same = place(o, old.preset.base) == place(o, new.base);
        old.look.value(o) != if same { new.value(o) } else { o.presets[old.preset.base.min(RECOMMENDED)] }
    };
    personal().filter(differs).map(|o| (place(o, old.preset.base), written(o, old.look.value(o)))).collect()
}

/// What was made of a built-in preset only by choosing something of the screen, as long as that made one,
/// is that preset again.
pub fn tidy() {
    let p = active();
    if !forced_vanilla() && wusel_options::working(&p.id).is_some() && p.is_unchanged() {
        set_active(p.origin());
        _ = store().delete(&p.id);
    }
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

/// The preset the player has chosen, which the pages show and change.
pub fn own() -> Preset {
    if forced_vanilla() { Preset::builtin(VANILLA) } else { active() }
}

/// The preset whose values apply now.
pub fn effective() -> Preset {
    if forced_vanilla() { Preset::builtin(VANILLA) } else { with_active(|a| applied(a).into_owned()) }
}

fn applied(a: &Active) -> std::borrow::Cow<'_, Preset> {
    use std::borrow::Cow;
    a.campaign.map_or(Cow::Borrowed(&a.preset), |n| Cow::Owned(Preset::builtin(n)))
}

/// A mission of a campaign begins (`Some`: the preset whose rules all campaigns
/// have), or it is over.
pub fn set_campaign(preset: Option<usize>) {
    if with_active(|a| a.campaign == preset) {
        return;
    }
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.campaign = preset;
    }
    changed();
}

/// A campaign mission runs: its rules stay as they are.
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
    let v = set_to(key);
    if v != 0 && waits(key) { 0 } else { v }
}

/// The value it is set to, also where it does nothing yet ([`waits`]): what the settings show.
pub fn set_to(key: &str) -> i32 {
    let Some(o) = find(key) else {
        debug_assert!(false, "unknown option {key}");
        return 0;
    };
    if AS_IT_COMES.get() && is_guise(key) {
        return 0;
    }
    #[cfg(test)]
    if let Some(v) = EVERY.get() {
        return o.clean(v);
    }
    if o.scope == Scope::Global {
        return global_value(o, &crate::settings::now());
    }
    if forced_vanilla() {
        return o.presets[VANILLA];
    }
    if let Some(v) = crate::simple::instead(key) {
        return v;
    }
    with_active(|a| switched(a, o).unwrap_or_else(|| chosen(a, o)))
}

/// The time of a match is always there, in every game, and no key hides it: only whoever plays as in the
/// original may do without it.
pub fn clock_may_go() -> bool {
    forced_vanilla() || with_active(without_clock)
}

/// The one place that says who that is.
fn without_clock(a: &Active) -> bool {
    a.preset.base != RECOMMENDED
}

/// The option can have this value now, and the pages offer it.
pub fn may_be(key: &str, v: i32) -> bool {
    key != "clock" || v != 0 || clock_may_go()
}

/// Without the key for the pictures.
fn chosen(a: &Active, o: &Opt) -> i32 {
    match a.campaign {
        // (an older file may say otherwise: that is no mistake, and nobody is asked about it)
        _ if o.key == "clock" && a.preset.value(o) == 0 && !without_clock(a) => 1,
        _ if o.personal => a.look.value(o),
        // (asked many times per frame: no preset is made for it)
        Some(n) if o.scope == Scope::Rule && a.session.is_none() => o.presets[n.min(2)],
        Some(_) if o.scope == Scope::Rule => resolve(o, &applied(a), &a.session),
        _ => resolve(o, &a.preset, &a.session),
    }
}

/// A match of Settlers IV runs.
static OF_FOUR: AtomicBool = AtomicBool::new(false);

/// A match begins, of Settlers IV or of another game.
pub fn plays_four(it_is: bool) {
    if OF_FOUR.swap(it_is, Ordering::Relaxed) != it_is {
        changed();
    }
}

/// A match of Settlers IV runs, and nobody has asked for what is still being tried out: its panel has the
/// pages of the original and no others.
pub fn is_plain() -> bool {
    is_of_four() && !crate::settings::now().experimental
}

#[cfg(not(test))]
fn is_of_four() -> bool {
    OF_FOUR.load(Ordering::Relaxed)
}

/// (Tests run side by side: one that has a scene must not change what another one asks for.)
#[cfg(test)]
fn is_of_four() -> bool {
    PLAIN.get()
}

/// Nobody has approved this for Settlers IV yet: there it is as in the original ([`wusel_options::WAITING`]).
pub fn waits(key: &str) -> bool {
    wusel_options::WAITING.contains(&key) && is_plain()
}

/// The option `key` is on (not 0).
pub fn on(key: &str) -> bool {
    value(key) != 0
}

/// What enlarged pictures of Settlers IV look like.
pub fn pixels() -> crate::sprite::Pixels {
    if graphics().is_some() { crate::sprite::Pixels::Soft } else { crate::sprite::Pixels::Hard }
}

/// A step of the line "Graphics" above the one with the original's pictures. Both are soft where they are enlarged,
/// also where the pictures in HD are missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graphics {
    Hd,
    Sharp,
}

/// From this zoom on the land is as sharp as it gets, and from this one on, far away, as little.
const SHARP_FROM: f32 = 1.0;
const SHARP_TO: f32 = 0.4;

impl Graphics {
    /// The step that is nearest to what was chosen when these were several options. `None`: the original's pictures, and
    /// those are never sharpened.
    fn nearest(hd: i32, sharpen: i32) -> Option<Self> {
        (hd != 0).then_some(if matches!(sharpen, 2 | 4) { Graphics::Sharp } else { Graphics::Hd })
    }

    /// Its value of "sharpen".
    pub fn sharpen(self) -> i32 {
        match self {
            Graphics::Hd => 3,
            Graphics::Sharp => 4,
        }
    }

    /// How much sharper the land is drawn, in percent, where a pixel of the original is `zoom` pixels wide on the screen:
    /// less and less the further away it is, where fine pictures would flicker.
    pub fn sharper(self, zoom: f32) -> f32 {
        let (far, near) = match self {
            Graphics::Hd => (0.0, 80.0),
            Graphics::Sharp => (40.0, 150.0),
        };
        let t = ((zoom.max(0.01) / SHARP_TO).ln() / (SHARP_FROM / SHARP_TO).ln()).clamp(0.0, 1.0);
        far + (near - far) * t * t * (3.0 - 2.0 * t)
    }
}

pub fn graphics() -> Option<Graphics> {
    Graphics::nearest(value("hd_graphics"), value("sharpen"))
}

/// The mouse pointer while the map is dragged (option `drag_hides_pointer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dragging {
    /// The pointer or the sign of the original stands where the hand began.
    Original,
    Hidden,
    /// It stands there, as the one for moving the land.
    Stays,
}

pub fn dragging() -> Dragging {
    match value("drag_hides_pointer") {
        0 => Dragging::Original,
        1 => Dragging::Hidden,
        _ => Dragging::Stays,
    }
}

/// The next value of "sharpen" for the button of a match that goes through the two steps in HD.
pub fn sharper(now: i32) -> i32 {
    if Graphics::nearest(1, now) == Some(Graphics::Sharp) { Graphics::Hd } else { Graphics::Sharp }.sharpen()
}

static NO_WORLD: AtomicBool = AtomicBool::new(false);

/// The program was started with `--no-world`.
pub fn start_without_world() {
    NO_WORLD.store(true, Ordering::Relaxed);
}

static DEBUG: AtomicBool = AtomicBool::new(false);

/// The program was started with `--debug`: the debug view is there, new matches allow cheats
/// without asking, and everybody sees it at the player's name.
pub fn start_with_debug() {
    DEBUG.store(true, Ordering::Relaxed);
}

pub fn started_with_debug() -> bool {
    DEBUG.load(Ordering::Relaxed)
}

/// In a match only the interface is drawn, not the land and what is on it.
pub fn hides_world() -> bool {
    NO_WORLD.load(Ordering::Relaxed) || on("no_world")
}

/// Choose the active preset (kept in settings.cfg).
pub fn set_active(p: Preset) {
    crate::settings::update(|s| s.preset = p.id.clone());
    // another preset brings the numbers it has for the matches along
    if p.id != active().id {
        for game in PINNED {
            if let Some(all) = p.pinned(game) {
                let block = (game == "s4").then_some(crate::glance::BLOCK);
                crate::settings::update(|s| s.counters.extend([game].into_iter().chain(block).map(|kept| (kept.into(), all.into()))));
            }
        }
    }
    let kept = with_active(|a| kept_for(a, &p));
    crate::settings::update(|s| s.own.extend(kept));
    let look = with_own(&p);
    let mut w = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    let new = Active { look, ..Active::new(p) };
    *w = Some(match w.take() {
        Some(old) => {
            // whoever chooses pictures in the settings wants to see them
            let same = |kind: &Pictures| kind.values(&old.look).eq(kind.values(&new.look));
            let shown = PICTURES.map(|kind| old.shown[kind as usize].filter(|_| same(&kind)));
            let sharp = |p: &Preset| find(SHARP).map(|o| p.value(o));
            let stays = PICTURES.iter().filter(|kind| **kind != Pictures::Solid).all(same) && sharp(&old.look) == sharp(&new.look);
            let mixed = old.mixed.filter(|_| stays);
            Active { session: old.session, campaign: old.campaign, shown, mixed, ..new }
        }
        None => new,
    });
    drop(w);
    changed();
}

/// The games whose interface shows chosen numbers all the time ([`crate::glance`]).
const PINNED: [&str; 2] = ["s3", "s4"];

/// The player's presets with such numbers for a game: their names, and the numbers.
pub fn pinned(game: &str) -> Vec<(String, String)> {
    let all = store().list();
    all.iter().filter(|p| p.custom).filter_map(|p| Some((title(p), p.pinned(game)?.to_owned()))).collect()
}

/// The active preset, if it is one of the player's own, keeps these numbers. Its name then.
pub fn pin(game: &str, all: &str) -> Option<String> {
    let mut p = Some(active()).filter(|p| p.custom)?;
    p.set_pinned(game, all);
    store().save(&p).ok()?;
    let name = title(&p);
    with_active(|_| ());
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        (a.look, a.preset) = (with_own(&p), p);
    }
    Some(name)
}

/// What one key changes, to other pictures and back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pictures {
    /// The land and its people in Settlers I, II and III and in Widelands.
    Lands,
    /// The HD graphics of Settlers IV,
    Fine,
    /// and the tribes of Settlers III there.
    Tribes,
    /// Settlers I and II in 3D.
    Solid,
}

const PICTURES: [Pictures; 4] = [Pictures::Lands, Pictures::Fine, Pictures::Tribes, Pictures::Solid];

/// It can be mixed like a part of the pictures, and no key switches it with them.
const SHARP: &str = "sharpen";

/// What shows whole games. Each game has its own of them, see [`look`].
const LANDS: [&str; 5] = ["look_buildings", "look_settlers", "look_goods", "look_nature", "look_ground"];

/// One of these, whichever game's.
pub fn is_land(key: &str) -> bool {
    LANDS.contains(&shared(key))
}

/// Those of one game.
pub fn lands(game: Game) -> [&'static str; 5] {
    LANDS.map(|name| of_game(name, game))
}

/// Whose pictures this game has for something, such as `look_buildings`.
pub fn look(name: &'static str, game: GameId) -> i32 {
    value(of_game(name, game.into()))
}

/// Who shows a people, whatever its game shows otherwise.
const PEOPLES: [&str; 10] = [
    "look_first",
    "look_romans",
    "look_vikings",
    "look_japanese",
    "look_nubians",
    "look_barbarians",
    "look_empire",
    "look_atlanteans",
    "look_frisians",
    "look_amazons",
];

/// Who shows the peoples of the game that has this option.
pub fn peoples_beside(key: &str) -> impl Iterator<Item = &'static str> {
    let games = find(key).map_or(&[][..], |o| o.games);
    PEOPLES.into_iter().filter(move |key| find(key).is_some_and(|o| o.games.iter().any(|g| games.contains(g))))
}

impl Pictures {
    fn has_one_of(self, values: &[(&str, i32)]) -> bool {
        self.keys().any(|key| values.iter().any(|(k, _)| *k == key))
    }

    /// Its options, those of all games.
    fn keys(self) -> impl Iterator<Item = &'static str> {
        let more: &[&str] = match self {
            Self::Lands => &PEOPLES,
            Self::Fine => &["hd_graphics", "hd_ground"],
            Self::Tribes => &["look_tribes"],
            Self::Solid => &["view_3d"],
        };
        let lands = [Game::S1, Game::S2, Game::S3, Game::Widelands].into_iter().filter(move |_| self == Self::Lands).flat_map(lands);
        lands.chain(more.iter().copied())
    }

    /// The value with which nothing of the originals is left.
    fn all(self, key: &str) -> i32 {
        match key {
            "hd_graphics" => 2,
            _ if PEOPLES.contains(&key) => 0,
            _ => 1,
        }
    }

    fn values(self, preset: &Preset) -> impl Iterator<Item = i32> {
        self.keys().filter_map(find).map(|o| preset.value(o))
    }
}

/// What the player has chosen for one of these, for this match or for always; if there are only originals in it, what shows none of them (the lands
/// stay the originals then).
pub fn others(kind: Pictures, key: &str) -> i32 {
    with_active(|a| match find(key) {
        Some(o) if kind == Pictures::Lands || kind.values(a.own()).any(|v| v != 0) => a.own().value(o),
        Some(_) => kind.all(key),
        None => 0,
    })
}

/// Pictures that are shown for now, whatever the preset says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Originals,
    /// Those that the player has chosen in the preset; all of them if there
    /// are only originals in it.
    Others,
    /// Everything from the game with this value; peoples stay whoever the player has chosen.
    /// ([`Pictures::Lands`])
    Game(i32),
}

impl Active {
    /// The player has chosen a value for `key` in the settings, and wants to see it (as in [`set_active`]): also if
    /// it was theirs already, and the key for the pictures has shown others until now.
    fn take_look(&mut self, look: Preset, key: &str) {
        for kind in PICTURES {
            if kind.keys().any(|k| k == key) || !kind.values(&self.look).eq(kind.values(&look)) {
                self.shown[kind as usize] = None;
                // (the land in 3D is no part of a mixture)
                self.mixed = self.mixed.take().filter(|_| kind == Pictures::Solid);
            }
        }
        self.look = look;
    }
}

/// The value the key for the pictures gives this option for now.
fn switched(a: &Active, o: &Opt) -> Option<i32> {
    if o.key == SHARP {
        return a.mixed.as_ref().map(|all| all.value(o));
    }
    if a.shown.iter().all(Option::is_none) {
        return None;
    }
    let kind = PICTURES.into_iter().find(|k| k.keys().any(|key| key == o.key))?;
    Some(match a.shown[kind as usize]? {
        Shown::Originals => 0,
        Shown::Others if kind.values(a.own()).any(|v| v != 0) => a.own().value(o),
        Shown::Others => kind.all(o.key),
        Shown::Game(game) if is_land(o.key) => game,
        Shown::Game(_) => a.own().value(o),
    })
}

/// Where the key for other pictures is pressed.
#[derive(Clone, Copy, Debug)]
pub struct Stage<'a> {
    pub kind: Pictures,
    /// Whose match it is.
    pub game: Game,
    /// [`Pictures::Lands`]: the games that can lend it theirs, by the values of the options.
    pub there: &'a [i32],
}

impl Stage<'_> {
    /// Another game's pictures, or those of another people.
    fn is_other(self, o: &Opt, value: i32) -> bool {
        o.games.contains(&self.game) && if is_land(o.key) { self.there.contains(&value) } else { value != 0 }
    }

    fn options(self) -> impl Iterator<Item = &'static Opt> {
        self.kind.keys().filter_map(find)
    }

    /// What the key shows one after the other.
    fn round(self, preset: &Preset) -> Vec<Shown> {
        if self.kind != Pictures::Lands {
            return vec![Shown::Originals, Shown::Others];
        }
        let games = || lands(self.game).into_iter().filter_map(find).map(|o| preset.value(o));
        let peoples = self.options().any(|o| !is_land(o.key) && self.is_other(o, preset.value(o)));
        // (what the player has chosen may be one of these already)
        let whole = self.there.iter().filter(|game| peoples || games().any(|v| v != **game));
        let own = self.options().any(|o| self.is_other(o, preset.value(o))).then_some(Shown::Others);
        [Shown::Originals].into_iter().chain(whole.map(|game| Shown::Game(*game))).chain(own).collect()
    }

    /// What is shown now.
    fn now(self, a: &Active) -> Shown {
        let value = |o| switched(a, o).unwrap_or_else(|| chosen(a, o));
        match a.shown[self.kind as usize] {
            _ if !self.options().any(|o| self.is_other(o, value(o))) => Shown::Originals,
            Some(shown @ Shown::Game(_)) => shown,
            _ => Shown::Others,
        }
    }

    /// The one other game from which the player has chosen everything ([`Shown::Others`]), by its value.
    pub fn chosen_game(self) -> Option<i32> {
        with_active(|a| {
            let one = a.own().value(find(lands(self.game)[0])?);
            let all = self.options().filter(|o| o.games.contains(&self.game));
            let whole = |o: &Opt| a.own().value(o) == if is_land(o.key) { one } else { 0 };
            (self.there.contains(&one) && all.into_iter().all(whole)).then_some(one)
        })
    }

    /// Everything there is to show, and what of it is shown now.
    pub fn all(self) -> (Vec<Shown>, usize) {
        with_active(|a| {
            let (round, now) = (self.round(a.own()), self.now(a));
            let at = round.iter().position(|s| *s == now).unwrap_or(0);
            (round, at)
        })
    }
}

#[cfg(test)]
impl Stage<'_> {
    /// What comes after that which is shown now.
    fn next(self, a: &Active) -> Shown {
        let (round, now) = (self.round(a.own()), self.now(a));
        round[round.iter().position(|s| *s == now).map_or(0, |at| at + 1) % round.len()]
    }
}

/// The key for other pictures does something. (The player's own preset counts
/// in a campaign, too: pictures change no rules.)
pub fn may_switch_pictures() -> bool {
    players_own("look_switch")
}

/// The same in a match of Settlers IV.
pub fn may_switch_four() -> bool {
    may_switch_pictures() || wants_solid()
}

/// The land of Settlers I to IV is seen in 3D, or flat for a while with the key for other pictures: the
/// player wants that, for always or for this match, and there is everything for it here.
pub fn wants_solid() -> bool {
    let for_now = || !forced_vanilla() && with_active(|a| a.shown[Pictures::Solid as usize] == Some(Shown::Others));
    (players_own("view_3d") || for_now()) && crate::simple::instead("view_3d").is_none() && crate::solid::offered()
}

/// It is seen in 3D right now.
pub fn shows_solid() -> bool {
    wants_solid() && on("view_3d")
}

/// The settings can be opened during a match, with a key and a button.
pub fn may_open_settings() -> bool {
    players_own("match_settings")
}

/// Pages of the games themselves can change how the player's own preset draws
/// (not the original game a launcher asks for).
pub fn may_change_pictures() -> bool {
    !forced_vanilla()
}

/// The recommended value of an option.
pub fn best(key: &str) -> i32 {
    find(key).map_or(0, |o| o.presets[RECOMMENDED])
}

/// Change options with a button in the match. Pictures that a key shows for
/// now give way to the choice.
pub fn choose<const N: usize>(values: [(&str, i32); N]) {
    choose_all(&values);
}

pub fn choose_all(values: &[(&str, i32)]) {
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        for kind in PICTURES.into_iter().filter(|kind| kind.has_one_of(values)) {
            a.shown[kind as usize] = None;
            a.mixed = a.mixed.take().filter(|_| kind == Pictures::Solid);
        }
    }
    changed();
    for &(key, v) in values {
        if let Err(e) = set(key, v) {
            log::warn!("option {key} not kept: {e}");
        }
    }
}

/// The windows of the games lead to the chains of goods.
pub fn may_open_chains() -> bool {
    players_own("chains_button")
}

/// A page over the match compares everybody in it.
pub fn may_compare() -> bool {
    players_own("match_statistics")
}

/// The key for the help opens ours.
pub fn may_open_help() -> bool {
    may_ask_for_help()
}

/// The "?" at the panel leads to everything one can look up.
pub fn may_ask_for_help() -> bool {
    players_own("help_button")
}

/// The same in a match of Settlers IV: with our interface it has none, and what somebody needs there stands beside
/// what it is about.
pub fn four_has_help() -> bool {
    may_ask_for_help() && !crate::flat::is_ours()
}

/// What the map says of itself is in the news when the match begins.
pub fn may_say_map_words() -> bool {
    players_own("map_words")
}

/// The games' own menus have a button to write to the makers of the program.
pub fn may_report() -> bool {
    players_own("report_button")
}

/// Which keys a match begins with: those of each original, or the same in every game.
/// (They stay in a campaign, whose missions may have a preset of their own.)
pub fn keys() -> wusel_input::alike::Layout {
    wusel_input::alike::Layout { same: players_own("keys"), wasd: players_own("wasd_scroll") }
}

/// Whoever plays with fingers has buttons for what is a key elsewhere.
pub fn has_touch_buttons() -> bool {
    players_own("touch_buttons")
}

fn players_own(key: &str) -> bool {
    #[cfg(test)]
    if let Some(v) = EVERY.get() {
        return v != 0;
    }
    !forced_vanilla() && !waits(key) && find(key).is_some_and(|o| with_active(|a| a.look.value(o) != 0))
}

/// The match is shown with these pictures, until the player takes others or chooses some in the settings; no preset is
/// changed.
pub fn show_pictures<const N: usize>(all: [(Pictures, Shown); N]) {
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        for (kind, shown) in all {
            a.shown[kind as usize] = Some(shown);
        }
    }
    changed();
}

/// The match is shown with these values of single pictures, and with what the player has chosen for the others. Nothing of
/// it is kept either.
pub fn mix_pictures(values: &[(&str, i32)]) {
    with_active(|_| ());
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.mix(values);
    }
    changed();
}

/// What the player has said to graphics they choose during a match: they count for always, or only for that one.
/// `None`: nobody has asked them yet.
pub fn keeps_look() -> Option<bool> {
    match value("keep_look") {
        0 => None,
        v => Some(v == 2),
    }
}

/// A key goes on to the next choice of this option, and from the last one to the first: its value now.
/// (`None`: nothing beyond the original is wanted at all.)
pub fn turn(key: &str) -> Option<i32> {
    let o = find(key).filter(|_| !forced_vanilla())?;
    let next = (value(key) + 1) % choices(o).max(1) as i32;
    choose([(key, next)]);
    Some(value(key))
}

/// A match begins, with these pictures as if somebody had pressed the key for them, or (`None`) with what the player has
/// chosen for always; so it is, too, when it is over. What was shown only for the match before is gone.
pub fn lend(pictures: Option<(Pictures, Shown)>) {
    if with_active(|a| pictures.is_none() && a.mixed.is_none() && a.shown.iter().all(Option::is_none)) {
        return;
    }
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.lend(pictures);
    }
    changed();
}

/// Change an option. A preset option changes the active preset; a
/// built-in one is copied first (the copy becomes the active one). What is a
/// matter of the screen or of the person changes none.
pub fn set(key: &str, v: i32) -> std::io::Result<()> {
    let Some(o) = find(key) else { return Ok(()) };
    let v = o.clean(v);
    if o.scope == Scope::Global {
        crate::settings::update(|s| set_global(o, v, s));
        return Ok(());
    }
    let mut p = active();
    if o.personal {
        crate::settings::update(|s| _ = s.own.insert(place(o, p.base), written(o, v)));
        let look = with_own(&p);
        if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
            a.take_look(look, key);
        }
        changed();
        return Ok(());
    }
    if p.value(o) == v {
        return Ok(());
    }
    if !p.custom {
        p = store().working_copy(&p, &changed_title(&p.id))?;
    }
    p.set(o, v);
    if wusel_options::working(&p.id).is_some() && p.is_unchanged() {
        // all that was changed is as it was: nobody needs another preset for that
        _ = store().forget(&p.id);
        set_active(p.origin());
        return Ok(());
    }
    store().save(&p)?;
    set_active(p);
    Ok(())
}

/// The value of a machine setting.
pub fn global_value(o: &Opt, s: &crate::settings::Settings) -> i32 {
    let a = s.audio(crate::audio::Settings::default());
    match o.key {
        "language" => crate::settings::LANGUAGES.iter().position(|l| l.0 == s.language).unwrap_or(0) as i32,
        "fullscreen" => s.fullscreen.or(crate::platform::get().defaults().fullscreen).unwrap_or(true) as i32,
        "screen" => s.screen.into(),
        "keep_pointer" => s.keep_pointer as i32,
        "menu_size" => s.menu_size.into(),
        "colour_filter" => s.colour_filter.into(),
        "fx_volume" => a.fx.into(),
        "music_volume" => a.music.into(),
        "work_volume" => a.work.into(),
        "own_music" => a.user_mp3 as i32,
        "sound_output" => crate::outputs::value(s),
        "graphics" => crate::interface::value(s),
        "drawing" => s.drawing.into(),
        "controller" => s.controller as i32,
        "auto_updates" => s.auto_updates as i32,
        "test_versions" => s.test_versions as i32,
        "desktop_entry" => crate::desktop::is_on() as i32,
        "show_changelog" => s.show_changelog as i32,
        "crash_reports" => s.crash_reports as i32,
        "match_days" => space::DAYS.iter().position(|d| *d == space::Limits::of(s).days).unwrap_or(0) as i32,
        "match_room" => space::ROOM.iter().position(|r| *r == s.match_room).unwrap_or(0) as i32,
        "offer_warpzone" => s.offer_warpzone as i32,
        "online_service" => s.online_service as i32,
        "join_copies" => s.join_copies as i32,
        "guests" => s.guests as i32,
        "experimental" => s.experimental as i32,
        "widelands" => s.widelands.unwrap_or(false) as i32,
        _ => 0,
    }
}

fn set_global(o: &Opt, v: i32, s: &mut crate::settings::Settings) {
    let on = v != 0;
    match o.key {
        "language" => s.language = language(v).0,
        "fullscreen" => s.fullscreen = Some(on),
        "screen" => s.screen = o.clean(v) as u8,
        "keep_pointer" => s.keep_pointer = on,
        "menu_size" => s.menu_size = o.clean(v) as u8,
        "colour_filter" => s.colour_filter = o.clean(v) as u8,
        "fx_volume" => s.fx = Some(o.clean(v) as u8),
        "music_volume" => s.music = Some(o.clean(v) as u8),
        "work_volume" => s.work = Some(o.clean(v) as u8),
        "own_music" => s.user_mp3 = Some(on),
        "sound_output" => crate::outputs::choose(v, s),
        "graphics" => crate::interface::choose(v, s),
        "drawing" => s.drawing = o.clean(v) as u8,
        "controller" => s.controller = on,
        "auto_updates" => s.auto_updates = crate::settings::Updates::of(v.into()),
        "test_versions" => s.test_versions = v != 0,
        "desktop_entry" => crate::desktop::set(on),
        "show_changelog" => s.show_changelog = on,
        "crash_reports" => s.crash_reports = on,
        "match_days" => s.match_days = space::DAYS.get(v as usize).copied(),
        "match_room" => s.match_room = space::ROOM.get(v as usize).copied().unwrap_or(s.match_room),
        "offer_warpzone" => s.offer_warpzone = on,
        "online_service" => s.online_service = on,
        "join_copies" => {
            s.join_copies = on;
            wusel_match::lends::join(on);
        }
        "guests" => s.guests = on,
        "experimental" => s.experimental = on,
        "widelands" => {
            s.widelands = Some(on);
            // (nobody is at home in a game that is not there)
            s.original = s.original.take().filter(|t| on || t != "wl");
        }
        _ => {}
    }
}

/// The options that every player of a match of these games shares, for
/// `wusel_match::setup::Setup::options`.
pub fn rules(games: &[GameId]) -> Vec<(String, i32)> {
    let mut all = effective().rules(&games.iter().map(|&g| Game::from(g)).collect::<Vec<_>>());
    if started_with_debug() {
        all.iter_mut().filter(|(key, _)| key == "cheats").for_each(|r| r.1 = 1);
    }
    all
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
    session_rules_as(m, &[])
}

/// The same for a match that begins as it was `agreed` on in its room: the match itself does not
/// know all of that (how fast it runs).
pub fn session_rules_as(m: &Match, agreed: &[(String, i32)]) -> Vec<(String, i32)> {
    let mut all = rules(&m.games());
    for (key, v) in agreed.iter().cloned().chain(wusel_match::options::of(m)) {
        if let Some(r) = all.iter_mut().find(|r| r.0 == key) {
            r.1 = v;
        }
    }
    // (guests who come later have to know it before they read the match)
    if m.s4().is_some_and(|g| !g.rules().multiplayer) {
        all.push((wusel_net::lockstep::VALUES_ALONE.into(), 1));
    }
    all
}

/// A match with this among its options goes on from a replay.
const PLAYS_ON: &str = "plays-on";

/// The same for one that goes on from a replay: everybody has to know that it counts for nothing.
pub fn session_rules_again(m: &Match) -> Vec<(String, i32)> {
    session_rules(m).into_iter().chain([(PLAYS_ON.into(), 1)]).collect()
}

pub fn is_again(options: Option<&[(String, i32)]>) -> bool {
    options.is_some_and(|o| o.iter().any(|(key, on)| key == PLAYS_ON && *on != 0))
}

/// A network game starts with the host's rules (`None`: it ended); unknown
/// keys are ignored.
pub fn set_session_rules(rules: Option<&[(String, i32)]>) {
    let known = |(k, v): &(String, i32)| find(k).filter(|o| o.scope == Scope::Rule).map(|o| (o.key.to_string(), o.clean(*v)));
    let session: Session = rules.map(|r| {
        // (an older host may have said it in another way)
        let mut all = r.to_vec();
        wusel_options::renew_rules(&mut all);
        all.iter().filter_map(known).collect()
    });
    // called every frame: only a change takes the lock for writing
    if with_active(|a| a.session == session) {
        return;
    }
    if let Some(a) = ACTIVE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        a.session = session;
    }
    changed();
}

/// How long orders in a match with others wait at least, in milliseconds, if this is the host.
pub fn least_delay() -> u32 {
    [0, 300, 600, 1000].get(value("net_delay") as usize).copied().unwrap_or(0)
}

/// So many of the savegames that are written by themselves are kept: the small windows of the
/// originals have no room for more than the newest.
pub fn autosave_copies() -> usize {
    if on("save_page") { 5 } else { 1 }
}

/// How fast a match with others runs, as its host wants it.
pub fn match_speed() -> f32 {
    with_active(|a| speed_of(&a.session))
}

/// (A host of an older release says nothing about it: as usual, whatever the preset here has.)
fn speed_of(session: &Session) -> f32 {
    let said = session.iter().flatten().find(|(k, _)| k == "match_speed").map_or(0, |(_, v)| *v);
    if said == 0 { 1.0 } else { said as f32 / 100.0 }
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
            // (which balance says more than how many numbers)
            Difference::Number { name: balances::KEY, here, .. } => changes.push(format!("balance={}", here.unwrap_or(0))),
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

    /// The time of a match can be hidden only with what is as in the original, whatever an older file says.
    #[test]
    fn the_time_stays() {
        let clock = find("clock").unwrap();
        let with = |base: usize, v: i32| {
            let mut p = Preset::own("Mine", base);
            p.set(clock, v);
            chosen(&Active::new(p), clock)
        };
        assert_eq!([0, 1, 2].map(|v| with(RECOMMENDED, v)), [1, 1, 2]);
        for base in 0..RECOMMENDED {
            assert_eq!([0, 1, 2].map(|v| with(base, v)), [0, 1, 2]);
        }
        // the pages do not offer it either
        assert!(!clock_may_go());
        assert_eq!([1, 2].map(|v| step(clock, v, 1)), [2, 1]);
        assert_eq!([1, 2].map(|v| step(clock, v, -1)), [2, 1]);
    }

    /// The match behind the menu of one game is drawn like that.
    #[test]
    fn as_it_comes_a_game_has_its_own_pictures_whatever_is_chosen() {
        EVERY.set(Some(1));
        let guises: Vec<&str> = Pictures::Lands.keys().chain(TRIBES).chain(["look_tribes", "graphics_packs", "ground_set"]).collect();
        let chosen = || guises.iter().filter(|key| value(key) != 0).count();
        assert_eq!(chosen(), guises.len());
        as_it_comes(true, || {
            assert_eq!(chosen(), 0);
            assert_eq!(as_it_comes(false, chosen), 0, "one in the other");
            assert!(on("hd_graphics") && on("menu_match"), "everything else as the player wants it");
            // (whoever draws in another thread says so there)
            assert!(!std::thread::spawn(|| AS_IT_COMES.get()).join().unwrap());
        });
        assert_eq!(as_it_comes(false, chosen), guises.len());
        assert!(std::panic::catch_unwind(|| as_it_comes::<()>(true, || panic!("on purpose"))).is_err());
        assert_eq!(chosen(), guises.len(), "also after a failure");
        EVERY.set(None);
    }

    /// No switch of this machine is only drawn: what somebody turns on is on, and can be turned off.
    #[test]
    fn the_switches_of_the_machine_do_something() {
        // (these two reach beyond the settings)
        let elsewhere = ["desktop_entry", "join_copies"];
        let all = wusel_options::OPTIONS.iter().filter(|o| o.scope == Scope::Global && matches!(o.kind, wusel_options::Kind::Switch) && !elsewhere.contains(&o.key));
        for o in all {
            let mut s = crate::settings::Settings::default();
            for v in [1, 0, 1] {
                set_global(o, v, &mut s);
                assert_eq!(global_value(o, &s), v, "{}", o.key);
            }
        }
    }

    /// Each choice about old matches is one of its numbers.
    #[test]
    fn old_matches_go_as_the_player_has_said() {
        let mut s = crate::settings::Settings::default();
        let [days, room] = ["match_days", "match_room"].map(|key| find(key).unwrap());
        // (shown is what would be usual, and nothing goes until somebody has said it)
        assert_eq!((global_value(days, &s), global_value(room, &s), s.match_days), (1, 0, None));
        for (o, numbers) in [(days, space::DAYS), (room, space::ROOM)] {
            let wusel_options::Kind::Choice(words) = o.kind else { panic!("{}", o.key) };
            assert_eq!(words.len(), numbers.len(), "{}", o.key);
            for (v, number) in numbers.into_iter().enumerate() {
                set_global(o, v as i32, &mut s);
                assert_eq!(global_value(o, &s), v as i32, "{}", o.key);
                assert!(words[v].0.parse::<u32>().unwrap_or(0) == number, "{}: {}", o.key, words[v].0);
            }
        }
        assert_eq!(space::Limits::of(&s), space::Limits { days: 0, bytes: 50_000_000_000 });
    }

    /// Whatever somebody had chosen is one of the steps, and the button of the side panel goes through those in HD.
    #[test]
    fn former_graphics_are_the_nearest_step() {
        assert_eq!([0, 1, 2, 3, 4].map(|s| Graphics::nearest(0, s)), [None; 5]);
        for hd in [1, 2] {
            let (fine, sharp) = (Some(Graphics::Hd), Some(Graphics::Sharp));
            assert_eq!([0, 1, 2, 3, 4].map(|s| Graphics::nearest(hd, s)), [fine, fine, sharp, fine, sharp]);
        }
        assert_eq!([0, 1, 2, 3, 4].map(sharper), [4, 4, 3, 4, 3]);
    }

    /// Nobody sees a step while the view goes out or comes nearer.
    #[test]
    fn the_land_gets_softer_little_by_little() {
        for (step, far, near) in [(Graphics::Hd, 0.0, 80.0), (Graphics::Sharp, 40.0, 150.0)] {
            assert_eq!([0.05, 0.4, 1.0, 8.0].map(|z| step.sharper(z).round()), [far, far, near, near]);
            let all: Vec<f32> = (30..130).map(|n| step.sharper(n as f32 / 100.0)).collect();
            assert!(all.windows(2).all(|w| (-0.01..6.0).contains(&(w[1] - w[0]))), "{all:?}");
        }
    }

    #[test]
    fn the_host_says_how_fast_a_match_runs() {
        let said = |all: &[(&str, i32)]| Some(all.iter().map(|&(k, v)| (k.to_string(), v)).collect());
        assert_eq!([None, said(&[]), said(&[("match_speed", 0)]), said(&[("cheats", 1), ("match_speed", 250)])].map(|s| speed_of(&s)), [1.0, 1.0, 1.0, 2.5]);
    }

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
        assert_eq!([shown("fire_duration", 150), shown("fx_volume", 70), shown("woodcutter_range", 9)], ["150 %", "70 %", "9"]);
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

    /// What nobody has approved is as in the original in a match of Settlers IV, and as the preset says elsewhere.
    #[test]
    fn a_match_of_four_waits_for_a_word() {
        assert!(wusel_options::WAITING.iter().all(|key| !waits(key)));
        let copies = autosave_copies();
        PLAIN.set(true);
        for key in wusel_options::WAITING {
            assert_eq!(value(key), 0, "{key}");
        }
        // (the settings show what somebody has chosen: it counts in the other games)
        let kept = |plain: bool| {
            PLAIN.set(plain);
            wusel_options::WAITING.map(set_to)
        };
        assert_eq!(kept(false), kept(true));
        assert!(!waits("help_button") && !waits("signals"), "only what nobody has approved");
        assert_eq!((autosave_copies(), copies), (5, 5), "as many savegames as before");
        PLAIN.set(false);
    }

    /// Another preset changes nothing that belongs to the screen, but Vanilla brings its own land behind the menu, and its ground.
    #[test]
    fn the_screen_is_no_matter_of_presets() {
        let menu = find("menu_match").unwrap();
        let fine = find("hd_graphics").unwrap();
        assert_eq!([place(menu, 0), place(menu, 2), place(fine, 0)], ["vanilla_menu_match", "menu_match", "hd_graphics"]);
        // (and the ground as the maps have it)
        let ground = find("ground_set").unwrap();
        assert_eq!([place(ground, 0), place(ground, 1), place(ground, 2)], ["vanilla_ground_set", "ground_set", "ground_set"]);
        let after = |old: &Active, base: usize| -> Vec<String> { kept_for(old, &Preset::builtin(base)).into_iter().map(|(k, v)| format!("{k}={v}")).collect() };
        // nobody has chosen anything: only what Vanilla would switch off is kept, but not what is behind the menu
        let new = Active::new(Preset::builtin(2));
        let kept = after(&new, 0);
        assert!(kept.contains(&"hd_graphics=full".to_string()) && !kept.iter().any(|k| k.contains("menu")), "{kept:?}");
        assert!(after(&Active::new(Preset::builtin(0)), 2).iter().any(|k| k == "hd_graphics=off"));
        // a preset of before that says what is behind the menu: it stays with the player, also on the way through Vanilla
        let mut old = Preset::own("Mine", 2);
        old.set(menu, 2);
        let old = Active { look: old.clone(), ..Active::new(old) };
        assert!([0, 1, 2].iter().all(|base| after(&old, *base).contains(&"menu_match=moving".to_string())));
        assert!(after(&old, 2).len() == 1);
        for o in personal() {
            for v in o.presets {
                assert_eq!(read(o, &written(o, v)), Some(v), "{}", o.key);
            }
            assert!(o.scope == Scope::Local, "{}", o.key);
        }
    }

    #[test]
    fn a_match_can_begin_with_other_pictures() {
        let ask = |a: &Active, key: &str| switched(a, find(key).unwrap()).unwrap_or_else(|| chosen(a, find(key).unwrap()));
        let mut a = Active::new(Preset::builtin(0));
        a.lend(Some((Pictures::Lands, Shown::Game(2))));
        assert_eq!([ask(&a, "look_ground"), ask(&a, "look_romans"), ask(&a, "look_tribes")], [2, 0, 0]);
        // the next match begins straight after this one, and with pictures of its own
        a.lend(Some((Pictures::Lands, Shown::Game(1))));
        assert_eq!(ask(&a, "look_ground"), 1);
        a.lend(None);
        assert_eq!(ask(&a, "look_ground"), 0, "as it was");
        // and what was chosen for one match only ends with it
        a.shown[Pictures::Lands as usize] = Some(Shown::Game(3));
        a.lend(None);
        assert_eq!(ask(&a, "look_ground"), 0);
    }

    /// A mixture for one match is shown like one that is kept, and the next match begins with what was kept.
    #[test]
    fn a_mixture_for_one_match() {
        let ask = |a: &Active, key: &str| switched(a, find(key).unwrap()).unwrap_or_else(|| chosen(a, find(key).unwrap()));
        let stage = Stage { kind: Pictures::Lands, game: Game::S3, there: &[1] };
        let mut own = Preset::own("Mine", 2);
        own.set(find("look_goods_s3").unwrap(), 1);
        let mut a = Active::new(own.clone());
        let lands = |a: &Active| ["look_goods_s3", "look_ground_s3", "look_nature_s3"].map(|key| ask(a, key));
        a.mix(&[("look_goods_s3", 0), ("look_ground_s3", 1)]);
        assert_eq!((lands(&a), stage.now(&a)), ([0, 1, 0], Shown::Others));
        assert!(a.look == own && a.preset == own, "nothing is kept");
        // a whole game in between, and back to the mixture of this match
        a.shown[0] = Some(Shown::Game(1));
        assert_eq!(lands(&a), [1, 1, 1]);
        assert_eq!(stage.round(a.own()), [Shown::Originals, Shown::Game(1), Shown::Others]);
        a.shown[0] = Some(Shown::Others);
        assert_eq!(lands(&a), [0, 1, 0]);
        a.lend(None);
        assert_eq!(lands(&a), [1, 0, 0]);
        // nothing but originals is no mixture
        a.mix(&[("look_goods_s3", 0)]);
        assert_eq!((lands(&a), stage.now(&a)), ([0, 0, 0], Shown::Originals));
        // the HD graphics have a sharpness beside them; whoever then chooses others in the settings sees those
        a.mix(&[("hd_graphics", 0), ("hd_ground", 1), ("sharpen", 3)]);
        assert_eq!(["hd_graphics", "hd_ground", "sharpen"].map(|key| ask(&a, key)), [0, 1, 3]);
        a.take_look(a.look.clone(), "hd_ground");
        assert_eq!(["hd_graphics", "hd_ground", "sharpen"].map(|key| ask(&a, key)), ["hd_graphics", "hd_ground", "sharpen"].map(|key| own.value(find(key).unwrap())));
        assert_eq!(peoples_beside("look_goods").collect::<Vec<_>>(), ["look_romans", "look_vikings", "look_japanese", "look_nubians"]);
    }

    #[test]
    fn one_key_for_other_pictures() {
        let ask = |a: &Active, key: &str| switched(a, find(key).unwrap()).unwrap_or_else(|| chosen(a, find(key).unwrap()));
        let press = |a: &mut Active, kind: Pictures| {
            let game = match kind {
                Pictures::Lands => Game::S3,
                Pictures::Solid => Game::S1,
                _ => Game::S4,
            };
            a.shown[kind as usize] = Some(Stage { kind, game, there: &[1] }.next(a));
        };
        let new = Active::new;
        // nothing chosen: everything from the other game, and back
        let mut a = new(Preset::builtin(1));
        press(&mut a, Pictures::Lands);
        assert!(lands(Game::S3).iter().all(|key| ask(&a, key) == 1) && PEOPLES.iter().all(|key| ask(&a, key) == 0));
        assert_eq!([ask(&a, "hd_graphics"), ask(&a, "look_tribes")], [2, 0], "only what was asked for");
        press(&mut a, Pictures::Lands);
        assert!(Pictures::Lands.keys().all(|key| ask(&a, key) == 0));
        // the player's own mixture comes back
        let mut own = Preset::own("Mine", 2);
        own.set(find("look_settlers_s3").unwrap(), 1);
        let mut a = new(own);
        for expected in [[0, 0], [1, 1], [1, 0], [0, 0]] {
            press(&mut a, Pictures::Lands);
            assert_eq!([ask(&a, "look_settlers_s3"), ask(&a, "look_buildings_s3")], expected);
        }
        // so do small HD pictures without ground
        a.look.set(find("hd_graphics").unwrap(), 1);
        a.look.set(find("hd_ground").unwrap(), 0);
        press(&mut a, Pictures::Fine);
        assert_eq!([ask(&a, "hd_graphics"), ask(&a, "hd_ground")], [0, 0]);
        press(&mut a, Pictures::Fine);
        assert_eq!([ask(&a, "hd_graphics"), ask(&a, "hd_ground")], [1, 0]);
        // whoever plays in 3D sees the flat land with it, and the other pictures stay as they are
        a.look.set(find("view_3d").unwrap(), 1);
        for expected in [0, 1, 0, 1] {
            press(&mut a, Pictures::Solid);
            assert_eq!([ask(&a, "view_3d"), ask(&a, "hd_graphics")], [expected, 1]);
        }
        // the settings show that it is flat now: whoever switches it on there has it, although it was theirs all along
        a.shown[Pictures::Solid as usize] = Some(Shown::Originals);
        a.shown[Pictures::Fine as usize] = Some(Shown::Originals);
        assert_eq!([ask(&a, "view_3d"), ask(&a, "hd_graphics")], [0, 0]);
        a.take_look(a.look.clone(), "view_3d");
        assert_eq!([ask(&a, "view_3d"), ask(&a, "hd_graphics")], [1, 0], "only what was asked for");
        a.shown = Default::default();
        // campaigns have the rules of another preset, but this is no rule
        a.campaign = Some(VANILLA);
        assert_eq!(ask(&a, "hd_graphics"), 1);
        a.shown = Default::default();
        assert_eq!(["hd_graphics", "look_settlers_s3", "look_buildings_s3"].map(|key| ask(&a, key)), [1, 1, 0], "what the player wants on this screen stays");
        press(&mut a, Pictures::Lands);
        assert_eq!([ask(&a, "look_settlers_s3"), ask(&a, "look_buildings_s3")], [0, 0]);
        // every option is one of the table, and only a matter of this screen
        for kind in PICTURES {
            for key in kind.keys() {
                let o = find(key).unwrap_or_else(|| panic!("{key}"));
                let all = kind.all(key);
                assert!(o.scope == Scope::Local && o.clean(all) == all, "{key}");
                assert_eq!(all == 0, PEOPLES.contains(&key), "{key}");
            }
        }
    }

    /// Settlers II with the pictures of IV and III, which are both there.
    #[test]
    fn round_through_the_games() {
        let stage = Stage { kind: Pictures::Lands, game: Game::S2, there: &[1, 2] };
        let ask = |a: &Active, key: &str| switched(a, find(key).unwrap()).unwrap_or_else(|| chosen(a, find(key).unwrap()));
        let walk = |changes: &[(&str, i32)], steps: usize| -> Vec<[i32; 3]> {
            let mut preset = Preset::own("Mine", 2);
            changes.iter().for_each(|(key, v)| preset.set(find(key).unwrap(), *v));
            let mut a = Active::new(preset);
            let step = |_| {
                a.shown[0] = Some(stage.next(&a));
                ["look_buildings", "look_ground", "look_nubians"].map(|key| ask(&a, key))
            };
            (0..steps).map(step).collect()
        };
        assert_eq!(walk(&[], 4), [[1, 1, 0], [2, 2, 0], [0, 0, 0], [1, 1, 0]]);
        // whoever a people looks like stays that in all but the originals
        let mine = [("look_nubians", 7)];
        assert_eq!(walk(&mine, 5), [[0, 0, 0], [1, 1, 7], [2, 2, 7], [0, 0, 7], [0, 0, 0]]);
        // a whole game that is chosen comes only once
        let three = lands(Game::S2).map(|key| (key, 2));
        assert_eq!(walk(&three, 4), [[0, 0, 0], [1, 1, 0], [2, 2, 0], [0, 0, 0]]);
        // what cannot be shown here is no step: Settlers II, or somebody of Settlers I
        assert_eq!(walk(&[("look_ground", 3), ("look_first", 1)], 3), [[1, 1, 0], [2, 2, 0], [0, 0, 0]]);
    }

    /// What somebody chose for Settlers II is not seen in Settlers I: neither in a match after one of II
    /// nor with the key for other pictures there. What that key shows is seen everywhere.
    #[test]
    fn each_game_has_its_own_pictures() {
        let ask = |a: &Active, game: Game| lands(game).map(|key| switched(a, find(key).unwrap()).unwrap_or_else(|| chosen(a, find(key).unwrap())));
        let mut preset = Preset::own("Mine", 2);
        lands(Game::S2).iter().for_each(|key| preset.set(find(key).unwrap(), 2));
        let mut a = Active::new(preset);
        let others = [Game::S1, Game::S3, Game::Widelands];
        for lent in [None, Some((Pictures::Lands, Shown::Game(1))), None] {
            // (a match of II, and one of I after it)
            a.lend(lent);
            let expected = if lent.is_some() { [1; 5] } else { [0; 5] };
            assert!(others.iter().all(|g| ask(&a, *g) == expected), "{lent:?}");
            assert_eq!(ask(&a, Game::S2), if lent.is_some() { [1; 5] } else { [2; 5] });
        }
        let walk = |a: &mut Active, game: Game| {
            let step = |_| {
                a.shown[0] = Some(Stage { kind: Pictures::Lands, game, there: &[1, 2] }.next(a));
                ask(a, game)
            };
            (0..3).map(step).collect::<Vec<_>>()
        };
        assert_eq!(walk(&mut a, Game::S1), [[1; 5], [2; 5], [0; 5]]);
        a.shown = Default::default();
        assert_eq!(walk(&mut a, Game::S2), [[0; 5], [1; 5], [2; 5]]);
    }

    /// Widelands begins with Settlers II, which is most like it.
    #[test]
    fn widelands_goes_through_all_three() {
        let stage = Stage { kind: Pictures::Lands, game: Game::Widelands, there: &[3, 2, 1] };
        let mut preset = Preset::own("Mine", 2);
        // (somebody of Settlers II plays no part here)
        preset.set(find("look_nubians").unwrap(), 7);
        let walk = |preset: &Preset| -> Vec<Shown> {
            let mut a = Active::new(preset.clone());
            (0..5).map(|_| *a.shown[0].insert(stage.next(&a))).collect()
        };
        let [two, three, four] = [3, 2, 1].map(Shown::Game);
        assert_eq!(walk(&preset), [two, three, four, Shown::Originals, two]);
        preset.set(find("look_frisians").unwrap(), 11);
        assert_eq!(walk(&preset), [Shown::Originals, two, three, four, Shown::Others]);
    }

    /// A mission has the rules of the campaigns' preset, and everything else as its player wants it: in
    /// each preset, and with everything changed.
    #[test]
    fn a_mission_looks_as_its_player_wants() {
        let other = |o: &Opt, v: i32| [o.step(v, 1), o.step(v, -1)].into_iter().find(|n| *n != v).unwrap_or(v);
        for base in 0..3 {
            let mut own = Preset::own("Mine", base);
            OPTIONS.iter().filter(|o| o.in_presets()).for_each(|o| own.set(o, other(o, o.presets[base])));
            for mine in [Preset::builtin(base), own] {
                for campaigns in 0..3 {
                    let mut a = Active::new(mine.clone());
                    a.campaign = Some(campaigns);
                    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
                        let expected = if o.scope == Scope::Rule { o.presets[campaigns] } else { mine.value(o) };
                        // (its time is always there, see `the_time_stays`)
                        let expected = if o.key == "clock" && base == RECOMMENDED { expected.max(1) } else { expected };
                        assert_eq!(chosen(&a, o), expected, "{} of preset {base}, campaigns {campaigns}", o.key);
                    }
                }
            }
        }
    }

    /// The panel of a mission is the one its player has everywhere, whatever rules the campaigns have.
    #[test]
    fn a_mission_has_its_players_panel() {
        let panel = find("modern_panel").unwrap();
        for (base, there) in (0..3).flat_map(|base| [(base, 0), (base, 1)]) {
            let mut own = Preset::own("Mine", base);
            own.set(panel, there);
            let mut a = Active::new(own);
            for campaigns in [None, Some(0), Some(1), Some(2)] {
                a.campaign = campaigns;
                assert_eq!(chosen(&a, panel), there, "preset {base}, campaigns {campaigns:?}");
            }
        }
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
