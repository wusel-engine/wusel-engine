// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player hands us: a file, an archive or a folder. Its files say
//! what it is ([`crate::recognise`]). Files are copied to our own folders with
//! a note where they are from; a folder may stay where it is and is only
//! watched. The player's own things are read and never changed.

use crate::download::Watch;
use crate::entry::{Entry, Index, Kind, Unlock, Words, short};
use crate::error::{Error, Result};
use crate::facts::{self, game_name};
use crate::index::{self, OWN};
use crate::kept::Watched;
use crate::known::{self, Known, Sort};
use crate::recognise::{self, Graphics, Seen, What, files_in};
use crate::store::{self, Check, Content, Folders, Installed, InstalledMap, SIDECAR, Work, stem};
use crate::unpack::{self, ENDINGS, FileKind, Limits, MAP_ENDINGS, Pick, Unpacked, has_ending};
use crate::{kept, names};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use wusel_match::GameId;

/// Something the player hands over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Order {
    /// A file or a folder.
    pub path: PathBuf,
    /// Id of the known source from whose entry it was handed over.
    pub source: Option<String>,
    /// Of a folder: make a copy instead of watching it.
    pub copy: bool,
}

/// What it was, and what became of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Got {
    pub what: What,
    /// What is installed now; those of the list have credits and page.
    pub ids: Vec<String>,
    /// Id of the known source, if it is from one.
    pub source: Option<String>,
    pub maps: usize,
    /// Where a game or graphics are: in the player's folder or in ours.
    pub folder: Option<PathBuf>,
    /// The player's folder, which is watched from now on.
    pub watched: Option<Watched>,
    /// Archives in a watched folder, which were not opened.
    pub closed: usize,
}

/// Something in the player's downloads that we could take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub what: What,
    pub source: Option<String>,
    /// Of a single map: `s1` … `wl`.
    pub game: Option<String>,
    /// Of a file.
    pub bytes: u64,
    /// To know a file again (`Library::has`); empty for a folder.
    pub number: String,
}

/// Collections with more maps than this are only read at their beginnings:
/// the list of maps reads the rest when somebody looks at one.
const MANY: usize = 60;

/// The parts of the library that taking over needs.
pub(crate) struct Hand<'a> {
    pub folders: &'a Folders,
    pub check: &'a Check,
    pub glance: &'a Check,
    pub index: &'a Index,
    /// The same with what the collections say.
    pub all: &'a Index,
    pub watch: &'a Watch<'a>,
    /// Now the maps are being read.
    pub checking: &'a dyn Fn(),
}

/// What is known before anything is unpacked.
struct Parcel<'a> {
    name: String,
    /// To know it again; of a folder, from its path.
    hash: String,
    source: Option<&'a Known>,
    seen: Seen,
}

