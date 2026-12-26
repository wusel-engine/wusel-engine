//! The engine's own UI text in seven languages (en, de, fr, es, zh-Hans, ru, pl),
//! as Fluent catalogs in `crates/wusel-engine/i18n/<lang>.ftl` (embedded); a
//! platform adds its own (`Platform::catalogs`).
//! The game's own text (buildings, goods, missions, the original menus) keeps
//! coming from the player's install (`settings::load_texts`).
//!
//! The language follows the game's text language (options screen, launcher,
//! system), mapped to the nearest of the seven; `WUSEL_UI_LANG` overrides it.

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use std::collections::BTreeMap;
use std::sync::RwLock;

/// A value for a placeholder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg<'a> {
    Text(&'a str),
    Number(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(v: &'a str) -> Self {
        Arg::Text(v)
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(v: &'a String) -> Self {
        Arg::Text(v)
    }
}

macro_rules! number_args {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            fn from(v: $t) -> Self {
                Arg::Number(v as f64)
            }
        }
    )*};
}
number_args!(i32, i64, u8, u16, u32, u64, usize, f64);

/// Fluent bundles per language, the active language and English as the
/// fallback.
pub struct Catalogs {
    bundles: BTreeMap<String, FluentBundle<FluentResource>>,
    active: String,
}

#[cfg(test)]
thread_local! {
    /// The language of this thread instead of the one of the settings.
    pub static SPOKEN: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

impl Catalogs {
    pub fn new(active: &str) -> Catalogs {
        Catalogs { bundles: BTreeMap::new(), active: active.to_string() }
    }

    /// Add a catalog's messages to `lang` (later ones do not replace earlier ones).
    pub fn add(&mut self, lang: &str, ftl: &str) -> Result<(), String> {
        let res = FluentResource::try_new(ftl.to_string()).map_err(|(_, e)| format!("{lang}: {e:?}"))?;
        let b = self.bundles.entry(lang.to_string()).or_insert_with(|| {
            let id = lang.parse().unwrap_or_default();
            let mut b = FluentBundle::new_concurrent(vec![id]);
            // no Unicode isolation marks around placeholders: our fonts
            // would draw them
            b.set_use_isolating(false);
            b
        });
        b.add_resource(res).map_err(|e| format!("{lang}: {e:?}"))
    }

    pub fn set_language(&mut self, lang: &str) {
        self.active = lang.to_string();
    }

    pub fn has(&self, id: &str) -> bool {
        [self.active.as_str(), "en"].iter().filter_map(|l| self.bundles.get(*l)).any(|b| b.has_message(id))
    }

    fn lookup(&self, lang: &str, id: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        let b = self.bundles.get(lang)?;
        let pattern = b.get_message(id)?.value()?;
        let mut errors = Vec::new();
        let text = b.format_pattern(pattern, args, &mut errors).into_owned();
        if !errors.is_empty() {
            log::warn!("{lang}: {id}: {errors:?}");
        }
        Some(text)
    }

    fn render(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        #[cfg(test)]
        if let Some(text) = SPOKEN.get().and_then(|lang| self.lookup(lang, id, args)) {
            return text;
        }
        self.lookup(&self.active, id, args).or_else(|| self.lookup("en", id, args)).unwrap_or_else(|| id.to_string())
    }

    pub fn text(&self, id: &str) -> String {
        self.render(id, None)
    }

    pub fn format(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        let mut a = FluentArgs::new();
        for (k, v) in args {
            match v {
                Arg::Text(t) => a.set(*k, FluentValue::from(t.to_string())),
                Arg::Number(n) => a.set(*k, FluentValue::from(*n)),
            }
        }
        self.render(id, Some(&a))
    }
}

fn shared() -> &'static RwLock<Catalogs> {
    static SHARED: std::sync::OnceLock<RwLock<Catalogs>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| RwLock::new(Catalogs::new("en")))
}

/// The catalogs we ship (every file has the same keys: `tests::same_keys`).
pub const CATALOGS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

/// The UI language for a text language number.
pub fn tag_for(language: u32) -> &'static str {
    match language {
        1 => "de",
        2 => "fr",
        3 => "es",
        5 => "pl",
        7 => "zh-Hans",
        16 => "ru",
        _ => "en",
    }
}

