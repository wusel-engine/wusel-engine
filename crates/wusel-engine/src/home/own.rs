// SPDX-License-Identifier: GPL-3.0-or-later

//! Copies of the games in a folder of ours, if somebody wants everything together: the page
//! `own-copies`. Only what we read of a game is copied (`wusel_match::copies::needed`), with what
//! only another copy of it has (`lends`); the player's own folders are only read. The copying is
//! `wusel_files::carry`.

use super::{Home, folders, gather};
use crate::edition::{self, HD, HD_PLACE};
use crate::{hd, paths, settings};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use wusel_files::carry::{self, Plan, Watch};
use wusel_formats::home;
use wusel_match::{GameId, files, lends, lends::Kind};
use wusel_menu::OwnStep;
use wusel_menu::world::{Lacks, OwnCopies, OwnCopy, tag};

/// Before the folder of a copy, where the pages want an id to forget it by.
pub(super) const ID: &str = "own-copy:";

enum News {
    Rows(Vec<OwnCopy>),
    /// This one is complete.
    Copied(String, PathBuf),
    End(Result<()>),
}

/// The work that is being done.
pub(super) struct Work {
    news: Receiver<News>,
    watch: Arc<Watch>,
    /// What is copied, one after the other, and which it is now.
    tags: Vec<String>,
    at: Arc<AtomicUsize>,
    bytes: u64,
}

/// What the page begins with. Not on a phone, whose apps have one place for everything, nor while
/// the program looks for its own place.
pub(super) fn offered() -> Option<OwnCopies> {
    let here = !folders::phone() && !crate::setup::wanted();
    here.then(|| OwnCopies { folder: home::copies().display().to_string(), ..OwnCopies::default() })
}

/// Where such copies may be: also from before the program was installed.
fn places() -> Vec<PathBuf> {
    let mut all = vec![home::copies(), home::usual_copies()];
    all.dedup();
    all
}

pub(super) fn is_ours(folder: &Path) -> bool {
    carry::origin(folder).is_some()
}

/// Ours, loaded by us, or beside our copies already.
pub(super) fn is_kept(folder: &Path) -> bool {
    is_ours(folder) || folder.starts_with(paths::user_dir()) || places().iter().any(|p| folder.starts_with(p))
}

fn game_plan(game: GameId) -> Option<Plan> {
    let from = files::folders(game).into_iter().find(|f| !is_kept(f))?;
    // (whoever deletes the installations afterwards still has what only the other one had)
    Some(edition::game_plan(game, &from, &lends::files_for(game, &from)))
}

/// What another edition has besides what is in our copy.
fn missing(game: GameId) -> Option<(PathBuf, Vec<lends::Files>)> {
    let copy = our_copy(game)?;
    let all = lends::files_for(game, &copy);
    (!all.is_empty()).then_some((copy, all))
}

fn missing_plan(all: &[lends::Files]) -> Plan {
    all.iter().fold(Plan::default(), |p, l| p.and(Plan::new(&l.from, &l.names), &l.to))
}

fn lacks(game: GameId) -> Option<Lacks> {
    let (_, all) = missing(game)?;
    let of = |kind| all.iter().filter(|f| f.kind() == kind).map(|f| f.names.len()).sum::<usize>();
    // (one of the files with texts is the program that knows their names)
    let texts = all.iter().filter(|f| f.kind() == Kind::Texts && f.to.ends_with("Txt")).map(|f| f.names.len()).sum();
    Some(Lacks { maps: of(Kind::Maps), films: of(Kind::Films), sounds: of(Kind::Sounds), pictures: of(Kind::Pictures), texts, bytes: missing_plan(&all).bytes() })
}

/// Our copies get what they lack.
fn fill(tags: &[String], at: &AtomicUsize, watch: &Watch) -> Result<()> {
    for (n, tag) in tags.iter().enumerate() {
        at.store(n, Ordering::Relaxed);
        let Some((copy, all)) = gather::game_of(tag).and_then(missing) else { continue };
        let plan = missing_plan(&all);
        log::info!("{} files, {} bytes, for {}", plan.files().count(), plan.bytes(), copy.display());
        plan.bring(&copy, false, watch)?;
        carry::grown(&copy, plan.bytes())?;
    }
    files::forget();
    Ok(())
}

fn hd_plan() -> Option<Plan> {
    let from = &hd::there()?.root;
    (!is_kept(from) && !from.ancestors().any(is_ours)).then(|| edition::hd_plan(from))
}

fn plan(tag: &str) -> Option<Plan> {
    let plan = if tag == HD { hd_plan() } else { game_plan(gather::game_of(tag)?) };
    plan.filter(|p| !p.is_empty())
}