impl Hand<'_> {
    pub fn take(&self, order: &Order) -> Result<Got> {
        let path = &order.path;
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if path.metadata()?.is_dir() {
            return self.folder(order, name);
        }
        let low = name.to_ascii_lowercase();
        match unpack::kind_of(path)? {
            FileKind::Zip if !has_ending(&name, &["wmf"]) => self.archive(order, name),
            FileKind::Foreign(crate::error::Foreign::SevenZip) | FileKind::Setup => self.archive(order, name),
            _ if recognise::is_ground(&low) || recognise::is_s3_graphics(&low) => {
                let seen = recognise::look(&[&low]).ok_or(Error::Unknown)?;
                let parcel = self.parcel(order, name.clone(), facts::number_of(path)?, &[&name], seen);
                let work = self.folders.work(Kind::Data)?;
                let files = vec![copy_one(path, &name, work.path(), low, Limits::MAPS)?];
                self.data(parcel, work, files)
            }
            // (people choose one of the two files of a CD, and it needs both)
            FileKind::Other if recognise::is_disc(&name) => {
                let folder = path.parent().filter(|f| !f.as_os_str().is_empty()).ok_or(Error::Unknown)?;
                self.disc(order, folder)
            }
            FileKind::Other if recognise::is_font(&low) => {
                let mut head = [0; 12];
                fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).map_err(|_| Error::Unknown)?;
                if &head[..4] != b"RIFF" || &head[8..] != b"sfbk" {
                    return Err(Error::Unknown);
                }
                let seen = Seen { what: What::Instruments, at: String::new() };
                let parcel = self.parcel(order, name.clone(), facts::number_of(path)?, &[&name], seen);
                let work = self.folders.work(Kind::Data)?;
                let files = vec![copy_one(path, &name, work.path(), unpack::safe_path(&name), Limits::LARGE)?];
                self.data(parcel, work, files)
            }
            FileKind::Other if !has_ending(&name, &ENDINGS) => Err(Error::Unknown),
            _ => {
                let work = self.folders.work(Kind::Map)?;
                let content = store::unfold(&work, path, &name, None, Limits::MAPS, self.watch)?;
                let seen = Seen { what: What::Maps, at: String::new() };
                let parcel = self.parcel(order, name.clone(), facts::sha256_of(path)?, &[&name], seen);
                self.maps(parcel, work, content.files)
            }
        }
    }

    fn parcel<'k, S: AsRef<str>>(&self, order: &Order, name: String, hash: String, inside: &[S], seen: Seen) -> Parcel<'k> {
        let only = if let What::Graphics(g) = seen.what { g.source() } else { None };
        // somebody may well hand over a map from the entry of the graphics
        let fits = |k: &&Known| match seen.what {
            What::Graphics(g) => k.kind == Sort::Pictures && g.fits(k),
            What::Game(_) => false,
            What::Music | What::Instruments => k.kind == Sort::Sounds,
            _ => !matches!(k.kind, Sort::Pictures | Sort::Sounds),
        };
        let from = only.or(order.source.as_deref()).and_then(known::find).filter(fits);
        let source = from.or_else(|| known::recognise(&name, Some(&hash), inside.iter().map(AsRef::as_ref)).filter(fits));
        Parcel { name, hash, source, seen }
    }

    fn archive(&self, order: &Order, name: String) -> Result<Got> {
        let path = &order.path;
        let names: Vec<String> = unpack::list(path, Limits::LARGE)?.into_iter().map(|f| f.name).collect();
        let seen = recognise::look(&names).ok_or(Error::Unknown)?;
        let parcel = self.parcel(order, name, facts::number_of(path)?, &names, seen);
        match parcel.seen.what {
            What::AddOn => Err(Error::AddOn),
            What::Maps | What::Archives => {
                let work = self.folders.work(Kind::Map)?;
                let pick = |f: &str| belongs(parcel.source, f, true).then(|| f.to_string());
                let mut files = unpack::unpack_as(path, work.path(), Pick::Pack(&pick), Limits::PACKS, self.watch)?;
                self.open_inner(&work, &mut files)?;
                self.maps(parcel, work, files)
            }
            What::Game(_) | What::Graphics(_) | What::Music | What::Instruments => {
                let work = self.work(&parcel.seen.what)?;
                let first = names.iter().find(|n| is_picture(n)).map_or("", |n| store::before(n));
                let pick = |f: &str| wanted(&parcel.seen, first, f);
                let files = unpack::unpack_as(path, work.path(), Pick::Named(&pick), Limits::LARGE, self.watch)?;
                self.data(parcel, work, files)
            }
        }
    }

    /// The folder with the image of a CD. What else is in it, such as all of somebody's
    /// downloads, is no matter; if it is the game, it is the game.
    fn disc(&self, order: &Order, folder: &Path) -> Result<Got> {
        self.is_not_ours(folder)?;
        let order = Order { path: folder.to_path_buf(), ..order.clone() };
        let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let Some(Seen { what: What::Game(_), at }) = recognise::look(&files_in(folder, &[]))
            && at.is_empty()
        {
            return self.folder(&order, name);
        }
        let beside: Vec<String> = store::entries(folder).iter().filter_map(|p| p.file_name()?.to_str().map(String::from)).filter(|n| recognise::is_disc(n)).collect();
        let seen = recognise::look(&beside).ok_or(Error::Unknown)?;
        self.folder_of(&order, name, beside, seen)
    }

    fn folder(&self, order: &Order, name: String) -> Result<Got> {
        self.is_not_ours(&order.path)?;
        let names = files_in(&order.path, &[]);
        let seen = recognise::look(&names).ok_or(Error::Unknown)?;
        self.folder_of(order, name, names, seen)
    }

    /// For data: on the disk where it will be.
    fn work(&self, what: &What) -> Result<Work> {
        if let What::Graphics(g) = what { self.folders.work_for_graphics(*g) } else { self.folders.work(Kind::Data) }
    }

    fn is_not_ours(&self, folder: &Path) -> Result<()> {
        let folder = folder.canonicalize()?;
        let ours = [&self.folders.maps, &self.folders.data].into_iter().any(|own| own.canonicalize().is_ok_and(|own| folder.starts_with(own)));
        if ours { Err(Error::AlreadyHere) } else { Ok(()) }
    }

    /// `names`: the files in it that count.
    fn folder_of(&self, order: &Order, name: String, names: Vec<String>, seen: Seen) -> Result<Got> {
        // (the path as the player gave it: Windows' other form of it does not
        // please everybody)
        let folder = &order.path;
        let place = facts::hex(&<sha2::Sha256 as sha2::Digest>::digest(folder.to_string_lossy().as_bytes()));
        let parcel = self.parcel(order, name, place, &names, seen);
        let source = parcel.source.map(|k| k.id.clone());
        let got = |what, maps| Got { what, ids: Vec::new(), source: source.clone(), maps, folder: None, watched: None, closed: 0 };
        let watched = |what: &str, game: &str, folder: PathBuf| Watched {
            folder,
            source: source.clone().unwrap_or(OWN.into()),
            what: what.into(),
            game: game.into(),
            added: crate::update::now(),
        };
        let copy = |of: &dyn Fn(&str) -> Option<String>, work: Work, limits| -> Result<(Work, Vec<Unpacked>)> {
            let files = self.copy(folder, &names, of, work.path(), limits)?;
            Ok((work, files))
        };
        match parcel.seen.what {
            What::AddOn => Err(Error::AddOn),
            // a game stays where it is
            What::Game(_) => Ok(Got { folder: Some(folder.join(&parcel.seen.at)), ..got(parcel.seen.what, 0) }),
            What::Graphics(g) if !order.copy => {
                let first = names.iter().find(|n| is_picture(n)).map_or("", |n| store::before(n));
                let at = folder.join(if matches!(g, Graphics::Ground | Graphics::S3) { first } else { &parcel.seen.at });
                let watched = watched(g.word(), game_name(g.game()), at.clone());
                Ok(Got { folder: Some(at), watched: Some(watched), ..got(parcel.seen.what, 0) })
            }
            What::Music | What::Instruments if !order.copy => {
                let at = folder.join(&parcel.seen.at);
                let what = if parcel.seen.what == What::Music { kept::MUSIC } else { kept::INSTRUMENTS };
                let watched = watched(what, game_name(GameId::S2), at.clone());
                Ok(Got { folder: Some(at), watched: Some(watched), ..got(parcel.seen.what, 0) })
            }
            What::Graphics(_) | What::Music | What::Instruments => {
                let first = names.iter().find(|n| is_picture(n)).map_or("", |n| store::before(n));
                let (work, files) = copy(&|f| wanted(&parcel.seen, first, f), self.work(&parcel.seen.what)?, Limits::LARGE)?;
                self.data(parcel, work, files)
            }
            What::Maps if !order.copy => {
                let maps = names.iter().filter(|f| belongs(parcel.source, f, false) && has_ending(f, &MAP_ENDINGS)).count();
                let closed = names.iter().filter(|f| has_ending(f, &ARCHIVES)).count();
                Ok(Got { watched: Some(watched(kept::MAPS, "", folder.clone())), closed, ..got(What::Maps, maps) })
            }
            What::Maps | What::Archives => {
                let safe = |f: &str| belongs(parcel.source, f, true).then(|| unpack::safe_path(f));
                let (work, mut files) = copy(&safe, self.folders.work(Kind::Map)?, Limits::PACKS)?;
                self.open_inner(&work, &mut files)?;
                self.maps(parcel, work, files)
            }
        }
    }

    /// Copies what `of` gives a name to.
    fn copy(&self, folder: &Path, names: &[String], of: &dyn Fn(&str) -> Option<String>, to: &Path, limits: Limits) -> Result<Vec<Unpacked>> {
        let mut wanted: Vec<(&String, String, u64)> = Vec::new();
        for was in names {
            if let Some(name) = of(was) {
                wanted.push((was, name, folder.join(was).metadata()?.len()));
            }
        }
        let all: u64 = wanted.iter().map(|w| w.2).sum();
        if wanted.len() > limits.files || all > limits.bytes {
            return Err(Error::TooLarge);
        }
        let (mut out, mut taken, mut done) = (Vec::new(), HashSet::new(), 0);
        for (was, name, bytes) in wanted {
            self.watch.check()?;
            let name = free_name(name, &mut taken);
            out.push(copy_one(&folder.join(was), was, to, name, limits)?);
            done += bytes;
            (self.watch.progress)(done, all);
        }
        Ok(out)
    }

    /// Collections are often archives in an archive. Those in it get a folder
    /// each; an archive in these stays closed. A broken one costs only itself.
    fn open_inner(&self, work: &Work, files: &mut Vec<Unpacked>) -> Result<()> {
        let inner: Vec<Unpacked> = files.extract_if(.., |f| has_ending(&f.name, &ARCHIVES)).collect();
        let mut left = Limits::PACKS;
        left.bytes -= files.iter().map(|f| f.bytes).sum::<u64>().min(left.bytes);
        let mut taken: HashSet<String> = files.iter().map(|f| store::before(&f.name).to_string()).collect();
        for f in inner {
            self.watch.check()?;
            let archive = work.path().join(&f.name);
            let folder = free_name(format!("{}{}/", store::before(&f.name), stem(&f.name)), &mut taken);
            let to = work.path().join(&folder);
            fs::create_dir_all(&to)?;
            let quiet = Watch { stop: self.watch.stop, progress: &|_, _| {} };
            let limits = Limits { files: left.files.min(5000), ..left };
            let pick = |f: &str| belongs(None, f, false).then(|| f.to_string());
            match unpack::unpack_as(&archive, &to, Pick::Pack(&pick), limits, &quiet) {
                Ok(new) => {
                    left.bytes -= new.iter().map(|n| n.bytes).sum::<u64>().min(left.bytes);
                    left.files -= new.len().min(left.files);
                    let only = new.iter().filter(|n| has_ending(&n.name, &MAP_ENDINGS)).count() == 1;
                    files.extend(new.into_iter().map(|n| Unpacked {
                        name: format!("{folder}{}", n.name),
                        // the site often gave the map its number, the archive its title
                        was: if only && has_ending(&n.name, &MAP_ENDINGS) && stem(&n.was).len() < 4 { f.was.clone() } else { n.was },
                        ..n
                    }));
                }
                Err(e @ (Error::Stopped | Error::DiskFull | Error::NoRoom { .. } | Error::Disk(_))) => return Err(e),
                Err(e) => {
                    log::info!("{}: {e}", f.was);
                    fs::remove_dir_all(&to)?;
                }
            }
            fs::remove_file(&archive)?;
        }
        Ok(())
    }

    /// Maps from an archive or a folder of any kind. What the list knows gets
    /// its entry from there; the rest stays together, by game.
    fn maps(&self, parcel: Parcel, work: Work, files: Vec<Unpacked>) -> Result<Got> {
        (self.checking)();
        let mut content = Content { files };
        let many = content.files.iter().filter(|f| has_ending(&f.name, &MAP_ENDINGS)).count() > MANY;
        let maps = store::check_maps(&work, &mut content, if many { self.glance } else { self.check }, self.watch.stop)?;
        let number = maps.len();

        let whole = by_hash(self.index, &parcel.hash);
        let campaign = parcel.source.is_some_and(|k| k.kind == Sort::Campaign);
        let mut groups: BTreeMap<(Option<&str>, String), Vec<InstalledMap>> = BTreeMap::new();
        for m in maps {
            // (a whole collection stays together; one map of it has its own name)
            let one = || by_hash(self.all, &m.sha256).filter(|_| number == 1);
            let entry = whole.or_else(|| if campaign { None } else { of_list(self.index, &m).or_else(one) });
            let game = if entry.is_some() { String::new() } else { m.facts.game.clone() };
            groups.entry((entry.map(|e| e.id.as_str()), game)).or_default().push(m);
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        // Those nobody knows come last, the most of them at the very end:
        // they also get what is left, such as the texts of a campaign.
        groups.sort_by_key(|((id, _), maps)| (id.is_none(), maps.len()));
        let put = |work: Work, mut files: Vec<Unpacked>, id: Option<&str>, mut maps: Vec<InstalledMap>| -> Result<String> {
            let entry = id.and_then(|id| self.all.get(id)).cloned().unwrap_or_else(|| self.own_entry(&parcel, &maps));
            let version = version_of(&entry, &parcel.hash, &maps);
            if !campaign {
                let title = id.filter(|_| maps.len() == 1 && entry.kind == Kind::Map).map(|_| entry.title.show(wusel_catalog::Language::English));
                read_well(&work, &mut files, &mut maps, title)?;
            }
            let new = store::install(self.folders, work, &entry, &version, &Content { files }, maps)?;
            if id.is_none() && parcel.source.is_some() {
                self.replace(&new);
            }
            Ok(new.entry.id)
        };
        let last = groups.pop();
        let mut ids = Vec::new();
        for ((id, _), maps) in groups {
            let own = self.folders.work(Kind::Map)?;
            let files = move_maps(&work, &own, &maps, &mut content)?;
            ids.push(put(own, files, id, maps)?);
        }
        if let Some(((id, _), maps)) = last {
            ids.push(put(work, content.files, id, maps)?);
        }
        let source = parcel.source.map(|k| k.id.clone());
        Ok(Got { what: What::Maps, ids, source, maps: number, folder: None, watched: None, closed: 0 })
    }

    /// A game or graphics, prepared in a work folder.
    fn data(&self, parcel: Parcel, work: Work, files: Vec<Unpacked>) -> Result<Got> {
        let (game, what) = match parcel.seen.what {
            What::Game(g) => (g, "game"),
            What::Graphics(g) => (g.game(), g.word()),
            What::Music => (GameId::S2, kept::MUSIC),
            What::Instruments => (GameId::S2, kept::INSTRUMENTS),
            _ => return Err(Error::Unknown),
        };
        if files.is_empty() {
            return Err(Error::Unknown);
        }
        let mut entry = own_words(&parcel, &parcel.name);
        entry.game = game_name(game).into();
        entry.id = format!("{}/{}/{}-{}", entry.game, entry.source, slug(&parcel.name), &parcel.hash[..6]);
        entry.kind = Kind::Data;
        entry.unlocks = vec![Unlock { what: what.into(), count: 0 }];
        let new = store::install(self.folders, work, &entry, &short(&parcel.hash), &Content { files }, Vec::new())?;
        let source = parcel.source.map(|k| k.id.clone());
        Ok(Got { what: parcel.seen.what, ids: vec![new.entry.id], source, maps: 0, folder: Some(new.folder), watched: None, closed: 0 })
    }

    /// For maps nobody knows by themselves. The number in the id keeps two
    /// files with the same name apart, and the same file is the same entry
    /// when added again. A collection of a known source has none, so that its
    /// newer version takes the place of the older one.
    fn own_entry(&self, parcel: &Parcel, maps: &[InstalledMap]) -> Entry {
        let only = if let [m] = maps { Some(&m.facts) } else { None };
        let game = maps.first().map_or("s4", |m| m.facts.game.as_str());
        let title = only.and_then(|f| f.title.clone()).unwrap_or_else(|| stem(&parcel.name));
        let mut e = own_words(parcel, &title);
        e.game = game.into();
        e.id = format!("{game}/{}/{}", e.source, slug(&parcel.name));
        if parcel.source.is_none() || !self.is_newer(&e.id, maps) {
            e.id = format!("{}-{}", e.id, &parcel.hash[..6]);
        }
        if let Some(f) = only {
            if let Some(a) = f.author.as_deref().map(|a| index::clean(a, 80)).filter(|a| !a.is_empty()) {
                (e.authors, e.authors_from) = (vec![a], "file".into());
            }
            (e.width, e.height, e.players, e.land) = (f.width, f.height, f.players, f.land);
            (e.single_player, e.coop, e.scripted) = (f.single_player, f.coop, f.scripted);
            e.needs = f.needs.clone().into_iter().collect();
        }
        e
    }

    /// Nothing is there under this id, or something that is mostly the same.
    fn is_newer(&self, id: &str, maps: &[InstalledMap]) -> bool {
        // (older releases kept the names in small letters)
        let plain = |m: &InstalledMap| unpack::safe_path(&m.file);
        let new: HashSet<String> = maps.iter().map(plain).collect();
        let old = store::entries(&self.folders.maps.join(id));
        old.iter().filter_map(|v| store::read(v).ok()).all(|o| 2 * o.maps.iter().filter(|m| new.contains(&plain(m))).count() >= o.maps.len())
    }

    fn replace(&self, new: &Installed) {
        for folder in store::entries(&self.folders.maps.join(&new.entry.id)) {
            if folder != new.folder
                && let Some(e) = store::read(&folder).and_then(|old| self.folders.remove(&old)).err()
            {
                log::warn!("{}: {e}", folder.display());
            }
        }
    }
}

