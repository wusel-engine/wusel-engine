// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script says. It goes to everybody in all its languages, with what belongs into its
//! gaps, and every screen shows its own: a script never knows which language somebody reads.

use super::words;
use crate::words::LANGUAGES;
use serde::{Deserialize, Serialize};

/// What stands in a gap `{name}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptGap")]
pub enum Gap {
    Number(i64),
    /// (as it is written)
    Part(f64),
    /// In languages, like [`Say::text`].
    Text(Vec<(String, String)>),
    Player(u8),
    /// These players together.
    Team(Vec<u8>),
    /// A good, a building, somebody: a word of [`words`].
    Thing(String),
}

/// A text of a script.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename = "ScriptSay")]
pub struct Say {
    /// By language, as the script has them; a plain text has no language. Several forms: the
    /// kind of number they belong to (`one`, `other`).
    pub text: Vec<(String, Vec<(String, String)>)>,
    pub gaps: Vec<(String, Gap)>,
}

/// Which form a number wants in a language.
fn form(language: &str, n: i64) -> &'static str {
    let n = n.unsigned_abs();
    match language.split(['-', '_']).next().unwrap_or("") {
        "zh" | "ja" | "ko" => "other",
        "fr" if n < 2 => "one",
        // 1 plik, 22 pliki, but 21 plików
        "pl" => match (n, n % 10, n % 100) {
            (1, ..) => "one",
            (_, 2..=4, tens) if !(12..=14).contains(&tens) => "few",
            _ => "many",
        },
        "ru" | "uk" => match (n % 10, n % 100) {
            (1, tens) if tens != 11 => "one",
            (2..=4, tens) if !(12..=14).contains(&tens) => "few",
            _ => "many",
        },
        _ if n == 1 => "one",
        _ => "other",
    }
}

/// The best one for a reader: the same language, English, the first.
pub(super) fn pick<'a, T>(all: &'a [(String, T)], language: &str) -> Option<&'a (String, T)> {
    let short = |l: &str| l.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let find = |wanted: &str| all.iter().find(|x| x.0.eq_ignore_ascii_case(wanted)).or_else(|| all.iter().find(|x| short(&x.0) == short(wanted)));
    find(language).or_else(|| find(LANGUAGES[0])).or(all.first())
}

impl Say {
    pub fn plain(text: &str) -> Say {
        Say { text: vec![(String::new(), vec![(String::new(), text.to_owned())])], gaps: Vec::new() }
    }

    /// For a reader. `name`: what players are called.
    pub fn read(&self, language: &str, name: &dyn Fn(u8) -> String) -> String {
        let Some((language, forms)) = pick(&self.text, language) else { return String::new() };
        let number = self.gaps.iter().find_map(|(_, g)| if let Gap::Number(n) = g { Some(*n) } else { None });
        let wanted = form(language, number.unwrap_or(2));
        let text = forms.iter().find(|f| f.0 == wanted).or_else(|| forms.iter().find(|f| f.0 == "other")).or(forms.first());
        let mut out = String::new();
        let mut rest = text.map_or("", |t| &t.1);
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            let gap = after.split_once('}').and_then(|(key, rest)| Some((&self.gaps.iter().find(|g| g.0 == key)?.1, rest)));
            rest = match gap {
                Some((gap, rest)) => {
                    out.push_str(&gap.read(language, name));
                    rest
                }
                None => {
                    out.push('{');
                    after
                }
            };
        }
        out + rest
    }
}

impl Gap {
    fn read(&self, language: &str, name: &dyn Fn(u8) -> String) -> String {
        match self {
            Gap::Number(n) => n.to_string(),
            Gap::Part(n) => wusel_lua::written(&(*n).into()),
            Gap::Text(all) => pick(all, language).map_or(String::new(), |t| t.1.clone()),
            Gap::Player(p) => name(*p),
            Gap::Team(all) => all.iter().map(|&p| name(p)).collect::<Vec<_>>().join(", "),
            Gap::Thing(word) => words::say(word, language),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &[(&str, &[(&str, &str)])], gaps: &[(&str, Gap)]) -> Say {
        let own = |s: &str| s.to_owned();
        Say {
            text: text.iter().map(|(l, f)| (own(l), f.iter().map(|(k, t)| (own(k), own(t))).collect())).collect(),
            gaps: gaps.iter().map(|(k, g)| (own(k), g.clone())).collect(),
        }
    }

    #[test]
    fn everybody_reads_their_own_language() {
        let name = |p: u8| format!("P{p}");
        let s = say(
            &[("de", &[("", "{who} hat {n} {what}")]), ("en", &[("", "{who} has {n} {what} {x}")])],
            &[("who", Gap::Team(vec![1, 3])), ("n", Gap::Number(5)), ("what", Gap::Thing("board".into()))],
        );
        assert_eq!(s.read("de-AT", &name), "P1, P3 hat 5 Bretter");
        assert_eq!(s.read("fr", &name), "P1, P3 has 5 Boards {x}");
        assert_eq!(Say::plain("{ok").read("ru", &name), "{ok");
        assert_eq!(Say::default().read("ru", &name), "");
    }

    #[test]
    fn numbers_choose_the_form() {
        let name = |_: u8| String::new();
        let waves = |l: &str, n| {
            let s = say(
                &[("en", &[("one", "{n} wave"), ("other", "{n} waves")]), ("ru", &[("one", "{n} волна"), ("few", "{n} волны"), ("many", "{n} волн")]), ("pl", &[("one", "{n} fala"), ("few", "{n} fale"), ("many", "{n} fal")])],
                &[("n", Gap::Number(n))],
            );
            s.read(l, &name)
        };
        assert_eq!([waves("en", 1), waves("en", 0), waves("de", 21)], ["1 wave", "0 waves", "21 waves"]);
        assert_eq!([waves("ru", 21), waves("ru", 3), waves("ru", 12)], ["21 волна", "3 волны", "12 волн"]);
        // (unlike in Russian, 21 is no "one")
        let polish = [1, 2, 5, 12, 21, 22, 112].map(|n| waves("pl", n));
        assert_eq!(polish, ["1 fala", "2 fale", "5 fal", "12 fal", "21 fal", "22 fale", "112 fal"]);
    }
}
