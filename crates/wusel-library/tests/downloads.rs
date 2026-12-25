// SPDX-License-Identifier: GPL-3.0-or-later

//! One download and everything that can happen to it.

use crate::common;
use common::*;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use wusel_library::Error;
use wusel_library::download::{Stop, Want, Watch, load};
use wusel_library::http::Client;

struct Place {
    folder: Folder,
    server: Server,
    client: Client,
    data: Vec<u8>,
    hash: String,
}

impl Place {
    fn new() -> Place {
        let data = big_map("s4", "A", 64, 200_000);
        let hash = sha256(&data);
        Place { folder: Folder::new(), server: Server::start(), client: Client::new("test"), data, hash }
    }

    fn part(&self) -> PathBuf {
        self.folder.0.join("x.part")
    }

    fn page(&self) -> Page {
        Page { ranges: true, ..Page::of(self.data.clone()).header("ETag", "\"1\"") }
    }

    fn load_with(&self, watch: &Watch, repacked: bool) -> Result<bool, Error> {
        let (url, hosts) = (self.server.url("/a.map"), self.server.hosts());
        let want = Want { url: &url, hosts: &hosts, bytes: self.data.len() as u64, sha256: &self.hash, repacked };
        load(&self.client, want, &self.part(), watch)
    }

    fn load(&self, page: Page) -> Result<bool, Error> {
        self.server.put("/a.map", page);
        self.load_with(&Watch { stop: &Stop::default(), progress: &|_, _| {} }, false)
    }

    fn is_whole(&self) -> bool {
        std::fs::read(self.part()).is_ok_and(|d| d == self.data)
    }
}

#[test]
fn whole_and_with_progress() {
    let p = Place::new();
    p.server.put("/a.map", p.page());
    let seen = Mutex::new(Vec::new());
    let watch = Watch { stop: &Stop::default(), progress: &|a, b| seen.lock().unwrap().push((a, b)) };
    assert_eq!(p.load_with(&watch, false), Ok(true));
    assert!(p.is_whole());
    assert_eq!(p.folder.files(), ["x.part"], "the note beside it is gone");
    let seen = seen.into_inner().unwrap();
    let all = p.data.len() as u64;
    assert!(seen.is_sorted() && seen.iter().all(|s| s.1 == all));
    assert_eq!((seen[0], *seen.last().unwrap()), ((0, all), (all, all)));
    let asked = p.server.asked();
    assert_eq!((asked.len(), asked[0].headers["user-agent"].as_str()), (1, "test"));
    // and without a word about the size
    std::fs::remove_file(p.part()).unwrap();
    assert_eq!(p.load(Page { silent: true, ..p.page() }), Ok(true));
}

#[test]
fn answers_that_are_no_file() {
    let p = Place::new();
    let later = |e: Error| if let Error::Later { seconds, .. } = e { seconds } else { panic!("{e:?}") };
    assert_eq!(p.load(Page::status(404)), Err(Error::Gone));
    assert_eq!(p.load(Page::status(410)), Err(Error::Gone));
    assert_eq!(p.load(Page::status(403)), Err(Error::Refused(403)));
    assert_eq!(p.load(Page::status(401)), Err(Error::Refused(401)));
    assert_eq!(later(p.load(Page::status(429).header("Retry-After", "120")).unwrap_err()), Some(120));
    assert_eq!(later(p.load(Page::status(429).header("Retry-After", "Fri, 1 May 2026")).unwrap_err()), None);
    assert_eq!(later(p.load(Page::status(503)).unwrap_err()), None);
    assert_eq!(later(p.load(Page::status(403).header("X-RateLimit-Remaining", "0")).unwrap_err()), None);
    assert!(p.folder.files().iter().all(|f| f != "x.json"), "nothing to go on with");
}

#[test]
fn another_file_than_wanted() {
    let p = Place::new();
    let mut other = p.data.clone();
    other[1000] ^= 1;
    let longer = [&p.data[..], b"x"].concat();
    let shorter = p.data[..p.data.len() - 1].to_vec();
    for (what, data) in [("other", other), ("longer", longer), ("shorter", shorter), ("a page", b"<html>Login".to_vec()), ("empty", Vec::new())] {
        assert_eq!(p.load(Page { ranges: true, ..Page::of(data.clone()) }), Err(Error::Changed), "{what}");
        assert!(p.folder.files().is_empty(), "{what}");
        let silent = p.load(Page { silent: true, ..Page::of(data) });
        assert!(matches!(silent, Err(Error::Changed | Error::NoConnection { .. })), "{what}: {silent:?}");
        assert!(!p.is_whole());
        _ = std::fs::remove_file(p.part());
        _ = std::fs::remove_file(p.folder.0.join("x.json"));
    }
}