pub(crate) const ARCHIVES: [&str; 2] = ["zip", "7z"];
/// The folders of the HD graphics that are read: their pictures, films, pointers and settings.
pub const HD_PARTS: [&str; 5] = ["paks", "paks-lite", "movies", "cursor", "settings"];
/// Folders of The Settlers II 10th Anniversary that nobody reads: more than half of it. (`scripts` stays: smoke and
/// dust are described there.)
const TENTH_REST: [&str; 4] = ["sound", "video", "language", "editor"];

/// Is it a file that a collection of maps needs?
fn belongs(source: Option<&Known>, path: &str, archives: bool) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let kind = has_ending(name, &ENDINGS) || archives && has_ending(name, &ARCHIVES) || name.eq_ignore_ascii_case(SIDECAR);
    // (what Apple's computers put beside every file)
    kind && !name.starts_with("._") && source.is_none_or(|k| k.shows(path))
}

fn is_picture(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    recognise::is_ground(&name) || recognise::is_s3_graphics(&name)
}

/// How much room these files of an archive take, as far as they are unpacked.
pub(crate) fn needed(list: &[unpack::Listed], seen: &Seen) -> u64 {
    let first = list.iter().find(|f| is_picture(&f.name)).map_or("", |f| store::before(&f.name));
    let whole = matches!(seen.what, What::Maps | What::Archives | What::AddOn);
    list.iter().filter(|f| whole || wanted(seen, first, &f.name).is_some()).map(|f| f.bytes).fold(0, u64::saturating_add)
}

