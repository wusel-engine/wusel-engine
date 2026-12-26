// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the list, whatever is in it, and getting a newer one.

use crate::common;
use common::*;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};
use wusel_library::http::Client;
use wusel_library::update::{Lists, PAUSE};
use wusel_library::{Error, Index, Kind, Trust, index};

fn read(list: &Value) -> Result<(Index, Vec<String>), Error> {
    index::read(&pack(list), Trust::Published)
}

fn one(change: impl FnOnce(&mut Value)) -> (Index, Vec<String>) {
    let server = Server::start();
    let mut e = entry(&server, "s4/site/one", "One", "/one.map", b"data");
    change(&mut e);
    read(&list(&server, 1, vec![e])).unwrap()
}

#[test]
fn a_good_list() {
    let (index, left_out) = one(|e| e["later"] = json!({"a": 1}));
    assert!(left_out.is_empty(), "{left_out:?}");
    let e = &index.entries[0];
    assert_eq!((e.kind, e.players, e.download_size()), (Kind::Map, 4, 4));
    assert_eq!(e.other["later"]["a"], 1, "unknown fields stay");
    assert_eq!(serde_json::to_value(e).unwrap()["later"]["a"], 1);
    assert!(index.get("s4/site/one").is_some());
}

#[test]
fn broken_lists() {
    let server = Server::start();
    let good = list(&server, 1, vec![]);
    let changed = |key: &str, value: Value| {
        let mut l = good.clone();
        l[key] = value;
        read(&l).map(|_| ())
    };
    assert_eq!(changed("format", json!(1)), Ok(()));
    assert_eq!(changed("format", json!(2)), Err(Error::NewerList));
    for (key, value) in [
        ("format", json!("1")), ("format", json!(null)), ("format", json!(-1)), ("entries", json!({})),
        ("entries", json!(null)), ("sources", json!([])), ("sources", json!(7)),
        ("not_for_publishing", json!("why")), ("not_for_publishing", json!(true)),
    ] {
        assert!(matches!(changed(key, value.clone()), Err(Error::BrokenList(_))), "{key} {value}");
    }
    let whole = pack(&good);
    for bad in [&whole[..whole.len() / 2], b"", b"{}", &[0x1f, 0x8b, 8, 0, 0], &pack(&json!([1, 2]))] {
        assert!(matches!(index::read(bad, Trust::Published), Err(Error::BrokenList(_))), "{bad:?}");
    }
    assert_eq!(index::read(&vec![0; 9 << 20], Trust::Published).unwrap_err(), Error::TooLarge);
    // a small file that becomes a huge one
    let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::copy(&mut std::io::Read::take(std::io::repeat(b' '), 70 << 20), &mut w).unwrap();
    assert_eq!(index::read(&w.finish().unwrap(), Trust::Published).unwrap_err(), Error::TooLarge);
    let many = vec![json!({}); 50_001];
    assert_eq!(read(&list(&server, 1, many)).unwrap_err(), Error::TooLarge);
}