fn ensure_loaded() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut c = shared().write().unwrap_or_else(|e| e.into_inner());
        use wusel_menu::words;
        let pages = [("en", words::ENGLISH), ("de", words::GERMAN)].into_iter().chain(words::OTHERS);
        let pages = pages.chain(wusel_mapgen::TEXTS).chain(wusel_input::TEXTS);
        for (lang, ftl) in CATALOGS.into_iter().chain(pages).chain(crate::platform::get().catalogs()) {
            if let Err(e) = c.add(lang, ftl) {
                log::warn!("i18n {e}");
            }
        }
        drop(c);
        sync_language();
    });
}

/// Take the language from the settings again (after the options screen).
pub fn sync_language() {
    let tag = std::env::var("WUSEL_UI_LANG")
        .ok()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| tag_for(crate::settings::language().0).to_string());
    // (Widelands brings its own translations)
    wusel_match::files::speak(&tag);
    shared().write().unwrap_or_else(|e| e.into_inner()).set_language(&tag);
}

/// The current UI language tag.
pub fn language() -> String {
    ensure_loaded();
    shared().read().unwrap_or_else(|e| e.into_inner()).active.clone()
}

/// There is such a text.
pub fn has(key: &str) -> bool {
    ensure_loaded();
    shared().read().unwrap_or_else(|e| e.into_inner()).has(key)
}

/// The text of `key` in the current language.
pub fn text(key: &str) -> String {
    ensure_loaded();
    shared().read().unwrap_or_else(|e| e.into_inner()).text(key)
}

/// The text of `key` with its placeholders filled in.
pub fn format(key: &str, args: &[(&str, Arg<'_>)]) -> String {
    ensure_loaded();
    shared().read().unwrap_or_else(|e| e.into_inner()).format(key, args)
}

/// `tr!("key")` or `tr!("key", name = value, …)` (main.rs declares this
/// module first, with `#[macro_use]`, so every module has it).
#[macro_export]
macro_rules! tr {
    ($key:expr) => {
        $crate::tr::text($key)
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::tr::format($key, &[$((stringify!($name), $crate::tr::Arg::from($value))),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(ftl: &str) -> BTreeSet<String> {
        ftl.lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()))
            .filter_map(|l| l.split_once(" =").map(|(k, _)| k.trim().to_string()))
            .collect()
    }

    #[test]
    fn same_keys() {
        let en = keys(CATALOGS[0].1);
        assert!(en.len() > 50);
        for (lang, ftl) in &CATALOGS[1..] {
            let k = keys(ftl);
            let missing: Vec<_> = en.difference(&k).collect();
            let extra: Vec<_> = k.difference(&en).collect();
            assert!(missing.is_empty() && extra.is_empty(), "{lang}: missing {missing:?}, extra {extra:?}");
        }
    }

    /// Every character of every catalog has a glyph (Liberation Sans or the
    /// Noto Sans SC subset).
    #[test]
    fn fonts_cover_catalogs() {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).unwrap();
        let latin = load(include_bytes!("../../../assets/fonts/LiberationSans-Regular.ttf"));
        let cjk = load(include_bytes!("../../../assets/fonts/NotoSansSC-Subset.otf"));
        for (lang, ftl) in CATALOGS {
            let missing: BTreeSet<char> = ftl
                .lines()
                .filter(|l| !l.starts_with('#'))
                .flat_map(|l| l.chars())
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .filter(|&c| latin.lookup_glyph_index(c) == 0 && cjk.lookup_glyph_index(c) == 0)
                .collect();
            assert!(missing.is_empty(), "{lang}: no glyph for {missing:?}");
        }
    }

    #[test]
    fn catalogs_parse_and_format() {
        for (lang, ftl) in CATALOGS {
            let mut c = Catalogs::new(lang);
            c.add(lang, ftl).unwrap_or_else(|e| panic!("{lang}: {e}"));
            for k in keys(CATALOGS[0].1) {
                assert!(c.has(&k), "{lang} lacks {k}");
            }
        }
        let mut de = Catalogs::new("de");
        de.add("de", CATALOGS[1].1).unwrap();
        assert_eq!(de.text("menu-back"), "Zurück");
    }
}