/// Where a file of a game or of graphics goes. `first`: the folder with the
/// pictures of II or III; several sets in one archive would replace each other.
fn wanted(seen: &Seen, first: &str, path: &str) -> Option<String> {
    match seen.what {
        What::Graphics(Graphics::Ground | Graphics::S3) => {
            (is_picture(path) && store::before(path) == first).then(|| path[first.len()..].to_ascii_lowercase())
        }
        What::Music | What::Instruments => {
            let at = store::before(path);
            let fits = if seen.what == What::Music { recognise::is_music(path) } else { recognise::is_font(path) };
            (at.eq_ignore_ascii_case(&seen.at) && fits).then(|| path[at.len()..].to_string())
        }
        _ => {
            // the same folder may be written in two ways
            let at = path.get(..seen.at.len()).filter(|a| a.eq_ignore_ascii_case(&seen.at))?;
            let rest = &path[at.len()..];
            let below = |r: &str, folders: &[&str]| r.split_once('/').is_some_and(|(f, _)| folders.iter().any(|x| f.eq_ignore_ascii_case(x)));
            let ours = |r: &str| match seen.what {
                // (of a game only what we read: no programs)
                What::Game(g) => wusel_match::copies::is_needed(g, r),
                // (the patch has letters and a program for the original, too)
                What::Graphics(Graphics::Hd) => below(r, &HD_PARTS),
                What::Graphics(Graphics::Tenth) => !below(r, &TENTH_REST),
                _ => true,
            };
            Some(rest.to_string()).filter(|r| !r.is_empty() && ours(r))
        }
    }
}

