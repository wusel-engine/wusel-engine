// SPDX-License-Identifier: GPL-3.0-or-later

//! For the tests: a small web server on this computer, archives, signed
//! lists, and maps that are only a line of text.
#![allow(dead_code)]

use base64::prelude::{BASE64_STANDARD, Engine as _};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wusel_library::facts::Facts;
use wusel_library::{Config, Error, Got, Library, ListAddress, Order, Trust};

// ---- the server ----

#[derive(Clone, Default)]
pub struct Page {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Arc<Vec<u8>>,
    /// The connection breaks after so many bytes of the body.
    pub cut: Option<usize>,
    /// Knows `Range`.
    pub ranges: bool,
    /// Does not say how long the body is.
    pub silent: bool,
    /// Sends a piece of 16 KB, then waits so long.
    pub slow: Duration,
}

impl Page {
    pub fn of(body: impl Into<Vec<u8>>) -> Page {
        Page { status: 200, body: Arc::new(body.into()), ..Page::default() }
    }

    pub fn status(status: u16) -> Page {
        Page { status, ..Page::default() }
    }

    pub fn header(mut self, name: &str, value: &str) -> Page {
        self.headers.push((name.into(), value.into()));
        self
    }
}

#[derive(Debug, Clone)]
pub struct Asked {
    pub path: String,
    pub headers: HashMap<String, String>,
}

pub struct Server {
    pub name: String,
    pages: Arc<Mutex<HashMap<String, Page>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let name = listener.local_addr().unwrap().to_string();
        let (pages, asked): (Arc<Mutex<HashMap<String, Page>>>, Arc<Mutex<Vec<Asked>>>) = Default::default();
        let (p, a) = (pages.clone(), asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (p, a) = (p.clone(), a.clone());
                std::thread::spawn(move || _ = answer(stream, &p, &a));
            }
        });
        Server { name, pages, asked }
    }

    pub fn put(&self, path: &str, page: Page) {
        self.pages.lock().unwrap().insert(path.into(), page);
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.name)
    }

    pub fn hosts(&self) -> Vec<String> {
        vec![format!("http://{}", self.name)]
    }

    /// What was asked since the last call.
    pub fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

fn answer(stream: TcpStream, pages: &Mutex<HashMap<String, Page>>, asked: &Mutex<Vec<Asked>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line.split(' ').nth(1).unwrap_or("").to_string();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or_default();
        headers.insert(name.to_lowercase(), value.trim().to_string());
    }
    let page = pages.lock().unwrap().get(&path).cloned().unwrap_or(Page::status(404));
    asked.lock().unwrap().push(Asked { path, headers: headers.clone() });
    let tag = page.headers.iter().find(|h| h.0 == "ETag").map(|h| h.1.clone());
    let mut stream = stream;
    if tag.is_some() && headers.get("if-none-match") == tag.as_ref() {
        return write!(stream, "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n");
    }
    let from = headers.get("range").and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
    let same = headers.get("if-range").is_none_or(|t| Some(t) == tag.as_ref());
    let from = from.filter(|&f| page.ranges && same && f < page.body.len());
    let status = if from.is_some() { 206 } else { page.status };
    let body = &page.body[from.unwrap_or(0)..];
    write!(stream, "HTTP/1.1 {status} Something\r\nConnection: close\r\n")?;
    if !page.silent {
        write!(stream, "Content-Length: {}\r\n", body.len())?;
    }
    if let Some(f) = from {
        write!(stream, "Content-Range: bytes {f}-{}/{}\r\n", page.body.len() - 1, page.body.len())?;
    }
    for (name, value) in &page.headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    write!(stream, "\r\n")?;
    for part in body[..page.cut.unwrap_or(body.len()).min(body.len())].chunks(16 << 10) {
        stream.write_all(part)?;
        std::thread::sleep(page.slow);
    }
    stream.flush()
}

// ---- folders, archives, maps ----

