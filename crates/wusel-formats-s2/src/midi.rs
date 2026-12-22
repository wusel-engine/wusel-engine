// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Music: standard MIDI files, and XMIDI with its conversion to MIDI.
//! The converter of libsiedler2 goes back to the one of the Exult project.

use crate::{Error, Result, invalid, reader::Reader};

/// XMIDI counts time in 1/120 s: 60 ticks per quarter at 500000 µs.
const XMIDI_TICKS: u16 = 60;
const TEMPO: [u8; 3] = [0x07, 0xA1, 0x20];
/// Settings this close to the first instrument change belong to it.
const BIAS: u32 = 5;
const DEFAULT_VOLUME: u8 = 90;
const MAX_TRACKS: u16 = 256;

/// A standard MIDI file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Midi {
    pub ticks_per_quarter: u16,
    /// The events of each track without the `MTrk` header.
    pub tracks: Vec<Vec<u8>>,
}

impl Midi {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.bytes(4)? != b"MThd" {
            return invalid("not a MIDI file");
        }
        let len = r.u32_be()? as usize;
        let mut h = Reader::new(r.bytes(len)?);
        h.u16_be()?;
        let count = h.u16_be()?;
        let ticks_per_quarter = h.u16_be()?;
        if count == 0 || count > MAX_TRACKS {
            return invalid(format!("MIDI file with {count} tracks"));
        }
        let mut tracks = Vec::new();
        for _ in 0..count {
            if r.bytes(4)? != b"MTrk" {
                return invalid("MIDI track without header");
            }
            let len = r.u32_be()? as usize;
            tracks.push(r.bytes(len)?.to_vec());
        }
        Ok(Self {
            ticks_per_quarter,
            tracks,
        })
    }

    /// The whole file for any MIDI player.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = b"MThd\0\0\0\x06".to_vec();
        out.extend(u16::to_be_bytes((self.tracks.len() != 1) as u16));
        out.extend((self.tracks.len() as u16).to_be_bytes());
        out.extend(self.ticks_per_quarter.to_be_bytes());
        for t in &self.tracks {
            out.extend(b"MTrk");
            out.extend((t.len() as u32).to_be_bytes());
            out.extend(t);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XMidiTrack {
    /// Instruments used: patch and bank.
    pub timbres: Vec<(u8, u8)>,
    pub events: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XMidi {
    pub tracks: Vec<XMidiTrack>,
}

impl XMidi {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.bytes(4)? != b"FORM" {
            return invalid("not an XMIDI file");
        }
        let len = r.u32_be()?;
        let count = match r.bytes(4)? {
            // the only track begins with this very header
            b"XMID" => {
                r = Reader::new(data);
                1
            }
            b"XDIR" => {
                let (id, info) = r.iff_chunk()?;
                let count = Reader::new(info).u16()?;
                if &id != b"INFO" || len != 14 || r.bytes(4)? != b"CAT " {
                    return invalid("bad XMIDI directory");
                }
                r.u32_be()?;
                if r.bytes(4)? != b"XMID" {
                    return invalid("bad XMIDI directory");
                }
                count
            }
            _ => return invalid("not an XMIDI file"),
        };
        if count == 0 || count > MAX_TRACKS {
            return invalid(format!("XMIDI file with {count} tracks"));
        }
        let tracks = (0..count)
            .map(|_| {
                let (id, body) = r.iff_chunk()?;
                let mut t = Reader::new(body);
                if &id != b"FORM" || t.bytes(4)? != b"XMID" {
                    return invalid("bad XMIDI track");
                }
                let mut track = XMidiTrack::default();
                loop {
                    let (id, body) = t.iff_chunk()?;
                    let mut c = Reader::new(body);
                    match &id {
                        b"TIMB" => {
                            for _ in 0..c.u16()? {
                                track.timbres.push((c.u8()?, c.u8()?));
                            }
                        }
                        b"EVNT" => {
                            track.events = body.to_vec();
                            return Ok(track);
                        }
                        _ => {}
                    }
                }
            })
            .collect::<Result<_>>()?;
        Ok(Self { tracks })
    }

    /// One track as a MIDI file.
    pub fn to_midi(&self, track: usize) -> Result<Midi> {
        let track = self
            .tracks
            .get(track)
            .ok_or_else(|| Error::Invalid(format!("no XMIDI track {track}")))?;
        Ok(Midi {
            ticks_per_quarter: XMIDI_TICKS,
            tracks: vec![convert(&track.events)?],
        })
    }
}

struct Event {
    time: u32,
    status: u8,
    data: Vec<u8>,
}

/// First setting of its kind in a channel: time and value.
type First = Option<(u32, u8)>;

fn quantity(r: &mut Reader) -> Result<u32> {
    let mut v = 0;
    for _ in 0..4 {
        let b = r.u8()?;
        v = v << 7 | (b & 0x7F) as u32;
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    invalid("bad number in XMIDI data")
}

/// XMIDI time steps: bytes below 128 are added up.
fn delay(r: &mut Reader) -> Result<u32> {
    let mut v = 0u32;
    loop {
        let b = r.u8()?;
        if b & 0x80 != 0 {
            r.seek(r.pos() - 1);
            return Ok(v);
        }
        v = v.saturating_add(b as u32);
    }
}

fn put_quantity(mut v: u32, out: &mut Vec<u8>) {
    let mut bytes = [0u8; 5];
    let mut n = 4;
    bytes[n] = (v & 0x7F) as u8;
    while v > 0x7F {
        v >>= 7;
        n -= 1;
        bytes[n] = (v & 0x7F) as u8 | 0x80;
    }
    out.extend(&bytes[n..]);
}

fn convert(data: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(data);
    let mut events = Vec::new();
    let mut time = 0u32;
    let mut end = None;
    let mut notes = [false; 16];
    let (mut patch, mut volume, mut pan) = ([None; 16], [None; 16], [None; 16]);
    let first = |slot: &mut First, time, value| {
        slot.get_or_insert((time, value));
    };
    while end.is_none() && r.remaining() > 0 {
        time = time.saturating_add(delay(&mut r)?);
        let status = r.u8()?;
        let channel = (status & 15) as usize;
        let data = match status >> 4 {
            9 => {
                let (note, velocity) = (r.u8()?, r.u8()?);
                // XMIDI has the length here instead of a second event.
                let length = quantity(&mut r)?;
                notes[channel] = true;
                events.push(Event {
                    time,
                    status,
                    data: vec![note, velocity],
                });
                events.push(Event {
                    time: time.saturating_add(length),
                    status,
                    data: vec![note, 0],
                });
                continue;
            }
            8 | 0xA | 0xE => vec![r.u8()?, r.u8()?],
            0xB => {
                let (controller, value) = (r.u8()?, r.u8()?);
                match controller {
                    7 => first(&mut volume[channel], time, value),
                    10 => first(&mut pan[channel], time, value),
                    _ => {}
                }
                vec![controller, value]
            }
            0xC => {
                let value = r.u8()?;
                if channel == 9 {
                    continue; // drums
                }
                first(&mut patch[channel], time, value);
                vec![value]
            }
            0xD => vec![r.u8()?],
            _ => {
                let kind = if status == 0xFF { Some(r.u8()?) } else { None };
                let len = quantity(&mut r)? as usize;
                let body = r.bytes(len)?;
                match kind {
                    Some(0x2F) => {
                        end = Some(time);
                        continue;
                    }
                    // tempo: the time is already in fixed steps
                    Some(0x51) => continue,
                    _ => {}
                }
                let mut data: Vec<u8> = kind.into_iter().collect();
                put_quantity(len as u32, &mut data);
                data.extend(body);
                data
            }
        };
        events.push(Event { time, status, data });
    }

    let mut out = vec![0, 0xFF, 0x51, 3];
    out.extend(TEMPO);
    // Instrument, volume, position and bank of each channel at the start.
    for channel in (0..16u8).rev() {
        let n = channel as usize;
        let Some((at, instrument)) = patch[n].filter(|_| notes[n]) else {
            continue;
        };
        let near = |f: First, default| match f {
            Some((t, v)) if t.abs_diff(at) <= BIAS => v,
            _ => default,
        };
        let control = 0xB0 | channel;
        out.extend([0, control, 0, 0]);
        out.extend([0, control, 7, near(volume[n], DEFAULT_VOLUME)]);
        out.extend([0, control, 10, near(pan[n], 64)]);
        out.extend([0, 0xC0 | channel, instrument]);
    }

    // Stable: events of the same time keep their order. Notes that would sound
    // beyond the end stop there.
    let last = events.iter().map(|e| e.time).max().unwrap_or(0);
    let end = end.unwrap_or(last);
    events.sort_by_key(|e| e.time.min(end));
    let mut now = 0;
    let mut running = 0;
    for e in &events {
        let time = e.time.min(end);
        put_quantity(time - now, &mut out);
        now = time;
        if e.status != running || e.status >= 0xF0 {
            out.push(e.status);
        }
        running = e.status;
        out.extend(&e.data);
    }
    put_quantity(end - now, &mut out);
    out.extend([0xFF, 0x2F, 0]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(events: &[u8]) -> Vec<u8> {
        let mut body = b"XMIDTIMB\0\0\0\x04\x01\0\x05\x02EVNT".to_vec();
        body.extend((events.len() as u32).to_be_bytes());
        body.extend(events);
        if events.len() % 2 == 1 {
            body.push(0);
        }
        let mut f = b"FORM".to_vec();
        f.extend((body.len() as u32).to_be_bytes());
        f.extend(body);
        f
    }

    const EVENTS: [u8; 24] = [
        0xC1, 5, 0xB1, 7, 100, 0x91, 60, 90, 0x81, 0x00, 0x7F, 0x03, 0x91, 62, 80, 2, 0xFF, 0x51,
        1, 9, 0xFF, 0x2F, 0, 0,
    ];

    #[test]
    fn conversion() {
        let x = XMidi::parse(&track(&EVENTS)).unwrap();
        assert_eq!(x.tracks[0].timbres, [(5, 2)]);
        let m = x.to_midi(0).unwrap();
        let want = [
            &[0, 0xFF, 0x51, 3, 7, 0xA1, 0x20][..],
            &[0, 0xB1, 0, 0, 0, 0xB1, 7, 100, 0, 0xB1, 10, 64, 0, 0xC1, 5],
            &[0, 0xC1, 5, 0, 0xB1, 7, 100],
            &[0, 0x91, 60, 90, 0x81, 0, 60, 0, 2, 62, 80, 0, 62, 0],
            &[0, 0xFF, 0x2F, 0],
        ]
        .concat();
        assert_eq!(m.tracks[0], want);
        assert_eq!(Midi::parse(&m.to_bytes()).unwrap(), m);
        assert!(x.to_midi(1).is_err());
    }

    #[test]
    fn directory_and_damage() {
        let t = track(&EVENTS);
        let mut f = b"FORM\0\0\0\x0EXDIRINFO\0\0\0\x02\x02\0CAT \0\0\0\0XMID".to_vec();
        f.extend(&t);
        f.extend(&t);
        let x = XMidi::parse(&f).unwrap();
        assert_eq!(x.tracks.len(), 2);
        assert_eq!(x.tracks[0], x.tracks[1]);
        for n in 0..f.len() {
            let mut g = f.clone();
            g[n] ^= 0xFF;
            for g in [&f[..n], &g] {
                if let Ok(x) = XMidi::parse(g) {
                    for i in 0..x.tracks.len() {
                        let _ = x.to_midi(i);
                    }
                }
            }
        }
        let m = x.to_midi(0).unwrap().to_bytes();
        for n in 0..m.len() {
            assert!(Midi::parse(&m[..n]).is_err(), "{n}");
        }
    }

    #[test]
    fn quantities() {
        for v in [0, 127, 128, 0x3FFF, 0x4000, 0x0FFF_FFFF] {
            let mut b = Vec::new();
            put_quantity(v, &mut b);
            assert_eq!(quantity(&mut Reader::new(&b)).unwrap(), v);
        }
    }
}