fn copy_one(from: &Path, was: &str, to: &Path, name: String, limits: Limits) -> Result<Unpacked> {
    let bytes = from.metadata()?.len();
    if bytes > limits.file {
        return Err(Error::TooLarge);
    }
    let target = to.join(&name);
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::copy(from, &target)?;
    Ok(Unpacked { was: was.to_string(), name, bytes, sha256: facts::sha256_of(&target)? })
}

/// `a.map`, `a-2.map`, …; folders end with `/`.
fn free_name(name: String, taken: &mut HashSet<String>) -> String {
    let (stem, end) = match name.strip_suffix('/') {
        Some(folder) => (folder, "/".to_string()),
        None => name.rsplit_once('.').map_or((name.as_str(), String::new()), |(s, e)| (s, format!(".{e}"))),
    };
    let more = (2..).map(|n| format!("{stem}-{n}{end}"));
    let free = std::iter::once(name.clone()).chain(more).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or(name.clone());
    taken.insert(free.to_lowercase());
    free
}

/// Its name, short enough for a folder.
fn slug(name: &str) -> String {
    let mut slug = names::safe(&stem(name)).replace('.', "-");
    slug.truncate(40);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { "map".into() } else { slug.into() }
}

/// An entry with the credits of its source.
fn own_words(parcel: &Parcel, title: &str) -> Entry {
    let mut e = Entry {
        title: Words::name(index::clean(&title.replace('_', " "), 120)),
        licence: "not-stated".into(),
        source: OWN.into(),
        authors_from: "unknown".into(),
        known: vec![parcel.hash.clone()],
        ..Entry::default()
    };
    if let Some(k) = parcel.source {
        (e.source, e.page, e.licence) = (k.id.clone(), k.page.clone(), k.licence.clone());
        // (those of a site only collected the maps of others)
        if matches!(k.kind, Sort::Campaign | Sort::Pictures) {
            (e.title, e.about) = (Words::name(&k.name), k.about.clone());
            if !k.people.is_empty() {
                (e.authors, e.authors_from) = (k.people.clone(), "source".into());
            }
        }
    }
    e
}