#[test]
fn one_bad_entry_costs_only_itself() {
    let server = Server::start();
    let good = |id: &str| entry(&server, id, "Good", "/a.map", b"data");
    let with = |path: &str, value: Value| {
        let mut e = good("s4/site/bad");
        *e.pointer_mut(path).unwrap() = value;
        e
    };
    let mut bad = vec![
        json!(7), json!("text"), json!({}), json!(null), good("s4/site/good"),
        with("/title", json!({})), with("/title", json!({"und": " \u{202e} "})), with("/title", json!("text")),
        with("/page", json!("javascript:alert(1)")), with("/page", json!("")), with("/source", json!("nobody")),
        with("/get/url", json!("https://example.org/a.map")), with("/get/url", json!("file:///etc/passwd")),
        with("/get/url", json!(format!("http://{}@evil.org/a", server.name))),
        with("/get/sha256", json!("")), with("/get/sha256", json!("../../../../etc")), with("/get/bytes", json!(0)),
        with("/get/bytes", json!(33 << 20)), with("/get/bytes", json!(-1)), with("/players", json!(1000)),
        with("/game", json!("s3")),
    ];
    for id in ["", "s4", "s4/site", "s4/site/a/b", "s4/../bad", "s4/site/..", "s4/site/A", "s4/site/a b", "/site/a", "s4//a", "s4/own/a", "s4/site/con"] {
        bad.push(good(id));
    }
    for keep in [json!([{"from": "", "to": "x"}]), json!([{"from": "a/", "to": "../"}]), json!([{"from": "a", "to": "/etc/x"}]), json!([{"from": "a/", "to": "b"}])] {
        let mut e = good("s4/site/bad");
        e["get"]["keep"] = keep;
        bad.push(e);
    }
    for files in [json!([{"name": "../a", "bytes": 1, "sha256": sha256(b"")}]), json!([{"name": "a", "bytes": 1, "sha256": "1"}]), json!([{"name": "a", "bytes": u64::MAX, "sha256": sha256(b"")}])] {
        let mut e = good("s4/site/bad");
        (e["get"]["files"], e["get"]["url"]) = (files, json!(server.url("/folder/")));
        bad.push(e);
    }
    for missions in [json!([{"id": ""}]), json!([{"id": "1"}, {"id": "1"}]), json!(vec![json!({"id": "1"}); 201])] {
        let mut e = good("s4/site/bad");
        e["missions"] = missions;
        bad.push(e);
    }
    let count = bad.len();
    let mut entries = vec![good("s4/site/good")];
    entries.extend(bad);
    let (index, left_out) = read(&list(&server, 1, entries)).unwrap();
    let ids: Vec<&str> = index.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["s4/site/good"]);
    assert_eq!(left_out.len(), count);
}

#[test]
fn addresses_need_a_permission() {
    for (permission, there) in [("licence", true), ("yes", true), ("open", false), ("no", false)] {
        let (index, _) = one(|e| e["permission"] = json!(permission));
        assert_eq!(index.entries[0].get.is_some(), there, "{permission}");
    }
    let (index, _) = one(|e| _ = e.as_object_mut().unwrap().remove("permission"));
    assert!(index.entries[0].get.is_none(), "silence is not a yes");
    // without a licence somebody must have said it, on a day
    let unnamed = |permission: &str, allowed: serde_json::Value| {
        let (index, _) = one(|e| (e["licence"], e["permission"], e["allowed_by"]) = (json!("not-stated"), json!(permission), allowed.clone()));
        index.entries[0].get.is_some()
    };
    let said = json!({"by": "the publisher of the collection", "on": "2026-12-26"});
    assert!(unnamed("yes", said.clone()));
    assert!(!unnamed("licence", json!(null)) && !unnamed("yes", json!(null)) && !unnamed("yes", json!({"by": "somebody"})) && !unnamed("open", said));
    // lists for tests are marked and refused elsewhere
    let server = Server::start();
    let mut e = entry(&server, "s4/site/one", "One", "/one.map", b"data");
    e["permission"] = json!("open");
    let mut l = list(&server, 1, vec![e]);
    l["not_for_publishing"] = json!("only here");
    assert!(read(&l).is_err());
    let (index, _) = index::read(&pack(&l), Trust::Tests).unwrap();
    assert!(index.entries[0].get.is_some());
}

#[test]
fn texts_are_tidied() {
    let (index, _) = one(|e| {
        e["title"] = json!({"und": "\u{202e}One\u{0007}\u{feff} "});
        e["authors"] = json!(["  ", "A".repeat(500)]);
        e["known"] = json!(["x", sha256(b"y")]);
        e["documents"] = json!(["../secret", "a/LICENSE", "/etc/passwd"]);
        e["land"] = json!("moon");
        e["preview"] = json!({"from": "url", "url": "https://evil.org/x.png", "bytes": 5, "sha256": sha256(b"")});
        e["pictures"] = json!([{"from": "url", "url": "https://evil.org/x.png", "bytes": 5, "sha256": sha256(b"")}]);
    });
    let e = &index.entries[0];
    assert_eq!(e.title.0["und"], "One");
    assert_eq!((e.authors.len(), e.authors[0].len()), (1, 80));
    assert_eq!((e.known.len(), &e.documents[..]), (1, &["a/LICENSE".to_string()][..]));
    assert!(e.land.is_none() && e.preview.is_none() && e.pictures.is_empty());
}

