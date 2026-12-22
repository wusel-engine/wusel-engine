// SPDX-License-Identifier: GPL-3.0-or-later

//! Web addresses: what may be opened and what may be loaded.

/// Protocol and name (with port) of an address, in lower case; `None` for
/// everything unusual, such as user names, blanks or other protocols.
pub(crate) fn split(url: &str) -> Option<(&'static str, String)> {
    if url.len() > 2000 || !url.bytes().all(|b| b.is_ascii_graphic()) || url.contains(['"', '\'', '<', '>', '\\', '`']) {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    let scheme = ["https", "http"].into_iter().find(|s| scheme.eq_ignore_ascii_case(s))?;
    let name = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let good = |b: u8| b.is_ascii_alphanumeric() || b"-.:".contains(&b);
    (!name.is_empty() && !name.starts_with([':', '.', '-']) && name.bytes().all(good)).then_some((scheme, name))
}

/// Fit to be handed to a browser.
pub fn is_page(url: &str) -> bool {
    split(url).is_some()
}

/// The name of the site, for queues and messages.
pub fn host(url: &str) -> Option<String> {
    Some(split(url)?.1)
}

/// `hosts`: names for HTTPS, `http://name` for sites without it. An address
/// is never allowed because it looks similar.
pub fn allowed(url: &str, hosts: &[String]) -> bool {
    let Some((scheme, name)) = split(url) else { return false };
    hosts.iter().any(|h| match h.strip_prefix("http://") {
        Some(h) => scheme == "http" && h.eq_ignore_ascii_case(&name),
        None => scheme == "https" && h.eq_ignore_ascii_case(name.strip_suffix(":443").unwrap_or(&name)),
    })
}

/// Where a site sends us on to, seen from `from`.
pub(crate) fn follow(from: &str, to: &str) -> Option<String> {
    if to.contains("://") {
        return Some(to.to_string());
    }
    let (scheme, name) = split(from)?;
    (to.starts_with('/') && !to.starts_with("//")).then(|| format!("{scheme}://{name}{to}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages() {
        for good in ["https://a.org/b?c=d%20e#f", "http://a.org", "HTTPS://A.org/x_(y)"] {
            assert!(is_page(good), "{good}");
        }
        for bad in [
            "", "file:///etc/passwd", "javascript:alert(1)", "https://", "https:///x", "https://user@a.org/", "a.org/x",
            "https://a.org/ --run", "https://a.org/\"", "https://a.org/`x`", "https://ä.org/", "https://a.org/\n", "ftp://a.org",
        ] {
            assert!(!is_page(bad), "{bad}");
        }
    }

    #[test]
    fn hosts_are_exact() {
        let hosts = ["a.org".to_string(), "http://old.org".into(), "http://127.0.0.1:81".into()];
        for good in ["https://a.org/x", "https://A.org:443/x", "http://old.org/x", "http://127.0.0.1:81/x"] {
            assert!(allowed(good, &hosts), "{good}");
        }
        for bad in [
            "http://a.org/x", "https://a.org.evil.org/x", "https://b.a.org/x", "https://evil.org/a.org", "https://old.org/x",
            "https://a.org@evil.org/", "http://127.0.0.1/x", "http://127.0.0.1:82/x", "https://a.org:444/x",
        ] {
            assert!(!allowed(bad, &hosts), "{bad}");
        }
    }

    #[test]
    fn following() {
        assert_eq!(follow("https://a.org/x/y", "/z").as_deref(), Some("https://a.org/z"));
        assert_eq!(follow("https://a.org/x", "https://b.org/z").as_deref(), Some("https://b.org/z"));
        assert_eq!(follow("https://a.org/x", "//b.org/z"), None);
        assert_eq!(follow("https://a.org/x", "z"), None);
    }
}
