//! Bink 1 videos (the game's cut-scenes): container, video codec
//! ([`VideoDecoder`]) and audio codec ([`AudioDecoder`]). Written from documented
//! facts about the format; checked against reference output of the game's own
//! files.

mod audio;
mod bits;
mod tables;
mod video;

pub use audio::AudioDecoder;
pub use video::{Frame, VideoDecoder};

use crate::{Error, Result};

#[derive(Clone, Debug)]
pub struct AudioTrack {
    pub id: u32,
    pub sample_rate: u16,
    /// 0x2000 stereo, 0x1000 DCT (else RDFT), 0x4000 16-bit.
    pub flags: u16,
    /// Container revision byte (`b'i'` for the game's files).
    pub revision: u8,
}

/// A parsed Bink file (the whole file is kept in memory).
pub struct Bink {
    data: Vec<u8>,
    pub revision: u8,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub video_flags: u32,
    pub audio: Vec<AudioTrack>,
    /// Frame offsets (bit 0 = keyframe) and the end offset.
    index: Vec<u32>,
}

/// The parts of one frame.
pub struct Packet<'a> {
    /// Per audio track; empty when the track has nothing in this frame.
    pub audio: Vec<&'a [u8]>,
    pub video: &'a [u8],
}

fn u32_at(d: &[u8], o: usize) -> Result<u32> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or(Error::Eof(o))
}

impl Bink {
    pub fn parse(data: Vec<u8>) -> Result<Bink> {
        if data.len() < 44 || &data[..3] != b"BIK" {
            return Err(Error::Invalid("not a Bink 1 file".into()));
        }
        let revision = data[3];
        let frames = u32_at(&data, 8)? as usize;
        let width = u32_at(&data, 20)?;
        let height = u32_at(&data, 24)?;
        let fps_num = u32_at(&data, 28)?;
        let fps_den = u32_at(&data, 32)?;
        let video_flags = u32_at(&data, 36)?;
        let tracks = u32_at(&data, 40)? as usize;
        if width == 0 || height == 0 || width > 7680 || height > 4800 || tracks > 256 {
            return Err(Error::Invalid(format!("Bink: bad header {width}x{height}, {tracks} tracks")));
        }
        let mut o = 44 + tracks * 4;
        let mut audio = Vec::with_capacity(tracks);
        for t in 0..tracks {
            let v = u32_at(&data, o + t * 4)?;
            audio.push(AudioTrack {
                id: 0,
                sample_rate: v as u16,
                flags: (v >> 16) as u16,
                revision,
            });
        }
        o += tracks * 4;
        for (t, a) in audio.iter_mut().enumerate() {
            a.id = u32_at(&data, o + t * 4)?;
        }
        o += tracks * 4;
        let mut index = Vec::with_capacity(frames + 1);
        for i in 0..=frames {
            index.push(u32_at(&data, o + i * 4)?);
        }
        Ok(Bink {
            data,
            revision,
            width,
            height,
            fps_num,
            fps_den,
            video_flags,
            audio,
            index,
        })
    }

    pub fn frame_count(&self) -> usize {
        self.index.len() - 1
    }

    pub fn fps(&self) -> f64 {
        if self.fps_den == 0 {
            25.0
        } else {
            self.fps_num as f64 / self.fps_den as f64
        }
    }

    pub fn keyframe(&self, i: usize) -> bool {
        self.index[i] & 1 != 0
    }

    pub fn packet(&self, i: usize) -> Result<Packet<'_>> {
        let start = (self.index[i] & !1) as usize;
        let end = (self.index[i + 1] & !1) as usize;
        if start > end || end > self.data.len() {
            return Err(Error::Invalid(format!("Bink: bad frame {i} offsets")));
        }
        let f = &self.data[start..end];
        let mut o = 0;
        let mut audio = Vec::with_capacity(self.audio.len());
        for _ in &self.audio {
            let len = u32_at(f, o)? as usize;
            o += 4;
            let p = f.get(o..o + len).ok_or(Error::Eof(start + o))?;
            audio.push(p);
            o += len;
        }
        Ok(Packet {
            audio,
            video: &f[o..],
        })
    }
}