pub(crate) fn by_hash<'a>(index: &'a Index, sha256: &str) -> Option<&'a Entry> {
    let same = |h: &String| h.eq_ignore_ascii_case(sha256);
    index.entries.iter().find(|e| {
        let get = e.get.as_ref();
        get.is_some_and(|g| same(&g.sha256) || g.files.iter().any(|f| same(&f.sha256))) || e.known.iter().any(same)
    })
}

/// By its hash, else by title and size if only one entry has both.
fn of_list<'a>(index: &'a Index, map: &InstalledMap) -> Option<&'a Entry> {
    if let Some(e) = by_hash(index, &map.sha256) {
        return Some(e);
    }
    let plain = |t: &str| wusel_catalog::fold(t).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let stem = stem(&map.file);
    let names: HashSet<String> =
        [map.facts.title.as_deref().unwrap_or(""), &stem].iter().map(|t| plain(t)).filter(|t| t.chars().count() >= 4).collect();
    let f = &map.facts;
    let mut fitting = index.entries.iter().filter(|e| {
        e.kind == Kind::Map
            && e.game == f.game
            && (e.width, e.height) == (f.width, f.height)
            && (e.players == 0 || e.players == f.players)
            && e.title.0.values().any(|t| names.contains(&plain(t)))
    });
    let first = fitting.next()?;
    fitting.next().is_none().then_some(first)
}

