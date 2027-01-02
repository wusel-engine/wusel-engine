// SPDX-License-Identifier: GPL-3.0-or-later

//! Copies of the games in a folder of ours, if somebody wants everything together: the page
//! `own-copies`. Only what we read of a game is copied (`wusel_match::copies::needed`), with what
//! only another copy of it has (`lends`); the player's own folders are only read. The copying is
//! `wusel_files::carry`.
//!
//! Whoever sets a game up gets such a copy by itself ([`Home::copy_one`]), after they have said that they have bought the game
//! ([`confirm`]). The game has to be here for that once; afterwards nobody looks for it any more. The copy is locked, and
//! looked at each time the pages open ([`tend`]). No file in it is ever exchanged: one that somebody has changed is made anew as
//! a whole from the game ([`renew`]), and so is once each copy of an earlier version ([`carry::FORM`]). Until the new one is
//! there the old one stays; without the game nothing is deleted. A game that somebody has changed is not copied.
//!
//! Somebody may have put a finished folder there: after the same word it counts like a copy of ours ([`take_finished`]), and
//! stays when ours go.

use super::{Home, folders, gather};
use crate::edition::{self, HD, HD_PLACE};
use crate::{genuine, hd, paths, remembered, settings};
use serde_json::json;
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use wusel_files::carry::{self, Plan, Watch};
use wusel_formats::home;
use wusel_match::{GameId, copies, files, lends, lends::Kind};
use wusel_menu::OwnStep;
use wusel_menu::world::{Lacks, OwnCopies, OwnCopy, tag};

/// Before the folder of a copy, where the pages want an id to forget it by.
pub(super) const ID: &str = wusel_menu::world::OWN_COPY;

enum News {
    Rows(Vec<OwnCopy>),
    /// So much is to be done, for these: nobody has asked for it ([`Home::complete_copies`]).
    Begun(Vec<String>, u64),
    /// This one is complete.
    Copied(String, PathBuf),
    /// Something of the library is in the folder of a game now.
    Fetched,
    /// Another Wusel is at the copies, or not any more.
    Waits(bool),
    /// These are as an earlier version made them, and why if they should not be any more.
    Old(Vec<String>, Option<String>),
    /// All our copies were looked at. These are damaged, with the files that nothing here can put right.
    Looked(Vec<(GameId, PathBuf, Vec<PathBuf>)>),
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
    /// Nobody has asked for it: what goes wrong stands in the log only.
    unasked: bool,
}

