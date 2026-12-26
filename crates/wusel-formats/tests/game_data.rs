//! Tests against the user's game installation; skipped when it isn't found.

use wusel_formats::{gfx::GfxFile, install, map::MapFile};
use std::path::PathBuf;

fn data() -> Option<PathBuf> {
    let d = install::find();
    match &d {
        // (the Gold Edition has most of its files in archives)
        Some(d) => install::prepare_archives(d),
        None => eprintln!("game data not found (set WUSEL_DATA); skipping"),
    }
    d
}

#[test]
fn campaign_map_parses() {
    let Some(d) = data() else { return };
    let m = MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
    assert!(m.checksum_ok);
    for c in &m.chunks {
        assert!(m.chunk_checksum_ok(c), "chunk {}", c.kind);
        assert_eq!(Some(m.unpack(c).unwrap().len()), c.unpacked_len);
    }
    let g = m.general().unwrap();
    assert_eq!(g.size, 448);
    let land = m.landscape().unwrap();
    assert_eq!(land.tiles.len(), 448 * 448);
}

#[test]
fn sprites_decode() {
    let Some(d) = data() else { return };
    let g = GfxFile::open(&d.join("Gfx"), 5).unwrap();
    assert!(g.len() > 1000);
    let img = g.image(3).unwrap();
    assert!(img.width > 50 && img.height > 50);
    assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
    // a tree: mostly opaque greens somewhere
    assert!(
        img.rgba
            .chunks(4)
            .filter(|p| p[3] == 255 && p[1] > p[0])
            .count()
            > 500
    );
}

/// Smoke is partly see-through where the installation has such pictures, which stay in their
/// file until they are needed.
#[test]
fn smoke_is_see_through() {
    let Some(d) = data() else { return };
    let Ok(smooth) = GfxFile::open_smooth(&d.join("Gfx"), 4) else {
        eprintln!("only plain effects here");
        return;
    };
    let whole = GfxFile::open(&d.join("Gfx"), 4).unwrap();
    for job in [59, 67, 74] {
        let first = smooth.first_frame(job, 0).unwrap();
        for i in [first, first + smooth.frame_count(job, 0) - 1] {
            let (a, b) = (smooth.image(i).unwrap(), whole.image(i).unwrap());
            assert_eq!((a.width, a.height, a.left, a.top), (b.width, b.height, b.left, b.top));
            assert!(a.rgba.chunks(4).any(|p| (1..255).contains(&p[3])), "picture {i} of {job}");
            assert!(smooth.is_smooth() && !whole.is_smooth());
            // for light: dark smoke hides more of what is behind it, white smoke less
            let mut lit = a.clone();
            lit.mixed_as_light();
            for (p, l) in a.rgba.chunks(4).zip(lit.rgba.chunks(4)) {
                let bright = p[..3].iter().map(|&c| u32::from(c)).sum::<u32>() / 3;
                assert!(p[..3] == l[..3] && (p[3] > 0) == (l[3] > 0), "{p:?} {l:?}");
                assert!(bright > 60 || l[3] >= p[3], "{p:?} {l:?}");
                assert!(bright < 200 || l[3] <= p[3], "{p:?} {l:?}");
            }
        }
    }
    assert!(smooth.image(smooth.len()).is_err());
}

/// The arms of the players: a set without jobs has a palette for every picture.
#[test]
fn arms_have_their_own_colours() {
    let Some(d) = data() else { return };
    let g = GfxFile::open(&d.join("Gfx"), 1).unwrap();
    let share = |image: usize, like: fn(&[u8]) -> bool| {
        let img = g.image(image).unwrap();
        let seen: Vec<&[u8]> = img.rgba.chunks(4).filter(|p| p[3] == 255).collect();
        seen.iter().filter(|p| like(p)).count() as f32 / seen.len() as f32
    };
    // the third is a hand on blue, the sixth an animal on red
    assert!(share(4, |p| p[2] > 180 && p[0] < 130) > 0.5);
    assert!(share(10, |p| p[0] > 130 && p[1] < 90 && p[2] < 90) > 0.4);
}