#[test]
fn it_goes_on_where_it_stopped() {
    let p = Place::new();
    for cut in [1, 5_000, 150_000] {
        let cut_off = p.load(Page { cut: Some(cut), ..p.page() });
        assert!(matches!(cut_off, Err(Error::NoConnection { .. })), "{cut_off:?}");
    }
    p.server.asked();
    assert_eq!(p.load(p.page()), Ok(true));
    let asked = p.server.asked();
    // 1 + 5,000 + 150,000 bytes came before
    assert_eq!(asked[0].headers["range"], "bytes=155001-");
    assert_eq!(asked[0].headers["if-range"], "\"1\"");
    assert!(p.is_whole());

    // a site that cannot do that sends everything, and that is fine, too
    let simple = || Page::of(p.data.clone());
    for repacked in [false, true] {
        std::fs::remove_file(p.part()).unwrap();
        p.load(Page { cut: Some(9_000), ..simple() }).unwrap_err();
        p.server.put("/a.map", simple());
        p.server.asked();
        let watch = Watch { stop: &Stop::default(), progress: &|_, _| {} };
        assert_eq!(p.load_with(&watch, repacked), Ok(true));
        assert_eq!(p.server.asked().len(), 1, "once is enough");
        assert!(p.is_whole());
    }
}

#[test]
fn a_part_of_another_file_does_no_harm() {
    let p = Place::new();
    // the file on the site was replaced after we got the first part
    let old: Vec<u8> = p.data.iter().map(|b| b ^ 0x55).collect();
    let page = Page { ranges: true, cut: Some(60_000), ..Page::of(old).header("ETag", "\"0\"") };
    p.load(page.clone()).unwrap_err();
    assert_eq!(p.load(p.page()), Ok(true));
    // and the same if the site has no tags
    std::fs::remove_file(p.part()).unwrap();
    p.load(Page { headers: vec![], ..page }).unwrap_err();
    assert_eq!(p.load(Page { headers: vec![], ..p.page() }), Ok(true));
    assert!(p.is_whole());
    // somebody else's part, or one that is too long
    for (part, note) in [(vec![1; 500], "{}"), (vec![1; 500_000], "broken"), (vec![], "")] {
        std::fs::write(p.part(), part).unwrap();
        std::fs::write(p.folder.0.join("x.json"), note).unwrap();
        assert_eq!(p.load(p.page()), Ok(true));
        assert!(p.is_whole());
    }
}

#[test]
fn sent_on() {
    let p = Place::new();
    let other = Server::start();
    other.put("/b.map", p.page());
    p.server.put("/c.map", p.page());
    let to = |url: &str| Page::status(302).header("Location", url);
    assert_eq!(p.load(to("/c.map")), Ok(true));
    // to a name that is not on the list: nothing is even asked there
    for bad in [other.url("/b.map"), "https://example.org/x".into(), "file:///etc/passwd".into(), "//x.org/".into(), "".into()] {
        assert!(matches!(p.load(to(&bad)), Err(Error::Address(_))), "{bad}");
    }
    assert!(other.asked().is_empty());
    assert!(matches!(p.load(to("/a.map")), Err(Error::Address(_))), "in a circle");
}

#[test]
fn stopping() {
    let p = Place::new();
    p.server.put("/a.map", Page { slow: Duration::from_millis(5), ..p.page() });
    let stop = Stop::default();
    let watch = Watch { stop: &stop, progress: &|done, _| if done > 50_000 { stop.pause() } };
    assert_eq!(p.load_with(&watch, false), Err(Error::Stopped));
    let have = std::fs::metadata(p.part()).unwrap().len();
    assert!(have > 50_000 && have < 200_000);
    // stays stopped until somebody wants it to go on
    assert_eq!(p.load_with(&watch, false), Err(Error::Stopped));
    stop.go_on();
    let watch = Watch { stop: &stop, progress: &|_, _| {} };
    assert_eq!(p.load_with(&watch, false), Ok(true));
    assert!(p.is_whole());
    std::fs::remove_file(p.part()).unwrap();
    let watch = Watch { stop: &stop, progress: &|done, _| if done > 50_000 { stop.cancel() } };
    assert_eq!(p.load_with(&watch, false), Err(Error::Stopped));
    assert!(p.folder.files().is_empty(), "cancelled means gone");
}

#[test]
fn packed_anew() {
    let p = Place::new();
    let watch = Watch { stop: &Stop::default(), progress: &|_, _| {} };
    // other bytes, a little more or less of them: the caller looks inside
    for data in [[&p.data[..], b"more"].concat(), p.data[..190_000].to_vec()] {
        for silent in [false, true] {
            p.server.put("/a.map", Page { silent, ..Page::of(data.clone()) });
            assert_eq!(p.load_with(&watch, true), Ok(false));
            assert_eq!(std::fs::read(p.part()).unwrap(), data);
        }
    }
    // but not anything
    p.server.put("/a.map", Page { silent: true, ..Page::of(vec![0; 300_000]) });
    assert_eq!(p.load_with(&watch, true), Err(Error::Changed));
}

#[test]
fn two_games_at_once() {
    let p = Place::new();
    p.server.put("/a.map", Page { slow: Duration::from_millis(10), ..p.page() });
    let other = Mutex::new(None);
    let watch = Watch { stop: &Stop::default(), progress: &|done, _| {
        if done > 0 && other.lock().unwrap().is_none() {
            let second = p.load_with(&Watch { stop: &Stop::default(), progress: &|_, _| {} }, false);
            *other.lock().unwrap() = Some(second);
        }
    } };
    assert_eq!(p.load_with(&watch, false), Ok(true));
    assert_eq!(other.into_inner().unwrap(), Some(Err(Error::Busy)));
    assert!(p.is_whole());
}
