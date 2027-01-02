// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody types into the line of the chat to have it done: `/help`, or the same with `!` as in
//! the original. None of it is ever sent as a line: what changes the match is an [`Order`](crate::Order)
//! of whoever types it, and all else happens on their own screen.

/// One of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Typed {
    Help,
    /// Give up: everything falls, and who is left stands still.
    Lose,
    /// Nothing of oneself is left.
    Delete,
    /// Show the allies the place under the pointer.
    Ping,
    /// A line for one of the others alone: [`whispered`].
    Whisper,
    /// Ask the others whether they want to play with cheats from now on.
    Cheats,
    Win,
    /// So many seconds on, or back.
    Skip(i32),
    /// To this second of the match.
    SkipTo(u32),
    /// So many times as fast as usual.
    Speed(f32),
    /// The whole map.
    Sight(bool),
    /// Computer players: away with them, or whether they do something.
    Kill(Whom),
    Computers(Whom, bool),
    /// They attack whoever types it.
    AttackMe,
    /// It begins with `/`, and nobody knows it, or not like this.
    Unknown,
}

/// Which computer players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whom {
    One(u8),
    All,
}

impl Whom {
    fn read(word: Option<&str>) -> Option<Whom> {
        match word? {
            "ais" | "ai" | "all" => Some(Whom::All),
            n => n.parse().ok().filter(|n| *n > 0).map(Whom::One),
        }
    }
}

/// `5m`, `90s`, `1h`, or only a number: minutes.
fn seconds(word: &str) -> Option<i32> {
    let (number, times) = match word.chars().last()? {
        's' => (&word[..word.len() - 1], 1),
        'm' => (&word[..word.len() - 1], 60),
        'h' => (&word[..word.len() - 1], 3600),
        _ => (word, 60),
    };
    let n: i32 = number.parse().ok()?;
    n.checked_mul(times).filter(|s| s.abs() <= 24 * 3600)
}

fn switch(word: Option<&str>) -> Option<bool> {
    match word {
        None | Some("1" | "on") => Some(true),
        Some("0" | "off") => Some(false),
        _ => None,
    }
}

impl Typed {
    /// `None`: it is a line for the others, or (with `!`) perhaps for the script of the map.
    pub fn read(line: &str) -> Option<Typed> {
        let line = line.trim();
        let slash = line.starts_with('/');
        let mut words = line.strip_prefix(['/', '!'])?.split_whitespace();
        let first = words.next().unwrap_or_default().to_lowercase();
        let rest: Vec<String> = words.map(str::to_lowercase).collect();
        let arg = rest.first().map(String::as_str);
        let found = match (first.as_str(), rest.len()) {
            ("help" | "?", 0) => Some(Typed::Help),
            ("ff" | "lose" | "surrender", 0) => Some(Typed::Lose),
            ("delete", 0) => Some(Typed::Delete),
            ("p" | "ping", 0) => Some(Typed::Ping),
            (word, _) if WHISPER.contains(&word) => Some(Typed::Whisper),
            ("cheats", 0) => Some(Typed::Cheats),
            ("win", 0) => Some(Typed::Win),
            ("skip", 1) => arg.and_then(seconds).map(Typed::Skip),
            ("skipto", 1) => arg.and_then(seconds).and_then(|s| u32::try_from(s).ok()).map(Typed::SkipTo),
            ("gs", 1) => arg.and_then(|n| n.replace(',', ".").parse().ok()).filter(|n: &f32| n.is_finite() && *n > 0.0).map(Typed::Speed),
            ("sm", 0 | 1) => switch(arg).map(Typed::Sight),
            ("kill", 1) => Whom::read(arg).map(Typed::Kill),
            ("aioff", 0 | 1) => Whom::read(arg.or(Some("all"))).map(|w| Typed::Computers(w, false)),
            ("aion", 0 | 1) => Whom::read(arg.or(Some("all"))).map(|w| Typed::Computers(w, true)),
            ("attack", 1) if arg == Some("me") => Some(Typed::AttackMe),
            _ => None,
        };
        // (what begins with "/" never goes to others: a slip of the finger would tell them)
        found.or(slash.then_some(Typed::Unknown))
    }

    /// It stands among the cheats.
    pub fn is_cheat(&self) -> bool {
        !matches!(self, Typed::Help | Typed::Lose | Typed::Delete | Typed::Ping | Typed::Whisper | Typed::Cheats | Typed::Unknown)
    }

    /// It does something in the match that only whoever has switched the cheats on can do. (To go on
    /// faster, or back, is not cheating by itself: that somebody plays on from there is.)
    pub fn needs_cheats(&self) -> bool {
        self.is_cheat() && !matches!(self, Typed::Skip(_) | Typed::SkipTo(_) | Typed::Speed(_))
    }
}

/// What begins a line for one alone.
const WHISPER: [&str; 2] = ["w", "whisper"];

/// `/w Name and the line`: all that stands after the word. `None`: it is no such line.
pub fn whispered(line: &str) -> Option<&str> {
    let line = line.trim().strip_prefix(['/', '!'])?.trim_start();
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    WHISPER.iter().any(|w| word.eq_ignore_ascii_case(w)).then(|| rest.trim())
}

/// Why a whispered line is for nobody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoHearer {
    /// Nobody here is called like this.
    Unknown(String),
    /// It could be one of several.
    Several(String),
    /// Nobody is named, or nothing is said to them.
    Empty,
}

