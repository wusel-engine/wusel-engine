// SPDX-License-Identifier: GPL-3.0-or-later

//! A letter on its way to a Warpzone server: `POST <api>/feedback` takes the words (no account is
//! needed), and `PUT <api>/feedback/<number>/files/<name>` each file, with the key of the answer, on
//! servers that say `feedback_files` in `GET <api>/info`. What can be read of the parts is in the
//! words as well, so nothing important is missing where files are not taken.

use super::Letter;
use serde_json::{Value, json};
use std::time::Duration;

/// Under this name the server knows us.
const GAME: &str = "wusel-engine";
/// The header with the key that came with the number.
const KEY: &str = "x-upload-key";
/// What a server takes that does not say more: files, bytes of each, bytes of all.
const TAKES: Takes = Takes { files: 6, each: 16 << 20, all: 24 << 20 };

/// It has arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub number: String,
    /// Names of the files that were not taken yet; those that never will be are not named.
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Perhaps another time: no connection, a server that has too much to do.
    Later(String),
    /// Not like this; why, as the server says it.
    Never(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Takes {
    files: usize,
    each: u64,
    all: u64,
}

impl Takes {
    /// From what the server says about itself. `None`: no files.
    fn of(info: &Value) -> Option<Takes> {
        let has = |v: &Value| v.as_array().is_some_and(|f| f.iter().any(|f| f == "feedback_files"));
        let limits = [&info["limits"]["feedback_files"], &info["feedback_files"]].into_iter().find(|l| l.is_object());
        if !has(&info["features"]) && limits.is_none() {
            return None;
        }
        let of = |names: &[&str], usual: u64| names.iter().find_map(|n| limits?.get(n)?.as_u64()).unwrap_or(usual);
        Some(Takes {
            files: of(&["files", "max_files"], TAKES.files as u64) as usize,
            each: of(&["each", "file_bytes", "max_file_bytes"], TAKES.each),
            all: of(&["all", "bytes", "max_bytes"], TAKES.all),
        })
    }

    /// The first ones that it takes, in the order of the letter.
    fn choose<'a>(&self, files: &'a [(String, Vec<u8>)]) -> Vec<&'a (String, Vec<u8>)> {
        let mut left = self.all;
        let fits = |f: &&(String, Vec<u8>)| {
            let n = f.1.len() as u64;
            let ok = n <= self.each && n <= left;
            left -= if ok { n } else { 0 };
            ok
        };
        files.iter().filter(fits).take(self.files).collect()
    }
}

fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(10))).timeout_global(Some(Duration::from_secs(30)));
    config.http_status_as_error(false).build().into()
}

/// Bearer of an account, if there is one.
fn with(token: Option<&str>) -> Option<(&'static str, String)> {
    token.map(|t| ("Authorization", format!("Bearer {t}")))
}