/// An empty folder, removed at the end.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("wusel-library-test-{}-{n}", std::process::id()));
        _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    /// All files below, without those of the list.
    pub fn files(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut open = vec![self.0.clone()];
        while let Some(folder) = open.pop() {
            let there = match std::fs::read_dir(&folder) {
                // (the library has just tidied it away)
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && folder != self.0 => continue,
                there => there.unwrap(),
            };
            for e in there.flatten() {
                if e.path().is_dir() {
                    open.push(e.path());
                } else {
                    out.push(e.path().strip_prefix(&self.0).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.retain(|f| !f.starts_with("library/.list/"));
        out.sort();
        out
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn sha256(data: &[u8]) -> String {
    wusel_library::facts::hex(&Sha256::digest(data))
}

pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in files {
        w.start_file(*name, options).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

pub fn seven_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = sevenz_rust2::ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, data) in files {
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(*data)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// Takes a file or folder over and waits for the answer.
pub fn hand_over(library: &Library, order: Order) -> Result<Got, Error> {
    let path = order.path.clone();
    library.hand_over(order);
    let mut answer = None;
    until("what was handed over", || {
        answer = library.take_added();
        answer.is_some()
    });
    let answer = answer.unwrap();
    assert_eq!(answer.path, path);
    answer.result
}

/// A map for [`check`]: a line with its facts, then something to load.
pub fn map(game: &str, title: &str, size: u32) -> Vec<u8> {
    format!("test map|{game}|{title}|{size}\n").into_bytes()
}

/// The same map with more bytes that do not pack well.
pub fn big_map(game: &str, title: &str, size: u32, bytes: usize) -> Vec<u8> {
    let mut out = map(game, title, size);
    let mut n = 1u32;
    out.extend(std::iter::repeat_with(|| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 24) as u8
    }).take(bytes));
    out
}

/// Reads what [`map`] wrote.
pub fn check(path: &Path) -> Result<Facts, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let line = data.split(|&b| b == b'\n').next().unwrap_or_default();
    let text = std::str::from_utf8(line).map_err(|e| e.to_string())?;
    let parts: Vec<&str> = text.split('|').collect();
    let ["test map", game, title, size] = parts[..] else { return Err("not a test map".into()) };
    let size = size.parse().map_err(|_| "size")?;
    let title = (!title.is_empty()).then(|| title.to_string());
    Ok(Facts { game: game.into(), title, width: size, height: size, players: 4, ..Facts::default() })
}

// ---- lists ----

pub fn pack(value: &Value) -> Vec<u8> {
    let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    w.write_all(value.to_string().as_bytes()).unwrap();
    w.finish().unwrap()
}

/// An entry with an address on `server`.
pub fn entry(server: &Server, id: &str, title: &str, path: &str, data: &[u8]) -> Value {
    let pack = if data.starts_with(b"PK") { "zip" } else { "none" };
    json!({
        "id": id, "game": id.split('/').next(), "kind": "map", "title": {"und": title}, "authors": ["Somebody"],
        "licence": "GPL-3.0", "permission": "licence", "source": "site", "page": "https://example.org/page",
        "width": 64, "height": 64, "players": 4,
        "get": {"url": server.url(path), "pack": pack, "bytes": data.len(), "sha256": sha256(data)},
    })
}

pub fn list(server: &Server, serial: u64, entries: Vec<Value>) -> Value {
    json!({
        "format": 1, "serial": serial, "built": "2026-12-22",
        "sources": {"site": {"name": "A site", "page": "https://example.org/", "hosts": server.hosts()}},
        "entries": entries,
    })
}

/// A throw-away key.
pub struct Signer(Ed25519KeyPair);

impl Signer {
    pub fn new() -> Signer {
        let key = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        Signer(Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap())
    }

    pub fn public(&self) -> [u8; 32] {
        self.0.public_key().as_ref().try_into().unwrap()
    }

    pub fn sign(&self, data: &[u8]) -> String {
        BASE64_STANDARD.encode(self.0.sign(data)) + "\n"
    }
}

// ---- the library ----

/// With `list` built in, and without any network for the list itself.
pub fn config(folder: &Folder, list: &Value) -> Config {
    let mut config = Config::new(&folder.0);
    config.built_in = (pack(list).into(), Vec::new().into());
    config.trust = Trust::Published;
    (config.check, config.glance) = (Arc::new(check), Arc::new(check));
    (config.widelands_given, config.widelands_programs) = (Vec::new(), Vec::new());
    config
}

pub fn address(server: &Server) -> ListAddress {
    ListAddress { url: server.url("/list/"), hosts: server.hosts() }
}

pub fn start(config: Config) -> Library {
    let library = Library::start(config);
    until("the list is open", || library.status().ready);
    library
}

/// Waits for something that happens in the background.
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let begin = Instant::now();
    while !done() {
        assert!(begin.elapsed() < Duration::from_secs(30), "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