impl Drop for Work {
    /// The pages go when a match begins: nothing takes the place of what that reads from. It goes on when they are here again.
    fn drop(&mut self) {
        if self.unasked {
            self.watch.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// In what is remembered: the games that somebody has said they have bought.
const CONFIRMED: &str = "confirmed";
/// The games that are copied by themselves.
const COPIED: [GameId; 4] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4];

fn confirmed() -> Vec<String> {
    remembered::get(CONFIRMED).as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect()
}

pub(super) fn is_confirmed(game: GameId) -> bool {
    confirmed().iter().any(|t| t == tag(game))
}

/// The player has bought these.
pub(super) fn confirm(games: &[GameId]) {
    let mut all = confirmed();
    all.extend(games.iter().map(|g| tag(*g).to_owned()));
    all.sort();
    all.dedup();
    remembered::set(CONFIRMED, json!(all));
}

/// Games that are here, installed or as a copy of ours from an earlier version, and that nobody has said they have bought.
pub(super) fn to_confirm() -> Vec<GameId> {
    if offered().is_none() {
        return Vec::new();
    }
    COPIED.into_iter().filter(|g| files::folder(*g).is_some() && !is_named(*g) && !is_confirmed(*g)).collect()
}

/// Somebody was asked about them since the program was started.
static PUT_OFF: AtomicBool = AtomicBool::new(false);
/// Tells a program that we start in our place that it was so.
pub(crate) const WAS_PUT_OFF: &str = "WUSEL_PUT_OFF";

/// They are asked again when they start the program the next time, and not before: each match ends in a new menu.
pub(super) fn put_off() {
    PUT_OFF.store(true, Ordering::Relaxed);
}

pub(super) fn is_put_off() -> bool {
    PUT_OFF.load(Ordering::Relaxed) || std::env::var_os(WAS_PUT_OFF).is_some()
}

/// For whoever plays it is still the same program that `next` begins.
pub(crate) fn goes_on(next: &mut Command) -> &mut Command {
    if is_put_off() {
        next.env(WAS_PUT_OFF, "1");
    }
    next
}

/// Whoever starts the program has named the folder of this game: nobody is asked about it, and nothing is made of it.
fn is_named(game: GameId) -> bool {
    std::env::var_os(game.variable()).is_some_and(|v| !v.is_empty())
}

/// It is read from where nobody else changes it already: from a folder beside the program that is no copy of ours, or from one
/// that whoever starts the program has named. A copy of that would only take room.
pub(super) fn stands_alone(game: GameId) -> bool {
    let beside = |f: PathBuf| !is_ours(&f) && home::program_folder().is_some_and(|p| f.starts_with(p));
    is_named(game) || files::folder(game).is_some_and(beside)
}

/// What the page begins with. Not on a phone, whose apps have one place for everything, nor while
/// the program looks for its own place.
pub(super) fn offered() -> Option<OwnCopies> {
    let here = !folders::phone() && !crate::setup::wanted();
    here.then(|| OwnCopies { folder: home::copies().display().to_string(), ..OwnCopies::default() })
}

/// Where such copies may be: also from before the program was installed.
pub(super) fn places() -> Vec<PathBuf> {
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

/// It lies in the folder of a game and is no game of ours to copy: the library looks after it (`wusel_library::store`).
fn is_added(copy: &Path) -> bool {
    places().iter().any(|p| copy.starts_with(p) && copy.parent() != Some(p.as_path()))
}

/// The installations of a game that are here.
fn originals(game: GameId) -> Vec<PathBuf> {
    files::folders(game).into_iter().filter(|f| !is_kept(f)).collect()
}

/// Whether its files are as in an edition we know. An edition of which we know nothing is taken as it is.
fn is_whole(game: GameId, folder: &Path) -> bool {
    copies::look(game, folder.into()).edition == copies::Edition::Other || genuine::look_at(game, folder).is_none_or(|o| o.changed.is_empty() && o.missing.is_empty())
}

/// The one that a copy is made from. Nothing if somebody has changed them all.
fn whole_original(game: GameId) -> Option<PathBuf> {
    originals(game).into_iter().find(|f| is_whole(game, f))
}

fn game_plan(game: GameId) -> Option<Plan> {
    let from = whole_original(game)?;
    // (whoever deletes the installations afterwards still has what only the other one had)
    Some(edition::game_plan(game, &from, &lends::files_for(game, &from)))
}

/// What the game that our copy was made from has besides, of what was not copied once, then what another edition has.
fn missing(game: GameId) -> Option<(PathBuf, Vec<lends::Files>)> {
    let copy = our_copy(game)?;
    let mut all = left_out(game, &copy);
    let mut more = lends::files_for(game, &copy);
    more.iter_mut().for_each(|m| m.names.retain(|n| !all.iter().any(|a| a.to == m.to && a.names.contains(n))));
    all.extend(more);
    without_gone(game, &copy, &mut all);
    (!all.is_empty()).then_some((copy, all))
}

/// A map that the player has thrown away in our copy does not come again, from wherever. Another one of the same name does.
fn without_gone(game: GameId, copy: &Path, all: &mut Vec<lends::Files>) {
    let gone = carry::away(copy);
    all.iter_mut().for_each(|f| f.names.retain(|n| !lends::is_own_map(game, &f.to.join(n)) || !gone.has(&f.to.join(n), &f.from.join(n))));
    all.retain(|f| !f.names.is_empty());
}

/// Nothing if that game is not here now.
fn left_out(game: GameId, copy: &Path) -> Vec<lends::Files> {
    giver(game, copy, files::folders(game)).map_or_else(Vec::new, |f| lends::left_out(game, copy, &f))
}

/// The game that a copy was made from. On a stick the copy may have come to another computer, where that folder is not
/// there or is something else: then one that is installed here, of the same edition and languages.
fn giver(game: GameId, copy: &Path, here: Vec<PathBuf>) -> Option<PathBuf> {
    let from = carry::origin(copy)?.from;
    let of = |f: &Path| copies::look(game, f.into());
    let own = of(copy);
    let same = |f: &PathBuf| f != copy && game.is_in(f) && of(f).edition == own.edition;
    let twin = |f: &PathBuf| own.edition != copies::Edition::Other && !is_kept(f) && same(f) && of(f).languages == own.languages;
    if same(&from) { Some(from) } else { here.into_iter().find(twin) }
}

/// So much stays free where the copies are, when nobody has asked for more.
const SPARE: u64 = 1 << 30;

/// Two programs may run at once: only one of them works on the copies. `None`: that is another one. ([`places`] has the folder
/// of a program that keeps its things in the usual place, too, when this one keeps them elsewhere: then nobody may work there.)
pub(super) fn only_one() -> Option<Vec<home::Lock>> {
    let usual = home::usual();
    let other = usual != paths::user_dir() && usual.is_dir() && home::usual_copies().is_dir();
    alone_in(&[Some(paths::user_dir()), other.then_some(usual)])
}

/// In all of these folders for data, or in none.
fn alone_in(all: &[Option<PathBuf>]) -> Option<Vec<home::Lock>> {
    let locks = all.iter().flatten().map(|data| home::lock(&data.join("running").join("copies")));
    locks.map(|l| (!matches!(l, home::Lock::Taken)).then_some(l)).collect()
}

/// The same for what somebody waits for. It may be only a look at the copies, which is soon done; else the pages say what it
/// waits for, and it goes on when the other one has ended.
fn our_turn(watch: &Watch, tell: &Sender<News>) -> Result<Vec<home::Lock>> {
    let since = std::time::Instant::now();
    let mut told = false;
    loop {
        if let Some(lock) = only_one() {
            if told {
                _ = tell.send(News::Waits(false));
            }
            return Ok(lock);
        }
        if watch.stop.load(Ordering::Relaxed) {
            return Err(ErrorKind::Interrupted.into());
        }
        if !told && since.elapsed().as_secs() >= 2 {
            told = true;
            _ = tell.send(News::Waits(true));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The game in a copy of ours, also if so much of it is gone that nobody would know it: its folder has the name.
fn game_in(copy: &Path) -> Option<GameId> {
    let name = copy.file_name()?.to_string_lossy().into_owned();
    // (the second one of it is called `The Settlers IV 2`)
    let name = name.rsplit_once(' ').filter(|n| n.1.parse::<u8>().is_ok()).map_or(name.as_str(), |n| n.0);
    GameId::ALL.into_iter().find(|g| g.is_in(copy)).or_else(|| GameId::ALL.into_iter().find(|g| g.title() == name))
}

/// All our copies, wherever they are.
fn all_ours() -> Vec<(GameId, PathBuf)> {
    let known = GameId::ALL.into_iter().flat_map(|g| files::folders(g).into_iter().filter(|f| is_ours(f) && !is_added(f)).map(move |f| (g, f)));
    let mut all: Vec<_> = known.collect();
    for (copy, _) in places().iter().flat_map(|p| carry::all(p)) {
        if let Some(game) = game_in(&copy).filter(|_| !is_added(&copy) && !all.iter().any(|a| a.1 == copy)) {
            all.push((game, copy));
        }
    }
    all
}

/// The graphics in a copy of Settlers IV.
fn hd_of(copy: &Path) -> PathBuf {
    HD_PLACE.iter().fold(copy.into(), |p, n| p.join(n))
}

/// Files of a copy that are changed or gone. What the player has done with maps of their own is theirs.
fn faults(game: GameId, copy: &Path, watch: &Watch) -> Result<Vec<PathBuf>> {
    if !carry::is_sealed(copy) {
        // (made by an earlier version)
        carry::seal(copy, &copies::needed(game, copy), watch)?;
        log::info!("{} is locked now", copy.display());
    }
    let (own, wrong): (Vec<_>, Vec<_>) = carry::look(copy, watch)?.into_iter().partition(|w| lends::is_own_map(game, w));
    if !own.is_empty() {
        carry::let_go(copy, &own)?;
    }
    Ok(wrong)
}

/// Where a copy may be made anew from: what it was made from, and the installations that are here.
fn sources(game: GameId, copy: &Path) -> Vec<PathBuf> {
    let from = carry::origin(copy).map(|o| o.from).filter(|f| game.is_in(f) && !is_ours(f));
    let mut all: Vec<PathBuf> = from.into_iter().chain(originals(game)).collect();
    all.dedup();
    all
}

/// The one of them that it is made from: nobody has changed it, and it is the one from before or one of the same edition and
/// languages. `any`: else another one, for a copy that nobody can play with.
fn maker(game: GameId, copy: &Path, from: &[PathBuf], any: bool) -> Option<PathBuf> {
    let of = |f: &Path| copies::look(game, f.into());
    let (own, came) = (of(copy), carry::origin(copy).map(|o| o.from));
    let whole: Vec<&PathBuf> = from.iter().filter(|f| f.as_path() != copy && game.is_in(f) && is_whole(game, f)).collect();
    let same = |f: &PathBuf| {
        let that = of(f);
        that.edition == own.edition && (came.as_ref() == Some(f) || own.edition != copies::Edition::Other && that.languages == own.languages)
    };
    let twin = whole.iter().find(|f| same(f));
    twin.or_else(|| whole.first().filter(|_| any)).map(|f| f.to_path_buf())
}

/// A copy of ours is made anew as a whole; the old one goes when the new one is complete. `wrong`: files of it that are not as
/// they came. `tell` hears how much it is before it begins. False: nothing is here to make it from, and it stays as it is.
fn renew(game: GameId, copy: &Path, from: &[PathBuf], wrong: &[PathBuf], watch: &Watch, tell: &dyn Fn(u64)) -> Result<bool> {
    // (the last look may be long ago: maps that they have worked on or thrown away since are theirs, too)
    let wrong = if wrong.is_empty() { faults(game, copy, watch)? } else { wrong.to_vec() };
    let Some(from) = maker(game, copy, from, !wrong.is_empty()) else { return Ok(false) };
    let mut lent = lends::files_for(game, &from);
    // (a copy that somebody has changed gives nothing to the new one)
    lent.retain(|l| wrong.is_empty() || !l.from.starts_with(copy));
    let plan = edition::game_plan(game, &from, &lent);
    keep_maps(game, copy, &from, &wrong, watch)?;
    log::info!("{} is made anew from {}: {} files changed or gone", copy.display(), from.display(), wrong.len());
    anew(&plan, copy, copy, watch, tell)?;
    after_copy(game, copy, watch);
    Ok(true)
}

/// Maps in our copy that the game has not, or not like this: nothing but the copy has them. They are the player's there, so they
/// come along when it is made anew. `wrong`: files that are not as they came.
fn keep_maps(game: GameId, copy: &Path, from: &Path, wrong: &[PathBuf], watch: &Watch) -> Result<()> {
    let Some(came) = carry::origin(copy) else { return Ok(()) };
    // (what earlier versions copied got its list later, with what players had changed and added until then)
    let (early, same) = (came.form < carry::FORM, came.from == from);
    let mut all = Vec::new();
    for (path, sum) in carry::sums(copy).into_iter().filter(|(p, _)| lends::is_map(game, p) && !wrong.contains(p)) {
        let (ours, theirs) = (copy.join(&path), from.join(copies::as_written(from, &path)));
        let Ok(size) = std::fs::metadata(&ours).map(|m| m.len()) else { continue };
        let keep = match std::fs::metadata(&theirs) {
            Err(_) => true,
            Ok(m) => {
                let doubtful = if lends::is_own_map(game, &path) { early || !same } else { early && same };
                doubtful && (m.len() != size || carry::sum_of(&theirs, watch)? != sum)
            }
        };
        if keep {
            all.push(path);
        }
    }
    if all.is_empty() {
        return Ok(());
    }
    carry::let_go(copy, &all)?;
    all.iter().for_each(|p| carry::unlock(&copy.join(p)));
    Ok(())
}

/// `copy`: the game that `place` belongs to, or the same.
fn anew(plan: &Plan, copy: &Path, place: &Path, watch: &Watch, tell: &dyn Fn(u64)) -> Result<()> {
    let (Some(copies), Some(name)) = (copy.parent(), place.file_name()) else { return Err(ErrorKind::InvalidInput.into()) };
    let name = name.to_string_lossy();
    if carry::room(copies).is_some_and(|room| room < plan.bytes().saturating_sub(plan.begun(copies, &name)) + SPARE) {
        return Err(ErrorKind::StorageFull.into());
    }
    tell(plan.bytes());
    plan.anew(copies, &name, place, watch)
}

/// The same for the graphics in our copy of Settlers IV. `from`: other places where they are.
fn renew_hd(copy: &Path, from: &[PathBuf], wrong: &[PathBuf], watch: &Watch, tell: &dyn Fn(u64)) -> Result<bool> {
    let hd = hd_of(copy);
    let sums = carry::sums(&hd);
    for f in from.iter().filter(|f| **f != hd && f.is_dir()) {
        let right = |w: &PathBuf| carry::sum_of(&f.join(copies::as_written(f, w)), watch).is_ok_and(|s| sums.get(w) == Some(&s));
        if wrong.iter().all(right) {
            log::info!("{} is made anew from {}", hd.display(), f.display());
            return anew(&edition::hd_plan(f), copy, &hd, watch, tell).map(|()| true);
        }
    }
    Ok(false)
}

/// Files of the graphics in our copy of Settlers IV that are changed or gone.
fn hd_faults(hd: &Path, watch: &Watch) -> Result<Vec<PathBuf>> {
    if !carry::is_sealed(hd) {
        let names: Vec<PathBuf> = edition::hd_plan(hd).files().map(|f| f.1.into()).collect();
        carry::seal(hd, &names, watch)?;
    }
    carry::look(hd, watch)
}

/// Folders beside our copies that somebody has put there, with a game that they have bought. Never an installed game: nothing
/// is written there, also if it lies in a folder of this name beside the program, or behind a link.
fn finished() -> Vec<(GameId, PathBuf)> {
    let is_folder = |f: &Path| std::fs::symlink_metadata(f).is_ok_and(|m| m.is_dir());
    let is_beside = |f: &Path| is_folder(f) && places().iter().any(|p| f.parent() == Some(p.as_path()) && is_folder(p));
    let is_there = |f: &PathBuf| !is_ours(f) && is_beside(f) && !wusel_formats::install::is_installed(f);
    let of = |g: GameId| files::folders(g).into_iter().filter(is_there).map(move |f| (g, f));
    COPIED.into_iter().filter(|g| !is_named(*g) && is_confirmed(*g)).flat_map(of).collect()
}

/// They are played with from now on, and nothing is copied. One with changed files stays as it is: the pages tell about those.
fn take_finished(watch: &Watch) -> Result<bool> {
    let mut any = false;
    for (game, folder) in finished() {
        any |= take_one(game, &folder, watch)?;
    }
    Ok(any)
}

fn take_one(game: GameId, folder: &Path, watch: &Watch) -> Result<bool> {
    if !is_whole(game, folder) {
        return Ok(false);
    }
    let plan = Plan::new(folder, &copies::needed(game, folder));
    let sum = |(file, path): (PathBuf, &Path)| carry::sum_of(&file, watch).map(|sum| (path.to_path_buf(), sum));
    let sums = plan.files().map(sum).collect::<Result<Vec<_>>>()?;
    carry::take_over(folder, &sums, folder, false)?;
    log::info!("{} was there already: {} files", folder.display(), sums.len());
    Ok(true)
}

/// Work that nobody has asked for begins with this game.
fn begin(tag: &str, bytes: u64, at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) {
    at.store(0, Ordering::Relaxed);
    // (what was read until now does not count for the bar)
    watch.done.store(0, Ordering::Relaxed);
    _ = tell.send(News::Begun(vec![tag.into()], bytes));
}

/// Our copies are looked at, and made anew where that has to be.
fn tend(at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    let Some(_only) = only_one() else { return Ok(()) };
    // (gigabytes that had to go to another disk, or that nobody has read as a whole yet)
    let fetched = gather::library_folders();
    if fetched.bring_over(watch)? {
        _ = tell.send(News::Fetched);
    }
    for copy in fetched.places().iter().filter(|p| is_ours(p) && !carry::is_sealed(p)) {
        carry::seal(copy, &["".into()], watch)?;
    }
    let mut other = take_finished(watch)?;
    // (nothing is made of a game before somebody has said that they have bought it)
    let ours: Vec<_> = all_ours().into_iter().filter(|o| is_confirmed(o.0) || o.0 == GameId::Wl).collect();
    let begin = |tag: &str, bytes: u64| begin(tag, bytes, at, watch, tell);
    // (somebody has one open, or a disk is locked: the others may be right all the same)
    let or_not = |copy: &Path, done: Result<bool>| match done {
        Err(e) if e.kind() != ErrorKind::Interrupted => {
            log::warn!("{}: {e}", copy.display());
            Ok(false)
        }
        done => done,
    };
    let mut broken = Vec::new();
    for (game, copy) in &ours {
        // (only what lies beside the others can be given another one)
        let made = |f: &Path| carry::origin(f).is_some_and(|o| o.made) && places().iter().any(|p| copy.parent() == Some(p.as_path()));
        let (hd, tag) = (hd_of(copy), tag(*game));
        let mut one = |place: &Path, wrong: Result<Vec<PathBuf>>, again: &dyn Fn(&[PathBuf]) -> Result<bool>| -> Result<()> {
            let wrong = match wrong {
                Err(e) => return or_not(place, Err(e)).map(|_| ()),
                Ok(wrong) if wrong.is_empty() => return Ok(()),
                Ok(wrong) => wrong,
            };
            log::warn!("{}: {} files changed or gone", place.display(), wrong.len());
            if made(place) && or_not(place, again(&wrong))? {
                other = true;
                // (they could not play with it, and may have shown where the game is: from now on it is read again)
                if super::genuine::is_broken(place) {
                    _ = tell.send(News::Copied(tag.into(), place.to_path_buf()));
                }
            } else {
                broken.push((*game, place.to_path_buf(), wrong));
            }
            Ok(())
        };
        if *game == GameId::S4 && let Some(o) = carry::origin(&hd) {
            let from: Vec<PathBuf> = [o.from].into_iter().chain(hd::all()).collect();
            one(&hd, hd_faults(&hd, watch), &|wrong| renew_hd(copy, &from, wrong, watch, &|bytes| begin(HD, bytes)))?;
        }
        one(copy, faults(*game, copy, watch), &|wrong| renew(*game, copy, &sources(*game, copy), wrong, watch, &|bytes| begin(tag, bytes)))?;
    }
    files::forget();
    let whole: Vec<_> = ours.iter().filter(|o| !broken.iter().any(|b| b.1 == o.1)).collect();
    _ = tell.send(News::Looked(broken));
    let (may, mut old) = (MAY.load(Ordering::Relaxed), Vec::new());
    for (game, copy) in whole {
        if !may && is_old(*game, copy) {
            old.push(tag(*game).to_owned());
        }
        other |= or_not(copy, modern(*game, copy, may, watch, &|bytes| begin(tag(*game), bytes)))?;
    }
    if !old.is_empty() {
        _ = tell.send(News::Old(old, None));
    }
    files::forget();
    _ = tell.send(News::Rows(rows()));
    if other {
        // (the pages ask again what there is)
        _ = tell.send(News::Fetched);
        _ = tell.send(News::Begun(ours.iter().map(|o| tag(o.0).into()).collect(), 1));
    }
    Ok(())
}

/// The player wants them anew, until the program ends: a match only interrupts that.
static MAY: AtomicBool = AtomicBool::new(false);
/// They were asked since the program runs.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Our copy is as an earlier version made it: its form, if it is one that can be made anew.
fn form_of(copy: &Path) -> Option<u32> {
    carry::origin(copy).filter(|o| o.made && places().iter().any(|p| copy.parent() == Some(p.as_path()))).map(|o| o.form)
}

/// An earlier version made it, and the game is here to make it anew.
fn is_old(game: GameId, copy: &Path) -> bool {
    form_of(copy).is_some_and(|f| f < carry::FORM) && maker(game, copy, &sources(game, copy), false).is_some()
}

/// The player has said yes: all copies of an earlier version are made anew, one after the other. They were looked at just now.
fn make_anew(at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    let _only = our_turn(watch, tell)?;
    let (mut left, mut failed) = (Vec::new(), None);
    for (game, copy) in all_ours().into_iter().filter(|o| is_confirmed(o.0) && !super::genuine::is_broken(&o.1)) {
        if !is_old(game, &copy) {
            continue;
        }
        match modern(game, &copy, true, watch, &|bytes| begin(tag(game), bytes, at, watch, tell)) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::Interrupted => return Err(e),
            Err(e) => {
                log::warn!("{}: {e}", copy.display());
                left.push(tag(game).to_owned());
                failed = Some(why(&e));
            }
        }
    }
    files::forget();
    _ = tell.send(News::Rows(rows()));
    _ = tell.send(News::Fetched);
    _ = tell.send(News::Old(left, failed));
    Ok(())
}

/// A whole copy as an earlier version made it is made anew once, if the player wants that (`may`) and the game is here. Else it
/// gets the maps that the player has made in the game since.
fn modern(game: GameId, copy: &Path, may: bool, watch: &Watch, tell: &dyn Fn(u64)) -> Result<bool> {
    let Some(form) = form_of(copy) else { return Ok(false) };
    if may && form < carry::FORM && renew(game, copy, &sources(game, copy), &[], watch, tell)? {
        return Ok(true);
    }
    let mut maps = giver(game, copy, files::folders(game)).map_or_else(Vec::new, |f| lends::own_maps(game, copy, &f));
    without_gone(game, copy, &mut maps);
    if maps.is_empty() {
        return Ok(false);
    }
    carry::fill(copy, &missing_plan(&maps), watch).map(|()| true)
}

/// A copy with this name is still to be made anew, and somebody may have begun with that.
pub(super) fn is_outdated(name: &str) -> bool {
    places().iter().any(|p| carry::origin(&p.join(name)).is_some_and(|o| o.made && o.form < carry::FORM))
}

fn missing_plan(all: &[lends::Files]) -> Plan {
    all.iter().fold(Plan::default(), |p, l| p.and(Plan::new(&l.from, &l.names), &l.to))
}

fn lacks(game: GameId) -> Option<Lacks> {
    let (copy, all) = missing(game)?;
    maker(game, &copy, &sources(game, &copy), false)?;
    let of = |kind| all.iter().filter(|f| f.kind() == kind).map(|f| f.names.len()).sum::<usize>();
    // (one of the files with texts is the program that knows their names)
    let texts = all.iter().filter(|f| f.kind() == Kind::Texts && f.to.ends_with("Txt")).map(|f| f.names.len()).sum();
    Some(Lacks { maps: of(Kind::Maps), films: of(Kind::Films), sounds: of(Kind::Sounds), pictures: of(Kind::Pictures), texts, manuals: lends::count_manuals(&all), bytes: missing_plan(&all).bytes() })
}

/// Our copies that lack something are made anew with it.
fn fill(tags: &[String], at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    let _only = our_turn(watch, tell)?;
    for tag in tags {
        let Some((game, copy)) = gather::game_of(tag).and_then(|g| Some((g, our_copy(g)?))) else { continue };
        let begin = |bytes| {
            at.store(0, Ordering::Relaxed);
            watch.done.store(0, Ordering::Relaxed);
            _ = tell.send(News::Begun(vec![tag.clone()], bytes));
        };
        renew(game, &copy, &sources(game, &copy), &[], watch, &begin)?;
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

pub(super) fn title(tag: &str) -> &'static str {
    gather::game_of(tag).map_or("HD", GameId::title)
}

fn our_copy(game: GameId) -> Option<PathBuf> {
    files::folders(game).into_iter().find(|f| is_ours(f) && !is_added(f))
}

/// There is a whole one.
pub(super) fn has_copy(game: GameId) -> bool {
    our_copy(game).is_some()
}

/// The game itself was copied, but the program ended while its HD graphics were: they are still to come.
pub(super) fn lacks_rest(game: GameId) -> bool {
    let begun = || plan(HD).is_some_and(|p| p.begun(&home::copies(), title(HD)) > 0);
    game == GameId::S4 && our_copy(game).is_some_and(|c| !hd_of(&c).exists()) && begun()
}

/// There is something to copy yet: the game, or what [`lacks_rest`] says.
pub(super) fn awaits_copy(game: GameId) -> bool {
    !stands_alone(game) && (!has_copy(game) || lacks_rest(game))
}

/// There is something that a copy can be made from, or gone on with. Not where a game lies only beside our copies, with changed
/// files, or where the library has unpacked it: then it is played from there.
pub(super) fn can_copy(game: GameId) -> bool {
    has_copy(game) || !originals(game).is_empty()
}

/// What copying a game takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Need {
    /// Without what is there from an earlier time.
    pub(super) bytes: u64,
    /// `None`: the system does not tell.
    pub(super) free: Option<u64>,
    pub(super) fits: bool,
}

/// `None`: there is nothing to copy. Takes a moment on a slow disk.
pub(super) fn need(game: GameId) -> Option<Need> {
    if has_copy(game) {
        return None;
    }
    let left = |tag: &str| plan(tag).map(|p| p.bytes().saturating_sub(p.begun(&home::copies(), title(tag))));
    let bytes = left(tag(game))? + if game == GameId::S4 { left(HD).unwrap_or(0) } else { 0 };
    let free = carry::room(&home::copies());
    Some(Need { bytes, free, fits: free.is_none_or(|f| f >= bytes + SPARE) })
}

/// The files of this game are there, right and locked: what else is made of them once. Not on the thread that draws. (Nothing
/// is written into the copy.)
fn after_copy(game: GameId, copy: &Path, _watch: &Watch) {
    log::info!("our copy of {} is complete: {}", game.title(), copy.display());
    super::seen::name_ahead(game, copy);
}

/// A copy is made although no page is there: the next pages do not begin with it a second time.
static COPYING: AtomicBool = AtomicBool::new(false);

/// This game, and its graphics if they are in its folder and there is room for both.
fn copy_game(game: GameId, at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    let tag = tag(game).to_owned();
    if lacks_rest(game) {
        let rest = plan(HD).ok_or(ErrorKind::NotFound)?;
        let left = rest.bytes().saturating_sub(rest.begun(&home::copies(), title(HD)));
        if carry::room(&home::copies()).is_some_and(|free| free < left + SPARE) {
            return Err(ErrorKind::StorageFull.into());
        }
        _ = tell.send(News::Begun(vec![HD.into()], rest.bytes()));
        return copy_all(&[HD.to_owned()], at, watch, tell);
    }
    if whole_original(game).is_none() && !originals(game).is_empty() {
        return Err(ErrorKind::InvalidData.into());
    }
    let hd = plan(HD).filter(|_| game == GameId::S4).map_or(0, |p| p.bytes());
    let need = need(game).ok_or(ErrorKind::NotFound)?;
    let free = need.free.unwrap_or(u64::MAX);
    if free < need.bytes.saturating_sub(hd) + SPARE {
        return Err(ErrorKind::StorageFull.into());
    }
    let with_hd = hd > 0 && need.fits;
    if hd > 0 && !with_hd {
        log::warn!("no room for the HD graphics beside the game");
    }
    let bytes = plan(&tag).map_or(0, |p| p.bytes()) + if with_hd { hd } else { 0 };
    let tags: Vec<String> = [tag].into_iter().chain(with_hd.then(|| HD.to_owned())).collect();
    _ = tell.send(News::Begun(tags.clone(), bytes));
    copy_all(&tags, at, watch, tell)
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
        let copy = our_copy(GameId::S4).map(|c| hd_of(&c));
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

/// A folder for it that is not there yet, or has only what belongs to no game.
fn new_place(tag: &str) -> Result<PathBuf> {
    if tag == HD {
        let game = our_copy(GameId::S4).ok_or(ErrorKind::NotFound)?;
        return Ok(hd_of(&game));
    }
    let names = (1..100).map(|n| if n == 1 { title(tag).to_owned() } else { format!("{} {n}", title(tag)) });
    names.map(|n| home::copies().join(n)).find(|p| carry::is_free(p, false)).ok_or_else(|| ErrorKind::AlreadyExists.into())
}

fn copy_all(tags: &[String], at: &AtomicUsize, watch: &Watch, tell: &Sender<News>) -> Result<()> {
    let _only = our_turn(watch, tell)?;
    for (n, tag) in tags.iter().enumerate() {
        at.store(n, Ordering::Relaxed);
        // (another program has just made it)
        let place = if tag == HD { our_copy(GameId::S4).map(|c| hd_of(&c)) } else { Some(home::copies().join(title(tag))) };
        if let Some(place) = place.filter(|p| is_ours(p) && gather::game_of(tag).is_none_or(|g| g.is_in(p))) {
            files::add_folders([place.clone()]);
            _ = tell.send(News::Copied(tag.clone(), place));
            continue;
        }
        // (gone meanwhile: there is nothing to copy)
        let Some(plan) = plan(tag) else { continue };
        let place = new_place(tag)?;
        log::info!("copying {} files, {} bytes, to {}", title(tag), plan.bytes(), place.display());
        plan.carry(&home::copies(), title(tag), &place, watch)?;
        files::add_folders([place.clone()]);
        if let Some(game) = gather::game_of(tag) {
            after_copy(game, &place, watch);
        }
        _ = tell.send(News::Copied(tag.clone(), place));
    }
    Ok(())
}

pub(super) fn why(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr!("setup-full"),
        ErrorKind::InvalidData => tr!("own-odd"),
        ErrorKind::InvalidFilename => tr!("own-deep", folder = home::copies().display().to_string().as_str()),
        ErrorKind::PermissionDenied | ErrorKind::ResourceBusy | ErrorKind::ReadOnlyFilesystem => tr!("own-closed", folder = home::copies().display().to_string().as_str()),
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
            (OwnStep::Anew, _) => {
                MAY.store(true, Ordering::Relaxed);
                self.copies_anew();
            }
            (OwnStep::Drop, None) => {
                let made = |c: &PathBuf| carry::origin(c).is_some_and(|o| o.made);
                let all: Vec<PathBuf> = GameId::ALL.into_iter().filter_map(our_copy).filter(made).collect();
                self.drop_copies(all, true);
            }
            _ => {}
        }
    }

    /// Our copies are being looked at, or made anew.
    pub(super) fn tends_copies(&self) -> bool {
        self.owning.as_ref().is_some_and(|w| w.unasked)
    }

    /// Our copy of this game is used from now on, if there is one. True if nothing has to be done for it any more.
    pub(super) fn takes_copy(&mut self, game: GameId) -> bool {
        let Some(copy) = our_copy(game) else { return false };
        if !is_used(tag(game)) {
            self.use_copy(tag(game), &copy);
        }
        true
    }

    /// Makes our copy of this game in the background, or goes on with one that was begun. False if there is nothing to copy, or
    /// nobody has said that they have bought it ([`confirm`]).
    pub(super) fn copy_one(&mut self, game: GameId) -> bool {
        let wanted = is_confirmed(game) && awaits_copy(game) && can_copy(game);
        let Some(c) = self.menu.world.own_copies.as_mut().filter(|_| wanted) else { return false };
        // (one after the other)
        if self.owning.is_some() || COPYING.swap(true, Ordering::Relaxed) {
            return true;
        }
        let tag = tag(game).to_owned();
        (c.failed, c.now) = (None, Some((tag.clone(), 0.0)));
        self.begin_work(vec![tag], 1, false, move |at, watch, tell| {
            let done = copy_game(game, at, watch, tell);
            COPYING.store(false, Ordering::Relaxed);
            done
        });
        true
    }

    /// Maps that were chosen in one folder of a game are taken from the other one from now on, where they are there, too.
    pub(super) fn maps_move(&mut self, from: &Path, to: &Path) {
        let moved = |p: &Path| Some(to.join(p.strip_prefix(from).ok()?)).filter(|n| from != to && n.is_file());
        if let Some(map) = settings::get().last_map.as_deref().and_then(moved) {
            settings::update(|s| s.last_map = Some(map.clone()));
            self.menu.world.last_map = Some(map);
        }
        for plan in &mut self.menu.world.plans {
            let Some(map) = plan.path.as_deref().and_then(moved) else { continue };
            plan.path = Some(map);
            if let Err(e) = remembered::save_plan(plan) {
                log::warn!("the match {}: {e}", plan.name);
            }
        }
    }

    fn copy_with(&mut self, tags: Vec<String>, bytes: u64, job: impl FnOnce(&AtomicUsize, &Watch, &Sender<News>) -> Result<()> + Send + 'static) {
        self.begin_work(tags, bytes, false, move |at, watch, tell| {
            let done = job(at, watch, tell);
            _ = tell.send(News::Rows(rows()));
            done
        });
    }

    fn begin_work(&mut self, tags: Vec<String>, bytes: u64, unasked: bool, job: impl FnOnce(&AtomicUsize, &Watch, &Sender<News>) -> Result<()> + Send + 'static) {
        let (tell, news) = channel();
        let (at, watch) = (Arc::new(AtomicUsize::new(0)), Arc::new(Watch::default()));
        self.owning = Some(Work { news, watch: watch.clone(), tags, at: at.clone(), bytes: bytes.max(1), unasked });
        std::thread::spawn(move || {
            let done = job(&at, &watch, &tell);
            _ = tell.send(News::End(done));
        });
    }

    /// Our copies are looked at each time the pages open ([`tend`]). If a game is not there now, another time. Nobody asks for
    /// that.
    pub(super) fn complete_copies(&mut self) {
        if self.menu.world.own_copies.is_none() || self.owning.is_some() || COPYING.load(Ordering::Relaxed) || all_ours().is_empty() && finished().is_empty() && !gather::library_folders().has_work() {
            return;
        }
        self.begin_work(Vec::new(), 0, true, tend);
    }

    /// Those of an earlier version, if the player has said yes and nothing else is being done.
    fn copies_anew(&mut self) {
        if self.menu.world.anew.begun && self.owning.is_none() && !COPYING.load(Ordering::Relaxed) {
            self.begin_work(Vec::new(), 0, true, make_anew);
        }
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
        self.copy_with(tags.clone(), bytes, move |at, watch, tell| copy_all(&tags, at, watch, tell));
        self.menu.refresh(&mut self.ui);
    }

    fn fill_copies(&mut self) {
        let Some(c) = &mut self.menu.world.own_copies else { return };
        let (tags, bytes): (Vec<String>, Vec<u64>) = c.poorer().map(|(r, l)| (r.tag.clone(), l.bytes)).unzip();
        let Some(first) = tags.first().cloned() else { return };
        (c.failed, c.now) = (None, Some((first, 0.0)));
        self.copy_with(tags.clone(), bytes.iter().sum(), move |at, watch, tell| fill(&tags, at, watch, tell));
        self.menu.refresh(&mut self.ui);
    }

    /// The games are read from where they were first, then the copies go. `unfinished`: also what
    /// is not complete yet.
    pub(super) fn drop_copies(&mut self, all: Vec<PathBuf>, unfinished: bool) {
        if let Some(w) = &self.owning {
            // (nobody waits for what is done by itself)
            if w.unasked {
                w.watch.stop.store(true, Ordering::Relaxed);
                self.genuine.to_drop = Some((all, unfinished));
            }
            return;
        }
        for game in GameId::ALL {
            let Some(copy) = all.iter().find(|c| game.is_in(c)) else { continue };
            let before = carry::origin(copy).map(|o| o.from).filter(|f| game.is_in(f));
            let other = before.or_else(|| files::folders(game).into_iter().find(|f| !all.contains(f)));
            other.iter().for_each(|f| self.maps_move(copy, f));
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
        self.copy_with(Vec::new(), 0, move |_, watch, tell| {
            let _only = our_turn(watch, tell)?;
            let of = |c: &PathBuf| places().into_iter().find(|p| c.starts_with(p));
            // (the graphics that were copied with their game go with it, those that were loaded stay, and so do all of a damaged
            // copy: nobody was asked about them)
            let lent = |c: &PathBuf| Some(hd_of(c)).filter(|hd| !super::genuine::is_broken(c) && carry::origin(hd).is_some_and(|o| o.from.is_dir()));
            let all: Vec<PathBuf> = all.iter().flat_map(|c| lent(c).into_iter().chain([c.clone()])).collect();
            for copy in &all {
                let Some(place) = of(copy) else { continue };
                log::info!("deleting our copy {}", copy.display());
                carry::remove(&place, copy)?;
            }
            files::forget();
            if unfinished { places().iter().try_for_each(|p| carry::clear(p, &|name| super::tree::in_use(p, name))) } else { Ok(()) }
        });
        self.games_changed();
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_own(&mut self) -> bool {
        let mut changed = false;
        while let Some(news) = self.owning.as_ref().and_then(|w| w.news.try_recv().ok()) {
            changed = true;
            match news {
                News::Begun(tags, bytes) => {
                    if let Some(w) = &mut self.owning {
                        (w.tags, w.bytes) = (tags, bytes.max(1));
                    }
                }
                News::Copied(tag, place) if tag == HD => {
                    log::info!("the HD graphics are in {} now", place.display());
                    hd::look_again();
                }
                News::Copied(tag, place) => self.use_copy(&tag, &place),
                News::Fetched => {
                    self.shelf.library.look_again();
                    hd::look_again();
                }
                News::Looked(broken) => self.copies_broken(broken),
                News::Waits(on) => self.menu.world.own_copies.iter_mut().for_each(|c| c.waits = on),
                News::Old(games, failed) => {
                    let a = &mut self.menu.world.anew;
                    if a.begun || !ASKED.swap(true, Ordering::Relaxed) {
                        (a.games, a.failed, a.begun) = (games, failed, false);
                    }
                }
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
                    let unasked = self.owning.take().filter(|w| w.unasked);
                    if let Some((all, unfinished)) = self.genuine.to_drop.take() {
                        self.drop_copies(all, unfinished);
                        continue;
                    }
                    if unasked.is_none() {
                        let kind = result.as_ref().err().map(std::io::Error::kind);
                        if kind == Some(ErrorKind::InvalidData) {
                            self.copy_later();
                        }
                        self.copied(kind == Some(ErrorKind::Interrupted));
                    }
                    let Some(c) = &mut self.menu.world.own_copies else { continue };
                    (c.now, c.waits) = (None, false);
                    let broke_off = unasked.is_some() && result.is_err();
                    let failed = result.err().filter(|e| e.kind() != ErrorKind::Interrupted).map(|e| {
                        log::warn!("copies of the games: {e}");
                        why(&e)
                    });
                    let a = &mut self.menu.world.anew;
                    if a.begun && broke_off {
                        (a.begun, a.failed) = (false, failed.clone());
                    }
                    let Some(w) = unasked else {
                        c.failed = failed;
                        self.shelf_changed();
                        self.go_on_copying();
                        self.copies_anew();
                        continue;
                    };
                    if !w.tags.is_empty() {
                        // (there are films and voices now, or a game that nobody knew any more without its files)
                        super::window::use_folders();
                        let language = gather::language();
                        (self.menu.world.games, self.menu.world.campaigns) = (gather::games(), gather::campaigns(language));
                        self.library_campaigns();
                        self.shelf_changed();
                    }
                    // (they came to the page meanwhile, and nobody has looked for them)
                    if ["own-copies", "bought"].contains(&self.menu.page()) {
                        self.look_at_games();
                    }
                    self.go_on_copying();
                    self.copies_anew();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, files: &[&str]) {
        for f in files {
            let p = folder.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, f).unwrap();
        }
    }

    /// Whoever puts off what they are asked about their games is not asked after the next match, nor by the program that
    /// comes in the place of this one.
    #[test]
    fn nobody_is_asked_twice() {
        let told = || {
            let mut next = Command::new("next");
            goes_on(&mut next);
            let told = next.get_envs().any(|(name, value)| name == WAS_PUT_OFF && value.is_some());
            told
        };
        assert_eq!((is_put_off(), told()), (false, false));
        put_off();
        assert_eq!((is_put_off(), told()), (true, true));
    }

    /// The copy may be on a stick, and the note in it names a folder of another computer.
    #[test]
    fn who_gives_what_was_left_out() {
        let top = std::env::temp_dir().join(format!("wusel-giver-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let game = |name: &str, more: &[&str]| {
            let f = top.join(name);
            write(&f, &["loca/SPAE.PA", "loca/SPAD.PA", "BLOCK1.PA", "snd/01.SND"]);
            write(&f, more);
            f
        };
        let he = game("he", &["uplay_install.state", "intro.wmv", "Manual-EN.pdf"]);
        let gog = game("gog", &["goggame-1.info", "intro.wmv"]);
        let disc = game("disc", &["intro.wmv"]);
        assert!([&he, &gog, &disc].iter().all(|f| GameId::S1.is_in(f)));
        // as it was made up to 0.5.5022
        let copy = |name: &str, mark: &str, from: &Path| {
            let f = game(name, &[]);
            write(&f, if mark.is_empty() { &[] } else { std::slice::from_ref(&mark) });
            std::fs::write(f.join("wusel-copy.txt"), format!("from = {}\r\nbytes = 5\r\n", from.display())).unwrap();
            f
        };
        let away = top.join("not here");
        let there = copy("a", "uplay_install.state", &he);
        assert_eq!(giver(GameId::S1, &there, vec![]), Some(he.clone()));
        let stick = copy("b", "uplay_install.state", &away);
        let all = || vec![stick.clone(), there.clone(), gog.clone(), disc.clone(), he.clone()];
        assert_eq!(giver(GameId::S1, &stick, vec![]), None);
        assert_eq!(giver(GameId::S1, &stick, vec![stick.clone(), there.clone(), gog.clone(), disc.clone()]), None, "another edition, or a copy");
        assert_eq!(giver(GameId::S1, &stick, all()), Some(he.clone()));
        // the folder is there, but it is another edition now
        assert_eq!(giver(GameId::S1, &copy("c", "uplay_install.state", &gog), vec![]), None);
        // (nobody knows which edition it is)
        assert_eq!(giver(GameId::S1, &copy("d", "", &away), all()), None);
        // a folder without our note is no copy of ours, whatever it lacks
        assert_eq!(giver(GameId::S1, &game("data/S1", &["uplay_install.state"]), all()), None);

        // it gets what it lacks, once
        let plan = missing_plan(&lends::left_out(GameId::S1, &stick, &he));
        assert_eq!(plan.files().map(|f| f.1.display().to_string()).collect::<Vec<_>>(), ["Manual-EN.pdf", "intro.wmv"]);
        plan.bring(&stick, false, &Watch::default()).unwrap();
        assert!(stick.join("intro.wmv").is_file() && lends::left_out(GameId::S1, &stick, &he).is_empty());
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// Settlers I as the History Edition, made of a few letters.
    fn small_game(at: &Path) {
        write(at, &["loca/SPAE.PA", "BLOCK1.PA", "snd/01.SND", "intro.wmv", "goggame-1.info"]);
    }

    fn paths(all: &[&str]) -> Vec<PathBuf> {
        all.iter().map(PathBuf::from).collect()
    }

    fn read(folder: &Path, file: &str) -> Option<String> {
        std::fs::read_to_string(folder.join(file)).ok()
    }

    /// Whatever somebody does to a copy: it is made anew from the game while that is here, as a whole, and what they have put into
    /// it comes along. Without the game nothing of it is touched.
    #[test]
    fn a_copy_is_made_anew() {
        let top = std::env::temp_dir().join(format!("wusel-right-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copies, watch) = (top.join("game"), top.join("games"), Watch::default());
        small_game(&from);
        let copy = copies.join(GameId::S1.title());
        edition::game_plan(GameId::S1, &from, &[]).carry(&copies, "I", &copy, &watch).unwrap();
        assert_eq!(game_in(&copy), Some(GameId::S1));
        let wrong = || faults(GameId::S1, &copy, &watch).unwrap();
        let renew = |from: &[PathBuf], watch: &Watch| renew(GameId::S1, &copy, from, &wrong(), watch, &|_| {});
        let harm = || {
            ["loca/SPAE.PA", "snd/01.SND"].iter().for_each(|f| carry::unlock(&copy.join(f)));
            std::fs::remove_file(copy.join("loca/SPAE.PA")).unwrap();
            std::fs::write(copy.join("snd/01.SND"), "louder").unwrap();
        };
        assert!(wrong().is_empty());
        write(&copy, &["mine.txt", "loca/mine.txt"]);
        harm();
        assert_eq!(wrong(), paths(&["loca/SPAE.PA", "snd/01.SND"]));
        assert_eq!(game_in(&copy), Some(GameId::S1), "by the name of its folder");
        assert!(!renew(&[], &watch).unwrap() && !renew(std::slice::from_ref(&copy), &watch).unwrap());
        assert_eq!(read(&copy, "snd/01.SND").unwrap(), "louder", "nothing is here to make it from, and nothing goes");

        // stopped at once: the old one is still there as it was
        let stopped = Watch { stop: true.into(), ..Watch::default() };
        assert_eq!(renew(std::slice::from_ref(&from), &stopped).unwrap_err().kind(), ErrorKind::Interrupted);
        assert_eq!((read(&copy, "snd/01.SND").unwrap(), wrong().len()), ("louder".to_owned(), 2));

        // (the shop has brought another version of it since)
        std::fs::write(from.join("snd/01.SND"), "newer").unwrap();
        assert!(renew(std::slice::from_ref(&from), &watch).unwrap() && wrong().is_empty());
        assert_eq!((read(&copy, "snd/01.SND").unwrap(), read(&copy, "loca/SPAE.PA").unwrap()), ("newer".to_owned(), "loca/SPAE.PA".to_owned()));
        assert!(carry::is_locked(&copy.join("snd/01.SND")) && !carry::is_locked(&from.join("snd/01.SND")));
        assert!(copy.join("mine.txt").is_file() && copy.join("loca/mine.txt").is_file());
        assert!(!copies.join(carry::UNFINISHED).exists());

        // one of an earlier version: nothing was locked, and there was no list
        std::fs::remove_file(copy.join("wusel-copy.list")).unwrap();
        carry::unlock_all(&copy);
        assert!(wrong().is_empty() && carry::is_sealed(&copy) && carry::is_locked(&copy.join("loca/SPAE.PA")));
        carry::remove(&copies, &copy).unwrap();
        carry::unlock_all(&top);
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A whole copy is only made anew from the same edition; one that nobody can play with from any, but never from a game that
    /// somebody has changed.
    #[test]
    fn what_a_copy_is_made_anew_from() {
        let top = std::env::temp_dir().join(format!("wusel-maker-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let game = |name: &str, mark: &[&str]| {
            let f = top.join(name);
            write(&f, &["loca/SPAE.PA", "BLOCK1.PA", "snd/01.SND"]);
            write(&f, mark);
            f
        };
        let (gog, other) = (game("gog", &["goggame-1.info"]), game("gog 2", &["goggame-1.info"]));
        // (its files are not those of the History Edition, of which we know the sums)
        let changed = game("he", &["uplay_install.state"]);
        let disc = game("disc", &[]);
        let copy = game("copy", &["goggame-1.info"]);
        std::fs::write(copy.join("wusel-copy.txt"), format!("from = {}\r\nbytes = 5\r\n", top.join("away").display())).unwrap();
        let of = |from: &[&PathBuf], any| maker(GameId::S1, &copy, &from.iter().map(|f| f.to_path_buf()).collect::<Vec<_>>(), any);
        assert!(!is_whole(GameId::S1, &changed) && [&gog, &disc].iter().all(|f| is_whole(GameId::S1, f)));
        assert_eq!(of(&[&changed, &disc, &gog, &other], false), Some(gog.clone()));
        assert_eq!((of(&[&changed, &disc], false), of(&[&changed, &disc], true)), (None, Some(disc.clone())));
        assert_eq!((of(&[&changed], true), of(&[&copy], true)), (None, None));
        // (nobody knows which edition it is: then only the very same folder)
        std::fs::remove_file(copy.join("goggame-1.info")).unwrap();
        assert_eq!(of(&[&disc], false), None);
        std::fs::write(copy.join("wusel-copy.txt"), format!("from = {}\r\nbytes = 5\r\n", disc.display())).unwrap();
        assert_eq!(of(&[&gog, &disc], false), Some(disc.clone()));
        assert_eq!(carry::origin(&copy).unwrap().form, 1, "made before there was a word about it");
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A finished folder that somebody has put there: it is locked, and is not ours to delete.
    #[test]
    fn a_folder_that_was_there_already() {
        let top = std::env::temp_dir().join(format!("wusel-finished-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (folder, watch) = (top.join("games").join(GameId::S1.title()), Watch::default());
        small_game(&folder);
        write(&folder, &["mine.txt"]);
        assert!(take_one(GameId::S1, &folder, &watch).unwrap());
        assert!(!carry::origin(&folder).unwrap().made && carry::is_locked(&folder.join("snd/01.SND")) && !carry::is_locked(&folder.join("mine.txt")));
        assert!(faults(GameId::S1, &folder, &watch).unwrap().is_empty());
        carry::remove(&top.join("games"), &folder).unwrap();
        assert!(folder.join("snd/01.SND").is_file() && !folder.join("wusel-copy.txt").exists());
        // one that somebody has changed is left as it is
        std::fs::remove_file(folder.join("goggame-1.info")).unwrap();
        write(&folder, &["uplay_install.state"]);
        assert!(!take_one(GameId::S1, &folder, &watch).unwrap() && !is_ours(&folder));
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A map that the player has changed in the copy, or thrown away, is theirs.
    #[test]
    fn maps_of_the_player_in_a_copy() {
        let top = std::env::temp_dir().join(format!("wusel-own-maps-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copies, watch) = (top.join("game"), top.join("games"), Watch::default());
        write(&from, &["DATA/MAP_0_Z.LST", "GFX/PALETTE/x", "Worlds/a.swd", "Worlds/b.swd", "goggame-1.info"]);
        let copy = copies.join(GameId::S2.title());
        edition::game_plan(GameId::S2, &from, &[]).carry(&copies, "II", &copy, &watch).unwrap();
        ["Worlds/a.swd", "Worlds/b.swd"].iter().for_each(|f| carry::unlock(&copy.join(f)));
        std::fs::write(copy.join("Worlds/a.swd"), "better").unwrap();
        std::fs::remove_file(copy.join("Worlds/b.swd")).unwrap();
        assert!(faults(GameId::S2, &copy, &watch).unwrap().is_empty());
        assert_eq!(read(&copy, "Worlds/a.swd").unwrap(), "better");
        assert_eq!(carry::sums(&copy).len(), 3);
        // what was thrown away stays away, a new one comes; one that they have worked on may be thrown away later
        let lacks = || {
            let mut all = lends::own_maps(GameId::S2, &copy, &from);
            without_gone(GameId::S2, &copy, &mut all);
            let mut names: Vec<_> = all.into_iter().flat_map(|f| f.names).collect();
            names.sort();
            names
        };
        assert!(lacks().is_empty());
        write(&from, &["Worlds/c.swd"]);
        std::fs::remove_file(copy.join("Worlds/a.swd")).unwrap();
        assert!(faults(GameId::S2, &copy, &watch).unwrap().is_empty());
        assert_eq!(lacks(), paths(&["c.swd"]));
        // they have made another one of that name in the game since
        std::fs::write(from.join("Worlds/b.swd"), "a new one").unwrap();
        assert_eq!(lacks(), paths(&["b.swd", "c.swd"]));
        assert!(lends::is_own_map(GameId::S4, Path::new("Map/user/x.map")) && !lends::is_own_map(GameId::S4, Path::new("Map/Multiplayer/x.map")) && !lends::is_own_map(GameId::S2, Path::new("WORLDS")));
        // made anew, and a second time: the same
        for _ in 0..2 {
            keep_maps(GameId::S2, &copy, &from, &[], &watch).unwrap();
            edition::game_plan(GameId::S2, &from, &[]).anew(&copies, "II", &copy, &watch).unwrap();
            assert!(!copy.join("Worlds/a.swd").exists() && copy.join("Worlds/c.swd").is_file() && lacks().is_empty());
            assert_eq!(read(&copy, "Worlds/b.swd").unwrap(), "a new one");
        }
        // one that they have worked on is there once, as they left it
        carry::unlock(&copy.join("Worlds/b.swd"));
        std::fs::write(copy.join("Worlds/b.swd"), "better").unwrap();
        assert!(faults(GameId::S2, &copy, &watch).unwrap().is_empty());
        edition::game_plan(GameId::S2, &from, &[]).anew(&copies, "II", &copy, &watch).unwrap();
        assert_eq!(read(&copy, "Worlds/b.swd").unwrap(), "better");
        assert!(!copy.join("Worlds/b (2).swd").exists());
        // the game has lost one since: nothing but the copy has it
        std::fs::remove_file(from.join("Worlds/c.swd")).unwrap();
        keep_maps(GameId::S2, &copy, &from, &[], &watch).unwrap();
        edition::game_plan(GameId::S2, &from, &[]).anew(&copies, "II", &copy, &watch).unwrap();
        assert_eq!(read(&copy, "Worlds/c.swd").unwrap(), "Worlds/c.swd");
        assert!(!carry::is_locked(&copy.join("Worlds/c.swd")) && carry::is_locked(&copy.join("GFX/PALETTE/x")));
        carry::unlock_all(&top);
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A program with its things in one folder, and another one that works in two.
    #[test]
    fn two_at_work_on_the_same_copies() {
        let top = std::env::temp_dir().join(format!("wusel-own-alone-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (usual, portable) = (Some(top.join("usual")), Some(top.join("portable")));
        let installed = alone_in(&[usual.clone(), None]).unwrap();
        assert!(alone_in(&[portable.clone(), usual.clone()]).is_none());
        let other = alone_in(&[portable.clone(), None]);
        assert!(other.is_some(), "whoever has to wait holds nothing");
        drop((installed, other));
        assert_eq!(alone_in(&[portable, usual]).map(|l| l.len()), Some(2));
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A copy of an earlier version got its list when the player had already worked on maps in it, and put some into it.
    #[test]
    fn maps_of_the_player_in_an_early_copy() {
        let top = std::env::temp_dir().join(format!("wusel-early-maps-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copies, watch) = (top.join("game"), top.join("games"), Watch::default());
        write(&from, &["DATA/MAP_0_Z.LST", "DATA/MAPS3/one.wld", "DATA/MAPS3/two.wld", "Worlds/a.swd", "Worlds/b.swd", "goggame-1.info"]);
        let copy = copies.join(GameId::S2.title());
        edition::game_plan(GameId::S2, &from, &[]).carry(&copies, "II", &copy, &watch).unwrap();
        // (no list, nothing is locked, and the note has no word about the form)
        carry::unlock_all(&copy);
        std::fs::remove_file(copy.join("wusel-copy.list")).unwrap();
        let note: String = read(&copy, "wusel-copy.txt").unwrap().lines().filter(|l| !l.starts_with("form")).map(|l| format!("{l}\r\n")).collect();
        std::fs::write(copy.join("wusel-copy.txt"), note).unwrap();
        for (file, text) in [("Worlds/a.swd", "better"), ("DATA/MAPS3/one.wld", "another one"), ("DATA/MAPS3/mine.wld", "mine")] {
            std::fs::write(copy.join(file), text).unwrap();
        }
        let names = ["DATA/MAP_0_Z.LST", "DATA/MAPS3/mine.wld", "DATA/MAPS3/one.wld", "DATA/MAPS3/two.wld", "Worlds/a.swd", "Worlds/b.swd"];
        carry::seal(&copy, &paths(&names), &watch).unwrap();
        assert!(carry::origin(&copy).unwrap().form < carry::FORM && faults(GameId::S2, &copy, &watch).unwrap().is_empty());
        keep_maps(GameId::S2, &copy, &from, &[], &watch).unwrap();
        edition::game_plan(GameId::S2, &from, &[]).anew(&copies, "II", &copy, &watch).unwrap();
        let has = |file: &str| read(&copy, file).unwrap_or_default();
        assert_eq!([has("Worlds/a.swd"), has("Worlds/a (2).swd")], ["Worlds/a.swd", "better"]);
        assert_eq!([has("DATA/MAPS3/one.wld"), has("DATA/MAPS3/one (2).wld"), has("DATA/MAPS3/mine.wld")], ["DATA/MAPS3/one.wld", "another one", "mine"]);
        // what nobody has worked on is there once
        assert!(!copy.join("Worlds/b (2).swd").exists() && !copy.join("DATA/MAPS3/two (2).wld").exists());
        assert_eq!(carry::origin(&copy).unwrap().form, carry::FORM);
        carry::unlock_all(&top);
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// One damaged picture of the HD graphics costs nobody the others.
    #[test]
    fn hd_graphics_stay() {
        let top = std::env::temp_dir().join(format!("wusel-hd-right-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copy, watch) = (top.join("patch"), top.join("games").join("IV"), Watch::default());
        write(&from, &["paks/a.pak", "paks/b.pak", "cursor/c.cur"]);
        let hd = hd_of(&copy);
        edition::hd_plan(&from).carry(&top.join("games"), HD, &hd, &watch).unwrap();
        carry::unlock(&hd.join("paks/b.pak"));
        std::fs::write(hd.join("paks/b.pak"), "broken").unwrap();
        let wrong = hd_faults(&hd, &watch).unwrap();
        assert_eq!(wrong, paths(&["paks/b.pak"]));
        let renew = |from: &[PathBuf]| renew_hd(&copy, from, &wrong, &watch, &|_| {}).unwrap();
        assert!(!renew(&[top.join("not here"), hd.clone()]));
        assert!(hd.join("paks/a.pak").is_file() && hd.join("cursor/c.cur").is_file());
        assert!(renew(&[from]) && hd_faults(&hd, &watch).unwrap().is_empty());
        assert_eq!(read(&hd, "paks/b.pak").unwrap(), "paks/b.pak");
        carry::unlock_all(&top);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn which_game_a_folder_is_named_after() {
        let of = |name: &str| game_in(&Path::new("/not/here").join(name));
        assert_eq!([GameId::S1, GameId::S2, GameId::S3, GameId::S4].map(|g| of(g.title())), [GameId::S1, GameId::S2, GameId::S3, GameId::S4].map(Some));
        assert_eq!((of("The Settlers IV 2"), of("The Settlers 12"), of("Something else")), (Some(GameId::S4), Some(GameId::S1), None));
    }
}
