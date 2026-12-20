//! Sound effects: `Snd/0.sil` (offsets) + `Snd/0.snd` (records holding
//! IMA-ADPCM WAV files), and sound ids with random variants.

use crate::{Error, Result, gfx::Index, read_file, reader::Reader};
use std::path::Path;

pub use crate::sound_ids::SOUND_IDS;

/// Decoded PCM sound.
#[derive(Debug, Clone)]
pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    /// Interleaved samples.
    pub samples: Vec<i16>,
}

pub struct SoundBank {
    data: Vec<u8>,
    index: Index,
}

impl SoundBank {
    pub fn open(snd_dir: &Path) -> Result<Self> {
        Ok(Self {
            data: read_file(&snd_dir.join("0.snd"))?,
            index: Index::parse(&read_file(&snd_dir.join("0.sil"))?)?,
        })
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The WAV file stored as entry `i` (None if the entry is empty).
    pub fn wav(&self, i: usize) -> Result<Option<&[u8]>> {
        let off = *self
            .index
            .offsets
            .get(i)
            .ok_or_else(|| Error::Invalid(format!("sound entry {i}")))? as usize;
        if off == 0 {
            return Ok(None);
        }
        let mut r = Reader::at(&self.data, off);
        let kind = r.u32()?;
        let len = r.u32()? as usize;
        if kind != 1 {
            return Err(Error::Invalid(format!(
                "sound entry {i}: record type {kind}"
            )));
        }
        Ok(Some(r.bytes(len)?))
    }

    pub fn decode(&self, i: usize) -> Result<Option<Pcm>> {
        self.wav(i)?.map(decode_wav).transpose()
    }

    /// Entries (first, count) of sound id `id`.
    pub fn variants(id: u16) -> Option<(usize, usize)> {
        SOUND_IDS
            .iter()
            .find(|e| e.0 == id)
            .filter(|e| e.0 != 0)
            .map(|e| (e.2 as usize, e.3 as usize))
    }
}

/// Decode a RIFF/WAVE file with PCM16 or IMA-ADPCM data.
pub fn decode_wav(wav: &[u8]) -> Result<Pcm> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err(Error::Invalid("not a WAV file".into()));
    }
    let mut r = Reader::at(wav, 12);
    let (mut fmt, mut data) = (None, None);
    while r.remaining() >= 8 {
        let id = r.bytes(4)?;
        let len = r.u32()? as usize;
        let body = r.bytes(len.min(r.remaining()))?;
        match id {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        if len % 2 == 1 && r.remaining() > 0 {
            r.u8()?;
        }
    }
    let (fmt, data) = (
        fmt.ok_or(Error::Invalid("WAV without fmt".into()))?,
        data.ok_or(Error::Invalid("WAV without data".into()))?,
    );
    let mut f = Reader::new(fmt);
    let tag = f.u16()?;
    let channels = f.u16()?;
    let rate = f.u32()?;
    f.u32()?;
    let block_align = f.u16()? as usize;
    let samples = match tag {
        1 => data
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect(),
        0x11 => ima_adpcm(data, channels as usize, block_align),
        _ => return Err(Error::Invalid(format!("WAV format {tag:#x}"))),
    };
    Ok(Pcm {
        rate,
        channels,
        samples,
    })
}

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_ADJ: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

struct Channel {
    pred: i32,
    index: i32,
}

impl Channel {
    fn nibble(&mut self, n: u8) -> i16 {
        let step = STEPS[self.index as usize];
        let diff = ((2 * (n & 7) as i32 + 1) * step) >> 3;
        self.pred = if n & 8 != 0 {
            self.pred - diff
        } else {
            self.pred + diff
        }
        .clamp(-32768, 32767);
        self.index = (self.index + INDEX_ADJ[(n & 7) as usize]).clamp(0, 88);
        self.pred as i16
    }
}

/// Microsoft/DVI IMA-ADPCM blocks: per channel a 4-byte header (initial
/// sample, step index), then 4-byte groups of 8 nibbles per channel.
fn ima_adpcm(data: &[u8], channels: usize, block_align: usize) -> Vec<i16> {
    let mut out = Vec::new();
    for block in data.chunks(block_align) {
        if block.len() < 4 * channels {
            break;
        }
        let mut ch: Vec<Channel> = (0..channels)
            .map(|c| {
                let h = &block[4 * c..4 * c + 4];
                Channel {
                    pred: i16::from_le_bytes([h[0], h[1]]) as i32,
                    index: (h[2] as i32).min(88),
                }
            })
            .collect();
        for c in &ch {
            out.push(c.pred as i16);
        }
        let body = &block[4 * channels..];
        for group in body.chunks_exact(4 * channels) {
            let mut frames = vec![[0i16; 8]; channels];
            for (c, chan) in ch.iter_mut().enumerate() {
                for (k, &b) in group[4 * c..4 * c + 4].iter().enumerate() {
                    frames[c][2 * k] = chan.nibble(b & 15);
                    frames[c][2 * k + 1] = chan.nibble(b >> 4);
                }
            }
            for s in 0..8 {
                for f in &frames {
                    out.push(f[s]);
                }
            }
        }
    }
    out
}

/// One entry of `GameData/jobSoundList.xml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobSound {
    /// Settler job part (animation) number.
    pub job_part: i32,
    /// Sound id (> 0).
    pub sound: i32,
    /// Animation frame that plays the sound.
    pub frame: i32,
    /// Chance in percent (absent/0 → 100).
    pub random: i32,
}

/// Parse `jobSoundList.xml`: one sound per job part (the first `<sound>`);
/// unknown job parts and sound names that do not resolve are skipped.
pub fn parse_job_sounds(text: &str, names: &crate::gamedata::Names) -> Result<Vec<JobSound>> {
    let doc = roxmltree::Document::parse(text)
        .map_err(|e| Error::Invalid(format!("jobSoundList.xml: {e}")))?;
    let mut out = Vec::new();
    for job in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("job"))
    {
        let job_part = names.g(job.attribute("id").unwrap_or(""));
        let Some(snd) = job.children().find(|n| n.has_tag_name("sound")) else {
            continue;
        };
        let sound = names.g(snd.attribute("id").unwrap_or(""));
        if job_part <= 0 || sound <= 0 {
            continue;
        }
        let field = |tag: &str| {
            snd.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .map_or(0, crate::gamedata::atoi)
        };
        let random = field("random");
        out.push(JobSound {
            job_part,
            sound,
            frame: field("frame"),
            random: if random <= 0 { 100 } else { random },
        });
    }
    Ok(out)
}