fn title(tag: &str) -> &'static str {
    gather::game_of(tag).map_or("HD", GameId::title)
}

fn our_copy(game: GameId) -> Option<PathBuf> {
    files::folders(game).into_iter().find(|f| is_ours(f))
}

/// Which games there are and how large they are. Takes a moment on a slow disk.
fn rows() -> Vec<OwnCopy> {
    let of = |tag: &str, copy: Option<PathBuf>| {
        let row = OwnCopy { tag: tag.into(), on: true, ..OwnCopy::default() };
        if let Some(from) = copy.and_then(|c| carry::origin(&c)) {
            let lacks = gather::game_of(tag).and_then(lacks);
            return Some(OwnCopy { bytes: from.bytes, done: true, gone: !from.from.is_dir(), lacks, ..row });
        }
        let plan = plan(tag)?;
        Some(OwnCopy { bytes: plan.bytes(), begun: plan.begun(&home::copies(), title(tag)), ..row })
    };
    let mut all: Vec<OwnCopy> = GameId::ALL.into_iter().filter_map(|g| of(tag(g), our_copy(g))).collect();
    if let Some(at) = all.iter().position(|r| r.tag == tag(GameId::S4)) {
        let copy = our_copy(GameId::S4).map(|c| HD_PLACE.iter().fold(c, |p, n| p.join(n)));
        let hd = of(HD, copy);
        hd.into_iter().for_each(|r| all.insert(at + 1, r));
    }
    all
}

/// Whether our copy is the one that is read. (The graphics are read with their game.)
fn is_used(tag: &str) -> bool {
    let game = gather::game_of(tag).unwrap_or(GameId::S4);
    our_copy(game).is_some_and(|c| files::folder(game).is_some_and(|f| f == c))
}

/// A folder for it that is not there yet.
fn new_place(tag: &str) -> Result<PathBuf> {
    if tag == HD {
        let game = our_copy(GameId::S4).ok_or(ErrorKind::NotFound)?;
        return Ok(HD_PLACE.iter().fold(game, |p, n| p.join(n)));
    }
    let names = (1..100).map(|n| if n == 1 { title(tag).to_owned() } else { format!("{} {n}", title(tag)) });
    names.map(|n| home::copies().join(n)).find(|p| !p.exists()).ok_or_else(|| ErrorKind::AlreadyExists.into())
}

fn copy_all(tags: &[String], at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    for (n, tag) in tags.iter().enumerate() {
        at.store(n, Ordering::Relaxed);
        // (gone meanwhile: there is nothing to copy)
        let Some(plan) = plan(tag) else { continue };
        let place = new_place(tag)?;
        log::info!("copying {} files, {} bytes, to {}", title(tag), plan.bytes(), place.display());
        plan.carry(&home::copies(), title(tag), &place, watch)?;
        files::add_folders([place.clone()]);
        _ = tell.send(News::Copied(tag.clone(), place));
    }
    Ok(())
}

pub(super) fn why(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr!("setup-full"),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => tr!("own-closed", folder = home::copies().display().to_string().as_str()),
        _ => e.to_string(),
    }
}

impl Home {
    pub(super) fn own_step(&mut self, step: OwnStep) {
        match (step, &self.owning) {
            (OwnStep::Stop, Some(w)) => w.watch.stop.store(true, Ordering::Relaxed),
            (OwnStep::Look, None) => self.look_at_games(),
            (OwnStep::Make, None) => self.copy_games(),
            (OwnStep::More, None) => self.fill_copies(),
            (OwnStep::Drop, None) => {
                let all: Vec<PathBuf> = GameId::ALL.into_iter().filter_map(our_copy).collect();
                self.drop_copies(all, true);
            }
            _ => {}
        }
    }

    fn copy_with(&mut self, tags: Vec<String>, bytes: u64, job: impl FnOnce(&Sender<News>, &AtomicUsize, &Watch) -> Result<()> + Send + 'static) {
        let (tell, news) = channel();
        let (at, watch) = (Arc::new(AtomicUsize::new(0)), Arc::new(Watch::default()));
        self.owning = Some(Work { news, watch: watch.clone(), tags, at: at.clone(), bytes: bytes.max(1) });
        std::thread::spawn(move || {
            let done = job(&tell, &at, &watch);
            _ = tell.send(News::Rows(rows()));
            _ = tell.send(News::End(done));
        });
    }

    fn look_at_games(&mut self) {
        let Some(c) = &mut self.menu.world.own_copies else { return };
        (c.folder, c.looking) = (home::copies().display().to_string(), c.rows.is_empty());
        self.copy_with(Vec::new(), 0, |_, _, _| Ok(()));
        self.menu.refresh(&mut self.ui);
    }