// ---- a newer list ----

struct Place {
    folder: Folder,
    server: Server,
    signer: Signer,
    client: Client,
}

impl Place {
    fn new() -> Place {
        Place { folder: Folder::new(), server: Server::start(), signer: Signer::new(), client: Client::new("test") }
    }

    fn publish(&self, list: &Value, tag: &str) {
        let data = pack(list);
        self.server.put("/list/index.json.gz.sig", Page::of(self.signer.sign(&data)));
        self.server.put("/list/index.json.gz", Page::of(data).header("ETag", tag));
    }

    fn list(&self, serial: u64) -> Value {
        list(&self.server, serial, vec![entry(&self.server, "s4/site/one", "One", "/one.map", b"data")])
    }

    fn lists<'a>(&self, keys: &'a [[u8; 32]]) -> Lists<'a> {
        Lists { folder: self.folder.0.join("list"), keys, trust: Trust::Published }
    }

    /// Serial of the new list, `None` if there is none.
    fn refresh(&self, have: u64, at_once: bool) -> Result<Option<u64>, Error> {
        let keys = [Signer::new().public(), self.signer.public()];
        let have = Index { serial: have, ..Index::default() };
        let new = self.lists(&keys).refresh(&self.client, &address(&self.server), &have, at_once)?;
        Ok(new.map(|l| l.index.serial))
    }

    fn kept(&self) -> u64 {
        self.lists(&[self.signer.public()]).open(&[], &[]).index.serial
    }
}

#[test]
fn once_a_day_and_only_what_changed() {
    let p = Place::new();
    p.publish(&p.list(5), "\"five\"");
    assert_eq!(p.refresh(1, false), Ok(Some(5)));
    let asked = p.server.asked();
    assert_eq!(asked.iter().map(|a| a.path.as_str()).collect::<Vec<_>>(), ["/list/index.json.gz", "/list/index.json.gz.sig"]);
    assert_eq!(asked[0].headers["user-agent"], "test");
    assert!(["cookie", "referer", "from", "accept-language"].iter().all(|h| !asked[0].headers.contains_key(*h)));
    // not again on the same day, unless the player wants it
    assert_eq!(p.refresh(5, false), Ok(None));
    assert!(p.server.asked().is_empty());
    assert_eq!(p.refresh(5, true), Ok(None));
    let asked = p.server.asked();
    assert_eq!((asked.len(), asked[0].headers["if-none-match"].as_str()), (1, "\"five\""));
    // a day later
    let state = p.folder.0.join("list/state.json");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let mut value: Value = serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
    value["checked"] = json!(now - PAUSE - 5);
    std::fs::write(&state, value.to_string()).unwrap();
    p.publish(&p.list(6), "\"six\"");
    assert_eq!(p.refresh(5, false), Ok(Some(6)));
    assert_eq!(p.kept(), 6);
}