#[test]
fn game_data_loads() {
    use wusel_formats::gamedata::{self, GameData};
    let Some(d) = data() else { return };
    let gd = GameData::load(&d.join("GameData"), false).unwrap();
    let total: usize = gd.buildings.iter().map(|b| b.len()).sum();
    assert_eq!(total, 271);
    let n = &gd.names;
    // Roman small tower: 1 swordsman + 2 bowmen spots
    let tower = &gd.buildings[0][&n.g("BUILDING_GUARDTOWERSMALL")];
    assert_eq!(tower.soldiers.iter().filter(|s| s.top).count(), 2);
    assert_eq!(tower.soldiers.iter().filter(|s| !s.top).count(), 1);
    // residences: settler capacity 10/25/50
    assert_eq!(gd.buildings[0][&n.g("BUILDING_RESIDENCESMALL")].dummy, 10);
    // footprint contains the door
    let saw = &gd.buildings[0][&n.g("BUILDING_SAWMILL")];
    assert!(saw.footprint.cells(saw.hotspot).any(|c| c == saw.door));
    // jobs and settlers
    assert!(
        gd.job(0, n.g("JOB_WOODCUTTER_WORK"))
            .is_some_and(|j| !j.is_empty())
    );
    let sword = &gd.settlers[0][&n.g("SETTLER_SWORDSMAN_01")];
    assert_eq!((sword.health, sword.damage), (100, 10));
    // what the steps of the lists start at the houses, and the smoke of a Roman baker
    assert_eq!(gd.triggers.iter().map(|t| t.len()).collect::<Vec<_>>(), [11, 3, 6, 0, 13]);
    let smoke = gd.triggers[0][&n.t("TRIGGER_BAKER_WORK")].smoke.unwrap();
    assert_eq!((smoke.job, smoke.ticks, smoke.at, smoke.rises), (n.g("EFFECT_SMOKE02"), 84, (61, -57), true));
    let bell = gd.triggers[0][&gamedata::trigger::LOOKOUT].patch.as_ref().unwrap();
    assert_eq!((bell.job, bell.slot), (n.g("BUILDING_LOOKOUTTOWER_MOVEBELL"), 5));
    let miller = gd.job(0, n.g("JOB_MILLER_WORK")).unwrap();
    let wheel: Vec<i32> = miller.iter().map(|n| n.trigger).filter(|t| *t > 0).collect();
    assert_eq!(wheel, [n.t("TRIGGER_START_SLOT5"), n.t("TRIGGER_STOP_SLOT5")]);
    // trees: blocking 1, building 1
    let tree = &gd.objects[&n.g("OBJECT_TREE01A")];
    assert_eq!((tree.blocking, tree.building), (1, 1));
}

/// Whoever has the Gold Edition plays by the same numbers as somebody with the History Edition.
#[test]
fn both_editions_have_the_same_numbers() {
    use wusel_formats::gamedata::GameData;
    let Some(d) = data() else { return };
    let gd = |others: bool| GameData::load(&d.join("GameData"), others).unwrap();
    let (alone, together) = (gd(false), gd(true));
    let n = &alone.names;
    for tribe in [0, 1, 2, 4] {
        assert_eq!(alone.buildings[tribe][&n.g("BUILDING_FISHERHUT")].working_area_radius, 20, "tribe {tribe}");
    }
    assert_eq!(alone.buildings[4][&n.g("BUILDING_HEALERHUT")].explorer_radius, 5);
    let bowmen = |gd: &GameData| [1, 2, 3].map(|l| &gd.settlers[4][&n.g(&format!("SETTLER_BOWMAN_0{l}"))]).map(|s| (s.health, s.damage));
    let (alone, together) = (bowmen(&alone), bowmen(&together));
    assert_eq!((alone.map(|s| s.0), alone[2].1), ([60, 105, 135], 7));
    assert_eq!((together.map(|s| s.0), together[2].1), ([75, 120, 160], 8));
    assert_eq!((alone[0].1, alone[1].1), (together[0].1, together[1].1));
}

#[test]
fn config_parses() {
    use wusel_formats::{cfg::Config, gamedata::Names};
    let Some(d) = data() else { return };
    let names = Names::default();
    let mut c = Config::default();
    for f in ["Balancing", "Magic", "Animals", "Transport"] {
        let t = std::fs::read(install::resolve(&d.join(format!("Config/{f}.cfg")))).unwrap();
        c.load_str(&String::from_utf8_lossy(&t), &names, None);
    }
    assert!(!c.sections.is_empty());
    eprintln!("{:?}", c.sections.keys().collect::<Vec<_>>());
}

#[test]
fn all_sound_effects_decode() {
    use wusel_formats::sound::{SOUND_IDS, SoundBank};
    let Some(d) = data() else { return };
    let bank = SoundBank::open(&d.join("Snd")).unwrap();
    assert_eq!(bank.len(), 301);
    let mut decoded = 0;
    for i in 0..bank.len() {
        if let Some(pcm) = bank.decode(i).unwrap() {
            assert!([8000, 22050, 44100].contains(&pcm.rate), "entry {i}");
            assert!(pcm.channels == 1 || pcm.channels == 2);
            assert!(pcm.samples.len() > 100, "entry {i}");
            decoded += 1;
        }
    }
    assert_eq!(decoded, 299);
    // the id table tiles the 301 entries
    let last = SOUND_IDS.last().unwrap();
    assert_eq!(last.2 as usize + last.3 as usize, 301);
}