    fn copy_games(&mut self) {
        let Some(c) = &mut self.menu.world.own_copies else { return };
        let tags: Vec<String> = c.wanted().map(|r| r.tag.clone()).collect();
        let bytes = c.wanted().map(|r| r.bytes).sum();
        let Some(first) = tags.first().cloned() else { return };
        (c.failed, c.now) = (None, Some((first, 0.0)));
        self.copy_with(tags.clone(), bytes, move |tell, at, watch| copy_all(&tags, at, watch, tell));
        self.menu.refresh(&mut self.ui);
    }

    fn fill_copies(&mut self) {
        let Some(c) = &mut self.menu.world.own_copies else { return };
        let (tags, bytes): (Vec<String>, Vec<u64>) = c.poorer().map(|(r, l)| (r.tag.clone(), l.bytes)).unzip();
        let Some(first) = tags.first().cloned() else { return };
        (c.failed, c.now) = (None, Some((first, 0.0)));
        self.copy_with(tags.clone(), bytes.iter().sum(), move |_, at, watch| fill(&tags, at, watch));
        self.menu.refresh(&mut self.ui);
    }

    /// The games are read from where they were first, then the copies go. `unfinished`: also what
    /// is not complete yet.
    pub(super) fn drop_copies(&mut self, all: Vec<PathBuf>, unfinished: bool) {
        if self.owning.is_some() {
            return;
        }
        for game in GameId::ALL {
            let Some(copy) = all.iter().find(|c| game.is_in(c)) else { continue };
            let before = carry::origin(copy).map(|o| o.from).filter(|f| game.is_in(f));
            let other = before.or_else(|| files::folders(game).into_iter().find(|f| !all.contains(f)));
            settings::update(|s| {
                s.folders.retain(|_, f| f != copy);
                s.folders.extend(other.iter().map(|f| (tag(game).to_owned(), f.clone())));
            });
            match other {
                Some(f) => files::choose(game, f),
                None => files::unchoose(game),
            }
        }
        files::drop_folders(&all);
        hd::look_again();
        self.copy_with(Vec::new(), 0, move |_, _, _| {
            let of = |c: &PathBuf| places().into_iter().find(|p| c.starts_with(p));
            for copy in &all {
                let Some(place) = of(copy) else { continue };
                log::info!("deleting our copy {}", copy.display());
                carry::remove(&place, copy)?;
            }
            files::forget();
            if unfinished { places().iter().try_for_each(|p| carry::clear(p)) } else { Ok(()) }
        });
        self.games_changed();
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_own(&mut self) -> bool {
        let mut changed = false;
        while let Some(news) = self.owning.as_ref().and_then(|w| w.news.try_recv().ok()) {
            changed = true;
            match news {
                News::Copied(tag, place) if tag == HD => {
                    log::info!("the HD graphics are in {} now", place.display());
                    hd::look_again();
                }
                News::Copied(tag, place) => self.use_copy(&tag, &place),
                News::Rows(rows) => {
                    let Some(c) = &mut self.menu.world.own_copies else { continue };
                    let before = std::mem::replace(&mut c.rows, rows);
                    for r in &mut c.rows {
                        // (what somebody has switched meanwhile)
                        r.on = before.iter().find(|b| b.tag == r.tag).is_none_or(|b| b.on);
                        // (only now: a new copy is taken here, before its row comes)
                        r.used = r.done && is_used(&r.tag);
                    }
                    (c.looking, c.free) = (false, carry::room(&home::copies()));
                }
                News::End(result) => {
                    self.owning = None;
                    let Some(c) = &mut self.menu.world.own_copies else { continue };
                    c.now = None;
                    c.failed = result.err().filter(|e| e.kind() != ErrorKind::Interrupted).map(|e| {
                        log::warn!("copies of the games: {e}");
                        why(&e)
                    });
                    self.shelf_changed();
                }
            }
        }
        let Some(w) = self.owning.as_ref().filter(|w| !w.tags.is_empty()) else { return changed };
        let part = (w.watch.done.load(Ordering::Relaxed) as f32 / w.bytes as f32).min(1.0);
        let tag = w.tags[w.at.load(Ordering::Relaxed).min(w.tags.len() - 1)].clone();
        let now = Some((tag, (part * 100.0).round() / 100.0));
        let c = &mut self.menu.world.own_copies;
        changed | c.as_mut().is_some_and(|c| std::mem::replace(&mut c.now, now.clone()) != now)
    }
}
