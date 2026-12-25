//! The game's cut-scenes: Bink files decoded by our own decoder
//! (`wusel_formats::bink`) on a background thread, shown letterboxed in the
//! window, their sound played as a mixer stream. A mouse click or Esc ends
//! a video.

use crate::audio::music::Resampler;
use crate::audio::Audio;
use crate::gpu::Gpu;
use wusel_formats::bink;
use wusel_match::{GameId, files};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Video table: German (`Video\`), English, French (`VideoFR\`).
const NAMES: [(&str, &str, &str); 11] = [
    ("Video/S4.bik", "VideoEN/Vorintro_US.bik", "VideoFR/S4.bik"),
    ("Video/BB_Logo.bik", "Video/BB_Logo.bik", "Video/BB_Logo.bik"),
    ("Video/Intro.bik", "VideoEN/Intro_US.bik", "VideoFR/Intro.bik"),
    ("Video/Cut1.bik", "VideoEN/Cut01.bik", "VideoFR/Cut1.bik"),
    ("Video/Cut2.bik", "VideoEN/Cut02.bik", "VideoFR/Cut2.bik"),
    ("Video/Cut3.bik", "VideoEN/Cut03.bik", "VideoFR/Cut3.bik"),
    ("Video/Extro.bik", "VideoEN/extro_US.bik", "VideoFR/Extro.bik"),
    ("Video/UbiSoft_Logo.bik", "Video/UbiSoft_Logo.bik", "Video/UbiSoft_Logo.bik"),
    ("Video/TroIntro.bik", "VideoEN/TroIntro.bik", "VideoFR/TroIntro.bik"),
    ("Video/TroScen5.bik", "VideoEN/TroScen5.bik", "VideoFR/TroScen5.bik"),
    ("Video/TroExtro.bik", "VideoEN/TroExtro.bik", "VideoFR/TroExtro.bik"),
];

/// What Settlers IV begins with: Ubisoft logo, Blue Byte logo, pre-intro.
const FIRST: [usize; 3] = [7, 1, 0];

/// The film a game begins with. None of them runs by itself: whoever wants to see one asks for it
/// in the menu of its game.
pub enum Intro {
    /// We play these ourselves.
    Ours(Vec<PathBuf>),
    /// In a format that only other programs know.
    Other(PathBuf),
}

/// `None`: this copy of the game has none, or nothing here can show it.
pub fn intro(game: GameId) -> Option<Intro> {
    let folder = files::folder(game)?;
    if game == GameId::S4 {
        let all: Vec<PathBuf> = FIRST.into_iter().filter_map(|i| path(&folder, i)).collect();
        return (!all.is_empty()).then_some(Intro::Ours(all));
    }
    let language = match crate::settings::language().0 {
        1 => "GE",
        2 => "FR",
        _ => "EN",
    };
    let names = match game {
        GameId::S1 => vec!["intro.wmv".into()],
        GameId::S2 => vec![format!("VIDEO/INTRO_{language}.avi"), "VIDEO/INTRO_EN.avi".into(), "VIDEO/INTRO.SMK".into()],
        _ => return None,
    };
    let file = names.iter().find_map(|n: &String| crate::audio::music::find_ci(&folder, n));
    file.filter(|_| !cfg!(target_os = "android")).map(Intro::Other)
}

/// The video file for table index `i` in the current language; falls back
/// to the other folders (the Gold Edition has only `Video\`, in English). A
/// copy of the game that has it in this language goes first.
pub fn path(game_dir: &Path, i: usize) -> Option<PathBuf> {
    let (de, en, fr) = *NAMES.get(i)?;
    let first = match crate::settings::language().0 {
        1 => de,
        2 => fr,
        _ => en,
    };
    let en_in_video = en.replace("VideoEN/", "Video/");
    let copies = wusel_match::lends::films(game_dir, crate::settings::language().0);
    copies.iter().find_map(|copy| [first, en, &en_in_video, de].into_iter().find_map(|rel| crate::audio::music::find_ci(copy, rel)))
}

/// Video before starting campaign mission `mission` (0-based) of `campaign`.
pub fn before_mission(campaign: &str, mission: usize) -> Option<usize> {
    match (campaign.to_ascii_lowercase().as_str(), mission) {
        ("dark", 0) => Some(2),
        ("dark", 2) => Some(3),
        ("dark", 4) => Some(4),
        ("dark", 9) => Some(5),
        ("ao_trojan", 0) => Some(8),
        _ => None,
    }
}

/// Video after winning campaign mission `mission` of `campaign`.
pub fn after_win(campaign: &str, mission: usize) -> Option<usize> {
    match (campaign, mission) {
        ("dark", 11) => Some(6),
        ("AO_trojan", 4) => Some(9),
        ("AO_trojan", 11) => Some(10),
        _ => None,
    }
}

/// Whether videos are shown at all (our setting; the HE's own `Video.cfg`
/// ships with `ShowVideos=0`, so it is not consulted).
pub fn enabled() -> bool {
    crate::settings::get().show_videos && std::env::var_os("WUSEL_NO_VIDEOS").is_none()
}

/// One decoded picture (planes of the Bink frame).
struct Picture {
    index: u32,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

/// Plays a queue of videos.
pub struct Player {
    queue: VecDeque<PathBuf>,
    cur: Option<Playing>,
    gfx: Option<Gfx>,
}

struct Playing {
    width: u32,
    height: u32,
    fps: f64,
    frames: u32,
    start: Instant,
    rx: Receiver<Picture>,
    /// Next decoded picture, waiting for its time.
    next: Option<Picture>,
    shown: Option<u32>,
    done: bool,
    stream: Option<u64>,
}

impl Player {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Player {
            queue: paths.into(),
            cur: None,
            gfx: None,
        }
    }

    /// Queue the table videos `ids` (missing files are left out); None when
    /// videos are off or none exists.
    pub fn of(game_dir: &Path, ids: &[usize]) -> Option<Self> {
        if !enabled() {
            return None;
        }
        let v: Vec<PathBuf> = ids.iter().filter_map(|&i| path(game_dir, i)).collect();
        (!v.is_empty()).then(|| Player::new(v))
    }

    /// End the current video (click / Esc); the next queued one follows.
    pub fn skip(&mut self, audio: &mut Audio) {
        if let Some(p) = self.cur.take() {
            if let Some(id) = p.stream {
                audio.stop_stream(id);
            }
        }
    }

    /// Stop everything.
    #[allow(dead_code)]
    pub fn stop(&mut self, audio: &mut Audio) {
        self.queue.clear();
        self.skip(audio);
    }

    /// Advance; false once all videos are over.
    pub fn update(&mut self, audio: &mut Audio) -> bool {
        loop {
            if let Some(p) = self.cur.as_mut() {
                if !p.done {
                    return true;
                }
                self.skip(audio);
            }
            let Some(path) = self.queue.pop_front() else {
                return false;
            };
            match open(&path, audio) {
                Ok(p) => self.cur = Some(p),
                Err(e) => log::warn!("video {}: {e:#}", path.display()),
            }
        }
    }

    /// Draw the current picture into `view` (`w`×`h`), letterboxed.
    pub fn render(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, view: &wgpu::TextureView, w: u32, h: u32) {
        let gfx = self.gfx.get_or_insert_with(|| Gfx::new(gpu, format));
        let mut have = false;
        if let Some(p) = self.cur.as_mut() {
            let due = (p.start.elapsed().as_secs_f64() * p.fps) as u32;
            let mut latest = None;
            loop {
                if p.next.is_none() {
                    match p.rx.try_recv() {
                        Ok(pic) => p.next = Some(pic),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            if p.shown.map_or(0, |s| s + 1) >= p.frames || due >= p.frames {
                                p.done = true;
                            }
                            // a broken file: end when its time is up
                            if due as f64 > p.frames as f64 + p.fps {
                                p.done = true;
                            }
                            break;
                        }
                    }
                }
                if p.next.as_ref().is_some_and(|n| n.index <= due) {
                    latest = p.next.take();
                } else {
                    break;
                }
            }
            if let Some(pic) = latest {
                gfx.upload(gpu, p.width, p.height, &pic);
                p.shown = Some(pic.index);
            }
            if p.shown.is_some_and(|s| s + 1 >= p.frames) && due >= p.frames {
                p.done = true;
            }
            have = p.shown.is_some();
        }
        gfx.draw(gpu, view, w, h, have);
    }
}

/// Debug (`WUSEL_VIDEO_SHOT=<file or table index>:<frame>` with `--shot`):
/// decode up to `frame` and draw it like the player does.
pub fn shot(gpu: &Gpu, format: wgpu::TextureFormat, spec: &str, view: &wgpu::TextureView, w: u32, h: u32) -> anyhow::Result<()> {
    let (file, frame) = spec.rsplit_once(':').unwrap_or((spec, "0"));
    if let Some(secs) = frame.strip_prefix("play") {
        // the real player for `secs` seconds (threads, timing, end)
        let dir = wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("no game data"))?;
        let mut audio = Audio::new(&dir, 0);
        let mut p = Player::new(vec![PathBuf::from(file)]);
        let t0 = Instant::now();
        let mut draws = 0;
        while p.update(&mut audio) && t0.elapsed().as_secs_f64() < secs.parse::<f64>()? {
            p.render(gpu, format, view, w, h);
            draws += 1;
            std::thread::sleep(Duration::from_millis(15));
        }
        let shown = p.cur.as_ref().and_then(|c| c.shown);
        log::info!("video: {draws} draws in {:.2?}, last frame shown {shown:?}, done {}", t0.elapsed(), p.cur.is_none());
        return Ok(());
    }
    let frame: usize = frame.parse()?;
    let path = match file.parse::<usize>() {
        Ok(i) => {
            let dir = wusel_formats::install::find().ok_or_else(|| anyhow::anyhow!("no game data"))?;
            self::path(&dir, i).ok_or_else(|| anyhow::anyhow!("video {i} not found"))?
        }
        Err(_) => PathBuf::from(file),
    };
    let b = bink::Bink::parse(std::fs::read(&path)?)?;
    let mut dec = bink::VideoDecoder::new(&b)?;
    let mut pic = None;
    for i in 0..=frame.min(b.frame_count().saturating_sub(1)) {
        let f = dec.decode(b.packet(i)?.video)?;
        if i == frame.min(b.frame_count() - 1) {
            pic = Some(Picture {
                index: i as u32,
                y: f.plane(0).to_vec(),
                u: f.plane(1).to_vec(),
                v: f.plane(2).to_vec(),
            });
        }
    }
    let mut gfx = Gfx::new(gpu, format);
    if let Some(p) = &pic {
        gfx.upload(gpu, b.width, b.height, p);
    }
    gfx.draw(gpu, view, w, h, pic.is_some());
    Ok(())
}

fn open(path: &Path, audio: &mut Audio) -> anyhow::Result<Playing> {
    let data = std::fs::read(path)?;
    let file = bink::Bink::parse(data)?;
    let (width, height) = (file.width, file.height);
    let fps = file.fps();
    let frames = file.frame_count() as u32;
    let rate = audio.device_rate();
    let track = file.audio.first().cloned().filter(|_| rate.is_some());
    let (atx, arx) = sync_channel::<Vec<f32>>(64);
    let stream = track.as_ref().and_then(|_| audio.play_stream(arx));
    let (tx, rx) = sync_channel::<Picture>(6);
    let name = path.display().to_string();
    std::thread::Builder::new()
        .name("video".into())
        .spawn(move || {
            let mut video = match bink::VideoDecoder::new(&file) {
                Ok(v) => v,
                Err(e) => {
                    log::warn!("video {name}: {e:#}");
                    return;
                }
            };
            let mut adec = track.as_ref().and_then(|t| bink::AudioDecoder::new(t).ok());
            let mut res = adec
                .as_ref()
                .map(|a| Resampler::new(a.sample_rate(), rate.unwrap_or(48000)));
            let mut audio_ok = stream.is_some();
            let mut pcm = Vec::new();
            let mut out = Vec::new();
            for i in 0..file.frame_count() {
                let pkt = match file.packet(i) {
                    Ok(p) => p,
                    Err(e) => {
                        log::warn!("video {name} frame {i}: {e:#}");
                        return;
                    }
                };
                if let (Some(a), Some(r), true) = (adec.as_mut(), res.as_mut(), audio_ok) {
                    if let Some(data) = pkt.audio.first() {
                        pcm.clear();
                        if let Err(e) = a.decode(data, &mut pcm) {
                            log::warn!("video {name} audio {i}: {e:#}");
                        }
                        let stereo: Vec<f32> = if a.channels() == 1 {
                            pcm.iter().flat_map(|&s| [s, s]).collect()
                        } else {
                            std::mem::take(&mut pcm)
                        };
                        out.clear();
                        r.process(&stereo, &mut out);
                        pcm = stereo;
                        if !out.is_empty() && atx.send(std::mem::take(&mut out)).is_err() {
                            audio_ok = false;
                        }
                    }
                }
                let frame = match video.decode(pkt.video) {
                    Ok(f) => f,
                    Err(e) => {
                        log::warn!("video {name} frame {i}: {e:#}");
                        return;
                    }
                };
                let pic = Picture {
                    index: i as u32,
                    y: frame.plane(0).to_vec(),
                    u: frame.plane(1).to_vec(),
                    v: frame.plane(2).to_vec(),
                };
                if tx.send(pic).is_err() {
                    return;
                }
            }
        })?;
    Ok(Playing {
        width,
        height,
        fps,
        frames,
        start: Instant::now() + Duration::from_millis(40),
        rx,
        next: None,
        shown: None,
        done: frames == 0,
        stream,
    })
}

const SHADER: &str = r#"
@group(0) @binding(0) var ty: texture_2d<f32>;
@group(0) @binding(1) var tu: texture_2d<f32>;
@group(0) @binding(2) var tv: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Out;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    // BT.601, limited range
    let y = (textureSample(ty, samp, i.uv).r - 16.0 / 255.0) * (255.0 / 219.0);
    let u = (textureSample(tu, samp, i.uv).r - 128.0 / 255.0) * (255.0 / 224.0);
    let v = (textureSample(tv, samp, i.uv).r - 128.0 / 255.0) * (255.0 / 224.0);
    let rgb = clamp(vec3<f32>(y + 1.402 * v, y - 0.344136 * u - 0.714136 * v, y + 1.772 * u),
        vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(to_linear(rgb), 1.0);
}
"#;

struct Gfx {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    tex: Option<([wgpu::Texture; 3], wgpu::BindGroup, (u32, u32))>,
}

impl Gfx {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let dev = &gpu.device;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("video"),
            source: wgpu::ShaderSource::Wgsl(if format.is_srgb() {
                SHADER.into()
            } else {
                SHADER.replace("to_linear(rgb)", "rgb").into()
            }),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("video"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("video"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("video"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("video"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Gfx {
            pipeline,
            layout,
            sampler,
            tex: None,
        }
    }

    fn upload(&mut self, gpu: &Gpu, w: u32, h: u32, pic: &Picture) {
        let (cw, ch) = (w / 2, h / 2);
        if self.tex.as_ref().is_none_or(|t| t.2 != (w, h)) {
            let mk = |w: u32, h: u32| {
                gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("video plane"),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            };
            let t = [mk(w, h), mk(cw, ch), mk(cw, ch)];
            let views: Vec<_> = t.iter().map(|t| t.create_view(&Default::default())).collect();
            let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("video"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.tex = Some((t, bg, (w, h)));
        }
        let (t, _, _) = self.tex.as_ref().unwrap();
        for (tex, (data, pw, ph)) in t
            .iter()
            .zip([(&pic.y, w, h), (&pic.u, cw, ch), (&pic.v, cw, ch)])
        {
            if data.len() < (pw * ph) as usize {
                continue;
            }
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pw),
                    rows_per_image: Some(ph),
                },
                wgpu::Extent3d {
                    width: pw,
                    height: ph,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    fn draw(&self, gpu: &Gpu, view: &wgpu::TextureView, w: u32, h: u32, have: bool) {
        let mut enc = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("video") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let (true, Some((_, bg, (vw, vh)))) = (have, self.tex.as_ref()) {
                let (x, y, sw, sh) = letterbox(*vw, *vh, w, h);
                pass.set_viewport(x, y, sw, sh, 0.0, 1.0);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        gpu.queue.submit([enc.finish()]);
    }
}

/// The largest rectangle with the video's aspect, centred in `w`×`h`.
fn letterbox(vw: u32, vh: u32, w: u32, h: u32) -> (f32, f32, f32, f32) {
    let s = (w as f32 / vw.max(1) as f32).min(h as f32 / vh.max(1) as f32);
    let (sw, sh) = (vw as f32 * s, vh as f32 * s);
    (((w as f32 - sw) / 2.0).floor(), ((h as f32 - sh) / 2.0).floor(), sw, sh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_centres() {
        assert_eq!(letterbox(640, 480, 1920, 1080), (240.0, 0.0, 1440.0, 1080.0));
        assert_eq!(letterbox(640, 480, 640, 480), (0.0, 0.0, 640.0, 480.0));
    }

    #[test]
    fn campaign_videos() {
        assert_eq!(before_mission("dark", 0), Some(2));
        assert_eq!(after_win("AO_trojan", 11), Some(10));
        assert_eq!(before_mission("roman", 0), None);
    }
}