/// The same name as if the list had loaded it, so that it does not count as
/// an old version.
fn version_of(entry: &Entry, file: &str, maps: &[InstalledMap]) -> String {
    let hash = entry.get.as_ref().map(|g| g.sha256.as_str()).filter(|h| *h == file || maps.iter().any(|m| m.sha256 == *h));
    let only = if let [m] = maps { m.sha256.as_str() } else { file };
    short(hash.unwrap_or(only))
}

/// Maps of Settlers III and IV are called what their files are called: these get back the names they had, or
/// the title that a list knows for the only one (a browser may have made a number of it).
pub(crate) fn read_well(work: &Work, files: &mut [Unpacked], maps: &mut [InstalledMap], title: Option<&str>) -> Result<()> {
    let mut taken: HashSet<String> = files.iter().map(|f| f.name.to_lowercase()).collect();
    for m in maps.iter_mut().filter(|m| matches!(&*m.facts.game, "s3" | "s4")) {
        let name = names::readable(title.unwrap_or(&m.was));
        let ending = m.file.rsplit_once('.').map_or("map", |f| f.1);
        let new = format!("{}{name}.{ending}", store::before(&m.file));
        let (low, now) = (new.to_lowercase(), m.file.to_lowercase());
        // (some systems take a.map and A.map for the same file)
        if name.is_empty() || new == m.file || (low != now && taken.contains(&low)) {
            continue;
        }
        fs::rename(work.path().join(&m.file), work.path().join(&new))?;
        taken.remove(&now);
        taken.insert(low);
        if let Some(f) = files.iter_mut().find(|f| f.name == m.file) {
            f.name.clone_from(&new);
        }
        m.file = new;
    }
    Ok(())
}

fn move_maps(from: &Work, to: &Work, maps: &[InstalledMap], content: &mut Content) -> Result<Vec<Unpacked>> {
    let mine: HashSet<&str> = maps.iter().map(|m| m.file.as_str()).collect();
    let files: Vec<Unpacked> = content.files.extract_if(.., |f| mine.contains(f.name.as_str())).collect();
    for f in &files {
        let new = to.path().join(&f.name);
        if let Some(folder) = new.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::rename(from.path().join(&f.name), new)?;
    }
    Ok(files)
}

