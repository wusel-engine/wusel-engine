//! UI text of the Warpzone layer's own screens, added to the engine's
//! catalogs (`Platform::catalogs`).

pub const CATALOGS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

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

    /// Every language has the same keys, none of them also the engine's, and
    /// every catalog parses.
    #[test]
    fn catalogs() {
        let en = keys(CATALOGS[0].1);
        let engine = keys(wusel_engine::tr::CATALOGS[0].1);
        assert!(en.is_disjoint(&engine), "{:?}", en.intersection(&engine).collect::<Vec<_>>());
        for (lang, ftl) in CATALOGS {
            assert_eq!(keys(ftl), en, "{lang}");
            let mut c = wusel_engine::tr::Catalogs::new(lang);
            c.add(lang, ftl).unwrap();
        }
    }
}