#[test]
fn what_is_bad_never_replaces_what_is_good() {
    let p = Place::new();
    p.publish(&p.list(5), "\"five\"");
    p.refresh(1, false).unwrap();
    // somebody else's signature, a changed list, none at all
    let data = pack(&p.list(9));
    for signature in [Page::of(Signer::new().sign(&data)), Page::of("no base64 !"), Page::of(""), Page::of(p.signer.sign(b"other"))] {
        p.server.put("/list/index.json.gz", Page::of(data.clone()).header("ETag", "\"x\""));
        p.server.put("/list/index.json.gz.sig", signature);
        assert_eq!(p.refresh(5, true), Err(Error::Signature));
    }
    p.server.put("/list/index.json.gz.sig", Page::status(404));
    assert_eq!(p.refresh(5, true), Err(Error::Gone));
    // well signed, but older, newer than we understand, or broken
    p.publish(&p.list(4), "\"four\"");
    assert_eq!(p.refresh(5, true), Err(Error::OlderList));
    let mut later = p.list(9);
    later["format"] = json!(2);
    p.publish(&later, "\"later\"");
    assert_eq!(p.refresh(5, true), Err(Error::NewerList));
    p.publish(&json!({"format": 1}), "\"empty\"");
    assert!(matches!(p.refresh(5, true), Err(Error::BrokenList(_))));
    // trouble with the server
    let answers = [
        (Page::status(503), "later"), (Page::status(429).header("Retry-After", "60"), "later"), (Page::status(410), "gone"),
        (Page::status(403), "refused"), (Page { cut: Some(100), ..Page::of(data.clone()) }, "cut"), (Page::of(vec![0; 9 << 20]), "large"),
        (Page::status(302).header("Location", "https://evil.org/list"), "address"),
    ];
    for (page, what) in answers {
        p.server.put("/list/index.json.gz", page);
        let e = p.refresh(5, true).unwrap_err();
        let right = match what {
            "later" => matches!(e, Error::Later { .. }),
            "gone" => e == Error::Gone,
            "refused" => e == Error::Refused(403),
            "cut" => matches!(e, Error::NoConnection { .. }),
            "large" => e == Error::TooLarge,
            _ => matches!(e, Error::Address(_)),
        };
        assert!(right, "{what}: {e:?}");
    }
    assert_eq!(p.kept(), 5);
    let own = p.folder.0.join("list/index.json.gz");
    let mut changed = std::fs::read(&own).unwrap();
    *changed.last_mut().unwrap() ^= 1;
    std::fs::write(&own, changed).unwrap();
    assert_eq!(p.kept(), 0, "a file changed on this computer is not used either");
}

#[test]
fn sketches_belong_to_their_list() {
    let p = Place::new();
    let sketches = pack(&json!({"format": 1, "sketches": {"s4/site/one": "text"}}));
    let mut l = p.list(5);
    l["sketches"] = json!({"bytes": sketches.len(), "sha256": sha256(&sketches)});
    // they are missing at first: the list is good without them
    p.publish(&l, "\"five\"");
    let keys = [p.signer.public()];
    let lists = p.lists(&keys);
    let refresh = |have: &Index| lists.refresh(&p.client, &address(&p.server), have, true).unwrap();
    let first = refresh(&Index::default()).unwrap();
    assert_eq!((first.index.serial, first.sketches.len()), (5, 0));
    p.server.put("/list/sketches.json.gz", Page::of(pack(&json!({"format": 1, "sketches": {"s4/site/one": "false"}}))));
    assert!(lists.refresh(&p.client, &address(&p.server), &first.index, true).is_err());
    p.server.put("/list/sketches.json.gz", Page::of(sketches));
    let second = refresh(&first.index).unwrap();
    assert_eq!(second.sketches["s4/site/one"], "text");
    assert!(refresh(&second.index).is_none());
    assert_eq!(lists.open(&[], &[]).sketches.len(), 1);
}

#[test]
fn the_newer_of_both_lists_and_no_network() {
    let p = Place::new();
    p.publish(&p.list(5), "\"five\"");
    p.refresh(1, false).unwrap();
    let keys = [p.signer.public()];
    let lists = p.lists(&keys);
    assert_eq!(lists.open(&pack(&p.list(4)), &[]).index.serial, 5);
    assert_eq!(lists.open(&pack(&p.list(6)), &[]).index.serial, 6);
    assert_eq!(lists.open(b"broken", &[]).index.serial, 5);

    // through the library: offline the built-in list stays, with a note
    let folder = Folder::new();
    let mut config = config(&folder, &p.list(3));
    let mut at = address(&p.server);
    // nobody listens there
    at.url = at.url.replace(p.server.name.split(':').next_back().unwrap(), "1");
    at.hosts = vec!["http://127.0.0.1:1".into()];
    config.list = Some(at);
    config.keys = keys.to_vec();
    let mut library = wusel_library::Library::start(config.clone());
    library.refresh(false);
    until("an answer", || library.status().problem.is_some());
    assert!(matches!(library.status().problem, Some(Error::NoConnection { .. })));
    assert!(library.status().ready && library.poll());
    assert_eq!(library.index().entries.len(), 1);
    drop(library);
    // and with network
    config.list = Some(address(&p.server));
    let library = start(config);
    library.refresh(false);
    until("the new list", || library.index().serial == 5);
    until("the end", || !library.status().refreshing);
    assert_eq!(library.status().problem, None);
}