/// The maps in a watched folder, in the form of those we have copies of. Only
/// the missions of campaigns are opened: their titles are asked for at once.
pub(crate) fn watched(w: &Watched) -> Installed {
    let known = known::find(&w.source);
    let files: Vec<String> = files_in(&w.folder, &ENDINGS).into_iter().filter(|f| belongs(known, f, false)).collect();
    let list: Vec<&String> = files.iter().filter(|f| has_ending(f, &MAP_ENDINGS)).collect();
    let games = |k: &Known| if let [only] = &k.games[..] { game_id(only) } else { None };
    // `.map` belongs to III and IV: one of them says it for all
    let plain = known.and_then(games).or_else(|| {
        let first = list.iter().filter(|f| has_ending(f, &["map"])).take(3);
        first.filter_map(|f| facts::glance(&w.folder.join(f)).ok()).find_map(|f| game_id(&f.game))
    });
    let game = |file: &str| match file.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "swd" | "wld" => Some(GameId::S2),
        "wmf" => Some(GameId::Wl),
        "edm" => Some(GameId::S3),
        _ => plain,
    };
    let maps: Vec<InstalledMap> = list
        .into_iter()
        .map(|file| {
            let game = game(file).map_or("", game_name).to_string();
            let read = crate::campaign::is_mission(file).then(|| facts::glance(&w.folder.join(file)).ok()).flatten();
            let facts = read.unwrap_or(facts::Facts { game, ..facts::Facts::default() });
            InstalledMap { file: file.clone(), sha256: String::new(), facts, was: stem(file) }
        })
        .collect();
    let most = GameId::ALL.into_iter().map(game_name).max_by_key(|g| maps.iter().filter(|m| m.facts.game == *g).count());
    let name = w.folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = facts::hex(&<sha2::Sha256 as sha2::Digest>::digest(w.folder.to_string_lossy().as_bytes()));
    let seen = Seen { what: What::Maps, at: String::new() };
    let mut entry = own_words(&Parcel { name: name.clone(), hash: place.clone(), source: known, seen }, &name);
    entry.game = most.filter(|_| !maps.is_empty()).unwrap_or("").into();
    entry.id = format!("{}/{}/{}-{}", if entry.game.is_empty() { "any" } else { &entry.game }, entry.source, slug(&name), &place[..6]);
    entry.known.clear();
    Installed {
        texts: if entry.game == "s2" { store::mission_texts(&w.folder, &files) } else { BTreeMap::new() },
        entry,
        version: String::new(),
        folder: w.folder.clone(),
        installed: w.added,
        maps,
        bytes: 0,
        files,
        watched: true,
    }
}

fn game_id(name: &str) -> Option<GameId> {
    facts::game_of(name)
}

/// (somebody's songs are not the music of a game: only a CD says of itself what it is)
fn worth_showing(what: What, names: &[String], known: bool) -> bool {
    match what {
        What::Archives => known,
        What::Music => known || names.iter().any(|n| recognise::is_sheet(n)),
        _ => true,
    }
}

/// What in a folder of downloads could be for us: only names and the lists in
/// archives are read. The newest first.
pub fn candidates(folder: &Path, stop: &crate::download::Stop) -> Vec<Candidate> {
    const MOST: usize = 2000;
    let date = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    let mut all: Vec<_> = store::entries(folder).into_iter().map(|p| (std::cmp::Reverse(date(&p)), p)).collect();
    all.sort();
    let one = |path: PathBuf| -> Option<Candidate> {
        let name = path.file_name()?.to_str()?.to_string();
        let meta = path.metadata().ok()?;
        let candidate = |what, source: Option<&Known>, bytes| {
            let number = if meta.is_dir() { String::new() } else { facts::number_of(&path).ok()? };
            Some(Candidate { path: path.clone(), what, source: source.map(|k| k.id.clone()), game: None, bytes, number })
        };
        if meta.is_dir() {
            let names = files_in(&path, &[]);
            let seen = recognise::look(&names)?;
            let source = known::recognise(&name, None, names.iter().map(String::as_str));
            return worth_showing(seen.what, &names, source.is_some()).then(|| candidate(seen.what, source, 0)).flatten();
        }
        let low = name.to_ascii_lowercase();
        // (of the programs only those whose files can be read, such as GOG's setups)
        if has_ending(&low, &ARCHIVES) || has_ending(&low, &["exe"]) && unpack::kind_of(&path).ok()? == FileKind::Setup {
            let names: Vec<String> = unpack::list(&path, Limits::LARGE).ok()?.into_iter().map(|f| f.name).collect();
            let seen = recognise::look(&names)?;
            let source = known::recognise(&name, None, names.iter().map(String::as_str));
            return worth_showing(seen.what, &names, source.is_some()).then(|| candidate(seen.what, source, meta.len())).flatten();
        }
        let map = if has_ending(&low, &MAP_ENDINGS) { facts::glance(&path).ok() } else { None };
        let what = if map.is_some() { What::Maps } else { recognise::look(&[&low]).filter(|_| is_picture(&low))?.what };
        let c = candidate(what, known::recognise(&name, None, std::iter::empty()), meta.len())?;
        Some(Candidate { game: map.map(|m| m.game), ..c })
    };
    all.into_iter().take(MOST).take_while(|_| !stop.is_cancelled()).filter_map(|(_, p)| one(p)).collect()
}