#[test]
fn job_sounds_parse() {
    use wusel_formats::{gamedata::Names, sound::parse_job_sounds};
    let Some(d) = data() else { return };
    let names = Names::default();
    let t = std::fs::read(install::resolve(&d.join("GameData/jobSoundList.xml"))).unwrap();
    let list = parse_job_sounds(&String::from_utf8_lossy(&t), &names).unwrap();
    let dig = list
        .iter()
        .find(|j| j.job_part == names.g("D_WORK"))
        .unwrap();
    assert_eq!((dig.sound, dig.frame, dig.random), (4, 5, 100));
    // FA_FEED names an undefined sound → skipped
    assert!(!list.iter().any(|j| j.job_part == names.g("FA_FEED")));
    assert!(list.len() >= 20, "{}", list.len());
}

/// The in-game cursors are cursor resources of the user's exe, or of a library beside it in the
/// Gold Edition.
#[test]
fn exe_cursors_decode() {
    let Some(d) = data() else { return };
    let Some(exe) = install::exe_path(&d) else { return };
    let read = |p: PathBuf| std::fs::read(p).ok();
    let beside = exe.with_file_name("GfxEngine.dll");
    let files: Vec<Vec<u8>> = [exe, beside].into_iter().filter_map(read).collect();
    let all: Vec<_> = files.iter().filter_map(|f| wusel_formats::exe::Pe::parse(f).ok()).collect();
    let pe = all.iter().find(|pe| pe.cursor(101).is_some()).expect("the pointers");
    for (id, hot) in [(101, (9, 5)), (102, (8, 8)), (128, (1, 1)), (143, (28, 26))] {
        let c = pe.cursor(id).unwrap_or_else(|| panic!("cursor {id}"));
        assert_eq!((c.width, c.height), (32, 32));
        assert_eq!(c.hotspot, hot, "cursor {id}");
        let opaque = c.rgba.chunks(4).filter(|p| p[3] == 255).count();
        assert!(opaque > 20 && opaque < 1024, "cursor {id}: {opaque} opaque px");
    }
}

/// The places of the smoke over damaged towers are in the user's exe.
#[test]
fn exe_has_the_smoke_of_towers() {
    let Some(d) = data() else { return };
    let Some(exe) = install::exe_path(&d).and_then(|p| std::fs::read(p).ok()) else {
        return;
    };
    let smoke = wusel_formats::exe::Pe::parse(&exe).unwrap().tower_smoke().expect("the table");
    for (tribe, towers) in smoke.iter().enumerate() {
        for puffs in towers {
            assert!(puffs.iter().all(|p| (p.effect == 0) == (tribe == 3)), "tribe {tribe}: {puffs:?}");
            assert!(puffs.is_sorted_by_key(|p| p.effect), "it gets thicker: {puffs:?}");
        }
    }
}

/// The Blue Byte logo decodes to the reference decoder's (FFmpeg's) exact
/// yuv420p output (FNV-1a of all frames), and its sound decodes.
#[test]
fn bink_video_bit_exact() {
    use wusel_formats::bink::{AudioDecoder, Bink, VideoDecoder};
    let Some(d) = data() else { return };
    let Some(p) = ["Video/BB_Logo.bik", "VIDEO/BB_Logo.bik"].iter().map(|r| d.join(r)).find(|p| p.is_file()) else {
        return;
    };
    let b = Bink::parse(std::fs::read(p).unwrap()).unwrap();
    assert_eq!((b.width, b.height, b.frame_count()), (640, 480, 382));
    let mut v = VideoDecoder::new(&b).unwrap();
    let mut a = AudioDecoder::new(&b.audio[0]).unwrap();
    let mut pcm = Vec::new();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..b.frame_count() {
        let pkt = b.packet(i).unwrap();
        a.decode(pkt.audio[0], &mut pcm).unwrap();
        let f = v.decode(pkt.video).unwrap();
        for pl in 0..3 {
            for &x in f.plane(pl) {
                h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    assert_eq!(h, 0x3b48_3ccb_b339_627d);
    assert_eq!(a.sample_rate(), 48000);
    assert_eq!(pcm.len() / 2, 611_200);
}