/// Whom a [`whispered`] line is for, and the line itself. A name may have spaces, the longest one that fits counts; it
/// may stand between quotation marks; and its beginning is enough if only one of them begins like that.
pub fn addressed<'a>(rest: &'a str, people: &[(u8, String)]) -> Result<(u8, &'a str), NoHearer> {
    let quoted = rest.strip_prefix('"').and_then(|r| r.split_once('"'));
    let first = || rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let fits: Vec<(u8, usize, &str)> = match quoted {
        Some((name, line)) => people.iter().filter(|(_, n)| begins(name.trim(), n) == Some("")).map(|(p, _)| (*p, 0, line)).collect(),
        None => {
            let after = |n: &str| begins(rest, n).filter(|left| left.is_empty() || left.starts_with(char::is_whitespace));
            people.iter().filter(|(_, n)| !n.trim().is_empty()).filter_map(|(p, n)| Some((*p, n.trim().chars().count(), after(n)?))).collect()
        }
    };
    let longest = fits.iter().map(|f| f.1).max();
    let mut found: Vec<(u8, &str)> = fits.iter().filter(|f| Some(f.1) == longest).map(|f| (f.0, f.2)).collect();
    let (word, line) = quoted.unwrap_or_else(first);
    let word = word.trim();
    if word.is_empty() {
        return Err(NoHearer::Empty);
    }
    if found.is_empty() {
        found = people.iter().filter(|(_, n)| begins(n.trim(), word).is_some()).map(|(p, _)| (*p, line)).collect();
    }
    match found[..] {
        [] => Err(NoHearer::Unknown(word.to_owned())),
        [(_, line)] if line.trim().is_empty() => Err(NoHearer::Empty),
        [(player, line)] => Ok((player, line.trim())),
        _ => Err(NoHearer::Several(word.to_owned())),
    }
}

/// What is left of a line that begins with this, however the letters are written.
fn begins<'a>(line: &'a str, with: &str) -> Option<&'a str> {
    let mut left = line.chars();
    for c in with.trim().chars() {
        let d = left.next()?;
        if c != d && !c.to_lowercase().eq(d.to_lowercase()) {
            return None;
        }
    }
    Some(left.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A secret must reach the one who was meant, or nobody at all.
    #[test]
    fn a_whisper_is_for_one() {
        let people: Vec<(u8, String)> = [(2, "Clara"), (3, "Clara Lena"), (4, "Ben the Great"), (5, "Женя"), (6, "Bernd"), (7, "Twin"), (8, "Twin")].map(|(p, n)| (p, n.to_owned())).into();
        fn told<'a>(line: &'a str, people: &[(u8, String)]) -> Result<(u8, &'a str), NoHearer> {
            addressed(whispered(line).unwrap(), people)
        }
        let to = |line: &'static str| told(line, &people);
        assert_eq!(to("/w Clara come north"), Ok((2, "come north")));
        assert_eq!(to("/w clara lena  come north"), Ok((3, "come north")), "a name with a space");
        assert_eq!(to("!whisper \"Clara\" Lena lies"), Ok((2, "Lena lies")));
        assert_eq!(to("/W Ben now"), Ok((4, "now")), "its beginning is enough");
        assert_eq!(to("/w ben the great now"), Ok((4, "now")));
        assert_eq!(to("/w ЖЕНЯ да"), Ok((5, "да")));
        assert_eq!(to("/w Be now"), Err(NoHearer::Several("Be".into())));
        assert_eq!(to("/w Twin now"), Err(NoHearer::Several("Twin".into())));
        assert_eq!(to("/w Clarabel now"), Err(NoHearer::Unknown("Clarabel".into())), "Clara is somebody else");
        for nothing in ["/w", "/w  ", "/w Clara", "/w \"Clara\" ", "/w \"\" now"] {
            assert_eq!(to(nothing), Err(NoHearer::Empty), "{nothing}");
        }
        for other in ["w Clara come", "/win", "/who Clara", "hello /w Clara"] {
            assert_eq!(whispered(other), None, "{other}");
        }
        assert_eq!(Typed::read("/w Clara come north"), Some(Typed::Whisper));
    }

    #[test]
    fn both_signs_mean_the_same() {
        let all = [
            ("help", Typed::Help),
            ("ff", Typed::Lose),
            ("lose", Typed::Lose),
            ("surrender", Typed::Lose),
            ("delete", Typed::Delete),
            ("p", Typed::Ping),
            ("ping", Typed::Ping),
            ("cheats", Typed::Cheats),
            ("win", Typed::Win),
            ("skip 5m", Typed::Skip(300)),
            ("skip -5m", Typed::Skip(-300)),
            ("skip 90s", Typed::Skip(90)),
            ("skipto 45", Typed::SkipTo(2700)),
            ("gs 0,5", Typed::Speed(0.5)),
            ("sm", Typed::Sight(true)),
            ("sm 0", Typed::Sight(false)),
            ("kill 3", Typed::Kill(Whom::One(3))),
            ("kill ais", Typed::Kill(Whom::All)),
            ("aioff 3", Typed::Computers(Whom::One(3), false)),
            ("aion", Typed::Computers(Whom::All, true)),
            ("attack me", Typed::AttackMe),
        ];
        for (word, typed) in all {
            for line in [format!("/{word}"), format!("!{word} "), format!(" /{}", word.to_uppercase())] {
                assert_eq!(Typed::read(&line), Some(typed.clone()), "{line}");
            }
        }
    }

    /// What nobody knows is told with "/", and with "!" it may be for the script.
    #[test]
    fn what_is_not_known() {
        for line in ["/", "/hello", "/skip", "/skip x", "/skip 99999999999m", "/skipto -5", "/kill 0", "/gs nan", "/gs -1", "/win now"] {
            assert_eq!(Typed::read(line), Some(Typed::Unknown), "{line}");
        }
        for line in ["!Goods.AddPileEx(1, 2, 3, 4)", "!incubation2", "! win?", "hello", "", "well/done"] {
            assert_eq!(Typed::read(line), None, "{line}");
        }
    }
}
