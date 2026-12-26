// SPDX-License-Identifier: GPL-3.0-or-later

//! What a release says about its files: `SHA256SUMS`, one line for each, the sum and the name.

/// The full setup, under the name it has in every release.
pub const SETUP: &str = "Wusel-Engine-Setup.exe";

/// The setup of a release.
#[derive(Debug, PartialEq)]
pub struct Wanted {
    pub sum: [u8; 32],
    /// As it stands in the name of the same file with its version. Empty: nobody says.
    pub version: String,
}

pub fn wanted(sums: &str) -> Option<Wanted> {
    let lines = || sums.lines().filter_map(|l| l.split_once(char::is_whitespace)).map(|(sum, name)| (sum, name.trim().trim_start_matches('*')));
    let text = lines().find(|l| l.1 == SETUP)?.0;
    let version = lines().filter(|l| l.0 == text).find_map(|l| l.1.strip_prefix("wusel-engine-")?.strip_suffix("-setup.exe"));
    let mut sum = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (n, byte) in sum.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * n..2 * n + 2], 16).ok()?;
    }
    Some(Wanted { sum, version: version.unwrap_or_default().into() })
}

/// An address in its parts: whether it is encrypted, host, port, path.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parts(url: &str) -> Option<(bool, &str, u16, &str)> {
    let (secure, rest) = url.strip_prefix("https://").map(|r| (true, r)).or_else(|| Some((false, url.strip_prefix("http://")?)))?;
    let (at, path) = rest.split_at(rest.find('/')?);
    let (host, port) = match at.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (at, if secure { 443 } else { 80 }),
    };
    Some((secure, host, port, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_setup() {
        let (a, b) = ("0a".repeat(32), "ff".repeat(32));
        let sums = format!("{b}  wusel-engine-0.5.9-windows-x86_64.zip\n{a}  wusel-engine-0.5.9-setup.exe\n{a} *Wusel-Engine-Setup.exe\n");
        assert_eq!(wanted(&sums), Some(Wanted { sum: [10; 32], version: "0.5.9".into() }));
        assert_eq!(wanted(&sums.replace("wusel-engine-0.5.9-setup", "x")).unwrap().version, "");
        assert_eq!(wanted(&sums.replace(" *", " x")), None);
        assert_eq!(wanted(&format!("{}  {SETUP}\n", "é".repeat(32))), None);
        assert_eq!(wanted("<html>Not Found</html>"), None);
    }

    #[test]
    fn addresses() {
        assert_eq!(parts("https://github.com/a/b"), Some((true, "github.com", 443, "/a/b")));
        assert_eq!(parts("http://127.0.0.1:81/c"), Some((false, "127.0.0.1", 81, "/c")));
        assert_eq!((parts("ftp://x/"), parts("https://x")), (None, None));
    }
}
