// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading from the web: plain requests without cookies or accounts, and only
//! from the names on a list, also when a site sends us on.

use crate::address;
use crate::error::{Error, Result};
use std::io::Read;
use std::time::Duration;

pub struct Client {
    agent: ureq::Agent,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Request<'a> {
    pub url: &'a str,
    pub hosts: &'a [String],
    /// Begin here; with a tag only if the file is still the one it belongs to.
    pub from: Option<(u64, Option<&'a str>)>,
    /// Only if the file is another than the one with this tag.
    pub unless: Option<&'a str>,
}

pub enum Answer {
    File(Body),
    /// The file is still the one we have.
    Same,
}

pub struct Body {
    pub host: String,
    pub tag: Option<String>,
    /// 0, or where the request wanted to begin.
    pub from: u64,
    /// Size of the whole file if the site tells it.
    pub total: Option<u64>,
    reader: Box<dyn Read + Send>,
}

/// How often a site may send us on.
const MOST_REDIRECTS: usize = 5;
/// So long without a single byte means the connection is dead.
const SILENCE: Duration = Duration::from_secs(20);

impl Client {
    /// `name`: how we introduce ourselves, `wusel-engine`. Nothing about the
    /// player or the computer belongs into it.
    pub fn new(name: &str) -> Client {
        let config = ureq::Agent::config_builder()
            .user_agent(name)
            // compressed answers would not match sizes and hashes
            .accept_encoding("identity")
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(SILENCE))
            .timeout_recv_response(Some(2 * SILENCE))
            .timeout_per_read(Some(SILENCE))
            .build();
        Client { agent: config.into() }
    }

    pub fn get(&self, r: Request) -> Result<Answer> {
        let mut url = r.url.to_string();
        for _ in 0..=MOST_REDIRECTS {
            if !address::allowed(&url, r.hosts) {
                return Err(Error::Address(url));
            }
            let host = address::host(&url).unwrap_or_default();
            let mut request = self.agent.get(&url);
            if let Some(tag) = r.unless {
                request = request.header("If-None-Match", tag);
            }
            if let Some((from, tag)) = r.from.filter(|f| f.0 > 0) {
                request = request.header("Range", format!("bytes={from}-"));
                if let Some(tag) = tag {
                    request = request.header("If-Range", tag);
                }
            }
            let answer = request.call().map_err(|e| trouble(&host, e))?;
            let header = |name: &str| answer.headers().get(name).and_then(|v| v.to_str().ok()).map(String::from);
            let status = answer.status().as_u16();
            match status {
                200 | 206 => {
                    let length: Option<u64> = header("content-length").and_then(|l| l.parse().ok());
                    let (from, total) = if status == 206 {
                        let wanted = r.from.map_or(0, |f| f.0);
                        let range = header("content-range").and_then(|c| content_range(&c));
                        match range {
                            Some((from, total)) if from == wanted => (from, total.or(length.map(|l| l + from))),
                            _ => return Err(Error::Refused(status)),
                        }
                    } else {
                        (0, length)
                    };
                    let tag = header("etag");
                    let reader = Box::new(answer.into_body().into_reader());
                    return Ok(Answer::File(Body { host, tag, from, total, reader }));
                }
                304 if r.unless.is_some() => return Ok(Answer::Same),
                301 | 302 | 303 | 307 | 308 => {
                    let to = header("location").unwrap_or_default();
                    url = address::follow(&url, &to).ok_or(Error::Address(to))?;
                }
                404 | 410 => return Err(Error::Gone),
                429 | 500..=599 => {
                    return Err(Error::Later { host, seconds: header("retry-after").and_then(|s| s.trim().parse().ok()) });
                }
                // "forbidden for a while" is how some sites limit downloads
                403 if header("retry-after").is_some() || header("x-ratelimit-remaining").as_deref() == Some("0") => {
                    return Err(Error::Later { host, seconds: header("retry-after").and_then(|s| s.trim().parse().ok()) });
                }
                _ => return Err(Error::Refused(status)),
            }
        }
        Err(Error::Address(url))
    }

    /// A small file into memory.
    pub fn small(&self, r: Request, most: u64) -> Result<Option<(Vec<u8>, Option<String>)>> {
        let Answer::File(mut body) = self.get(r)? else { return Ok(None) };
        if body.total.is_some_and(|t| t > most) {
            return Err(Error::TooLarge);
        }
        let mut data = Vec::new();
        let mut part = vec![0; 64 << 10];
        loop {
            match body.read(&mut part)? {
                0 => break,
                n => data.extend(&part[..n]),
            }
            if data.len() as u64 > most {
                return Err(Error::TooLarge);
            }
        }
        if body.total.is_some_and(|t| t != data.len() as u64) {
            return Err(Error::NoConnection { host: body.host, why: "cut off".into() });
        }
        Ok(Some((data, body.tag)))
    }
}

impl Body {
    /// 0 at the end.
    pub fn read(&mut self, part: &mut [u8]) -> Result<usize> {
        self.reader.read(part).map_err(|e| Error::NoConnection { host: self.host.clone(), why: e.to_string() })
    }
}

fn trouble(host: &str, e: ureq::Error) -> Error {
    match e {
        ureq::Error::BadUri(u) => Error::Address(u),
        e => Error::NoConnection { host: host.into(), why: e.to_string() },
    }
}

/// `bytes 100-199/200` or `bytes 100-199/*`: the beginning and the whole size.
fn content_range(text: &str) -> Option<(u64, Option<u64>)> {
    let (range, total) = text.trim().strip_prefix("bytes ")?.split_once('/')?;
    let from = range.split_once('-')?.0.trim().parse().ok()?;
    Some((from, total.trim().parse().ok()))
}