fn answer(done: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Refused> {
    let mut answer = done.map_err(|e| Refused::Later(e.to_string()))?;
    let status = answer.status().as_u16();
    let text = answer.body_mut().read_to_string().unwrap_or_default();
    let said: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let why = || said["message"].as_str().map_or_else(|| format!("HTTP {status}"), |m| m.chars().filter(|c| !c.is_control()).take(200).collect());
    match status {
        200..=299 => Ok(said),
        408 | 425 | 429 | 500.. => Err(Refused::Later(why())),
        _ => Err(Refused::Never(why())),
    }
}

/// Send it now and wait for what becomes of it. `api`: `https://…/api/v1`; `token`: of an account.
pub fn post(api: &str, token: Option<&str>, letter: &Letter) -> Result<Receipt, Refused> {
    let (agent, api) = (agent(), api.trim_end_matches('/'));
    let takes = match letter.files.is_empty() {
        true => None,
        false => answer(agent.get(format!("{api}/info")).call()).ok().and_then(|i| Takes::of(&i)),
    };
    let missing = || letter.files.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
    let (title, detail) = match (&letter.number, takes) {
        (None, _) => (letter.title.clone(), letter.detail.clone()),
        // the words are there, and there is still no place for the rest
        (Some(number), None) => return Ok(Receipt { number: number.clone(), missing: missing() }),
        (Some(number), Some(_)) => (format!("Files of report {number}"), format!("wusel-report: 1\nfiles of: {number}\n\n{}\n", letter.title)),
    };
    let send = |title: &str| {
        let body = json!({
            "game": GAME,
            "kind": if letter.idea { "idea" } else { "bug" },
            "title": title,
            "detail": detail,
            "version": letter.version,
            "client": letter.client.chars().take(100).collect::<String>(),
        });
        let mut r = agent.post(format!("{api}/feedback")).header("content-type", "application/json");
        if let Some((name, value)) = with(token) {
            r = r.header(name, value);
        }
        answer(r.send(body.to_string()))
    };
    let mut said = send(&title)?;
    if said["duplicate"] == true {
        // (the same title is only counted there, and these words would be lost)
        said = send(&format!("{title} ({})", stamp(&format!("{detail}{}", crate::replay::unix_now()))))?;
    }
    let new = match &said["id"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => return Err(Refused::Later("no number in the answer".into())),
    };
    let number = letter.number.clone().unwrap_or_else(|| new.clone());
    let (Some(takes), Some(key)) = (takes, said["upload"].as_str().or_else(|| said["upload"]["key"].as_str())) else {
        return Ok(Receipt { number, missing: missing() });
    };
    let mut later = Vec::new();
    for (name, data) in takes.choose(&letter.files) {
        let r = agent.put(format!("{api}/feedback/{new}/files/{name}")).header(KEY, key).header("content-type", "application/octet-stream");
        match answer(r.config().timeout_global(Some(Duration::from_secs(300))).build().send(&data[..])) {
            Ok(_) => {}
            Err(Refused::Later(e)) => {
                log::info!("report {number}: {name} is not there yet: {e}");
                later.push(name.clone());
            }
            Err(Refused::Never(e)) => log::warn!("report {number}: {name} was not taken: {e}"),
        }
    }
    Ok(Receipt { number, missing: later })
}

/// Four letters that are others for other words.
fn stamp(text: &str) -> String {
    let n = text.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("{:04x}", (n >> 16) ^ (n & 0xffff))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A request as it came: the first line, the headers, the body.
    pub type Heard = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

    /// A server on this machine that answers with what `says` returns: a status and a body.
    pub fn server(says: impl Fn(&str, &[u8]) -> (u16, String) + Send + 'static) -> (String, Heard) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, heard) = (l.local_addr().unwrap(), Heard::default());
        let all = heard.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut lines = Vec::new();
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    lines.push(line.trim().to_owned());
                }
                let Some(first) = lines.first().cloned() else { continue };
                let length = lines.iter().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                let mut body = vec![0; length];
                _ = r.read_exact(&mut body);
                let (status, text) = says(&first, &body);
                all.lock().unwrap().push((first, lines.join("\n"), body));
                _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}", text.len());
            }
        });
        (format!("http://{at}/api/v1"), heard)
    }

    pub fn letter() -> Letter {
        let file = |name: &str, n: usize| (name.to_owned(), vec![7; n]);
        Letter {
            title: "It stopped".into(),
            detail: "It stopped when the ship came".into(),
            version: "0.5.1".into(),
            client: "wusel-engine 0.5.1".into(),
            files: vec![file("picture.png", 1000), file("match.replay", 5000), file("log.txt", 10)],
            ..Letter::default()
        }
    }

    fn lines(h: &Heard) -> Vec<String> {
        h.lock().unwrap().iter().map(|r| r.0.trim_end_matches(" HTTP/1.1").to_owned()).collect()
    }

    /// Servers of today: the words arrive, the files wait.
    #[test]
    fn a_server_without_files() {
        let (api, heard) = server(|line, _| match line {
            l if l.starts_with("GET") => (200, r#"{"features":["feedback"],"limits":{}}"#.into()),
            _ => (200, r#"{"id":4711,"duplicate":false}"#.into()),
        });
        let got = post(&api, Some("abc"), &letter()).unwrap();
        assert_eq!((got.number.as_str(), got.missing.len()), ("4711", 3));
        assert_eq!(lines(&heard), ["GET /api/v1/info", "POST /api/v1/feedback"]);
        let (_, head, body) = heard.lock().unwrap()[1].clone();
        assert!(head.contains("Bearer abc"), "{head}");
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!((&body["game"], &body["kind"], &body["title"]), (&json!("wusel-engine"), &json!("bug"), &json!("It stopped")));
        // the words are not sent again only because of the files
        let again = Letter { number: Some("4711".into()), ..letter() };
        assert_eq!(post(&api, None, &again), Ok(got));
        assert_eq!(lines(&heard)[2..], ["GET /api/v1/info"]);
        // without files nobody asks for them
        let only = Letter { files: Vec::new(), idea: true, ..letter() };
        assert_eq!(post(&api, None, &only), Ok(Receipt { number: "4711".into(), missing: vec![] }));
        let sent = heard.lock().unwrap().last().cloned().unwrap();
        assert!(!sent.1.contains("Bearer") && String::from_utf8_lossy(&sent.2).contains(r#""kind":"idea""#));
    }

    #[test]
    fn a_server_that_takes_files() {
        let (api, heard) = server(|line, _| match line {
            l if l.starts_with("GET") => (200, r#"{"features":["feedback","feedback_files"],"limits":{"feedback_files":{"files":6,"each":4000}}}"#.into()),
            l if l.starts_with("PUT") && l.contains("log.txt") => (503, "{}".into()),
            l if l.starts_with("PUT") => (200, "{}".into()),
            _ => (200, r#"{"id":4712,"duplicate":false,"upload":"key-1"}"#.into()),
        });
        // one is too large for it, one comes at a bad moment
        assert_eq!(post(&api, None, &letter()), Ok(Receipt { number: "4712".into(), missing: vec!["log.txt".into()] }));
        assert_eq!(lines(&heard)[2..], ["PUT /api/v1/feedback/4712/files/picture.png", "PUT /api/v1/feedback/4712/files/log.txt"]);
        assert!(heard.lock().unwrap()[2..].iter().all(|r| r.1.contains("x-upload-key: key-1")));
        assert_eq!(heard.lock().unwrap()[2].2, vec![7; 1000]);
        // files of a report that is there already say so, and it keeps its number
        let again = Letter { number: Some("4000".into()), ..letter() };
        assert_eq!(post(&api, None, &again).unwrap().number, "4000");
        let words = heard.lock().unwrap().iter().rfind(|r| r.0.starts_with("POST")).cloned().unwrap();
        assert!(String::from_utf8_lossy(&words.2).contains("Files of report 4000"));
    }

    /// The same title twice: the words of the second one are not lost.
    #[test]
    fn the_same_title_again() {
        let (api, heard) = server(|_, body| {
            let known = String::from_utf8_lossy(body).contains(r#""title":"It stopped""#);
            (200, if known { r#"{"id":1,"duplicate":true}"#.into() } else { r#"{"id":2,"duplicate":false}"#.into() })
        });
        let only = Letter { files: Vec::new(), ..letter() };
        assert_eq!(post(&api, None, &only).unwrap().number, "2");
        assert_eq!(lines(&heard).len(), 2);
    }

    #[test]
    fn a_server_that_refuses() {
        for (status, body, expected) in [
            (429, r#"{"error":"rate_limited","message":"too many"}"#, Refused::Later("too many".into())),
            (502, "<html>", Refused::Later("HTTP 502".into())),
            (400, r#"{"error":"bad","message":"title is one line"}"#, Refused::Never("title is one line".into())),
            (404, "", Refused::Never("HTTP 404".into())),
        ] {
            let (api, _) = server(move |_, _| (status, body.into()));
            assert_eq!(post(&api, None, &Letter { files: Vec::new(), ..letter() }), Err(expected));
        }
        // nobody there
        let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(matches!(post(&format!("http://{gone}/api/v1"), None, &letter()), Err(Refused::Later(_))));
    }
}
