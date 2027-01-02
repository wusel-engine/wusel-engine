//! A copy gets its place, and goes again. At every moment there is a whole one, and whatever ends the program in the middle:
//! [`tidy`] goes on with it. That works by a word in [`UNFINISHED`] that says which folder is to be where; each step after it
//! can be done again.
//!
//! In the folder of a game there are places that belong to no game ([`ADDED`]): what lies there has a note of its own, comes and
//! goes by itself, and moves along when a new copy takes the place of the old one.

use super::*;

/// Places in the folder of a game for what somebody can have besides it.
pub const ADDED: [&str; 2] = ["Plugins/HDPatch", "Add-ons"];

/// Behind the name of a copy: the folder with what the player had put into it.
const KEPT: &str = "(your files)";

/// What systems put into folders by themselves.
const JUNK: [&str; 4] = ["Thumbs.db", "desktop.ini", ".DS_Store", ".directory"];

/// Those of [`ADDED`] that are there, as seen from the folder and as they are written there.
pub fn added(folder: &Path) -> Vec<PathBuf> {
    ADDED.iter().filter_map(|a| find(folder, a)).collect()
}

/// A folder in this one, however its name is written. Nothing behind a link.
fn find(folder: &Path, path: &str) -> Option<PathBuf> {
    let mut found = PathBuf::new();
    for name in path.split('/') {
        let inside = std::fs::read_dir(folder.join(&found)).ok()?.flatten();
        let named = |e: &std::fs::DirEntry| e.file_name().eq_ignore_ascii_case(name) && e.file_type().is_ok_and(|t| t.is_dir());
        found.push(inside.filter(named).map(|e| e.file_name()).min_by_key(|n| n != name)?);
    }
    Some(found)
}

/// This folder is there, and has nothing of its own in it: [`ADDED`] at most. It is no game, and no broken one.
pub fn only_added(folder: &Path) -> bool {
    fn walk(folder: &Path, added: &[PathBuf], deep: usize) -> bool {
        let Some(all) = std::fs::read_dir(folder).ok().filter(|_| deep < DEEP) else { return false };
        all.into_iter().all(|e| {
            let Ok(e) = e else { return false };
            let path = e.path();
            added.contains(&path) || if e.file_type().is_ok_and(|t| t.is_dir()) { walk(&path, added, deep + 1) } else { JUNK.iter().any(|j| e.file_name() == *j) }
        })
    }
    let added: Vec<_> = added(folder).iter().map(|a| folder.join(a)).collect();
    !is_link(folder) && walk(folder, &added, 0)
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// What is on its way: in [`UNFINISHED`] the new folder, the old one that it takes the place of, and the word about it.
struct Way {
    new: PathBuf,
    old: PathBuf,
    word: PathBuf,
}

/// The endings of the last two.
const OLD: &str = ".old";
const WORD: &str = ".place";

impl Way {
    fn new(copies: &Path, name: &str) -> Way {
        let at = |ending: &str| copies.join(UNFINISHED).join(format!("{name}{ending}"));
        Way { new: at(""), old: at(OLD), word: at(WORD) }
    }

    /// From now on [`tidy`] goes on with it.
    fn begin(&self, copies: &Path, place: &Path) -> Result<()> {
        let seen = place.strip_prefix(copies).ok().and_then(path_to_line).ok_or(ErrorKind::InvalidInput)?;
        crate::replace(&self.word, format!("{seen}\n").as_bytes())
    }

    /// Where it is to be.
    fn place(&self, copies: &Path) -> Option<PathBuf> {
        let text = std::fs::read_to_string(&self.word).ok()?;
        Some(copies.join(path_of_line(text.trim_end_matches(['\r', '\n']))?))
    }

    /// Gives the new folder its place. What was there before goes, but for what is the player's and what is [`ADDED`].
    fn finish(&self, copies: &Path, place: &Path) -> Result<()> {
        if origin(&self.new).is_some() {
            if std::fs::symlink_metadata(place).is_ok() {
                // (somebody has put something else there since it began: all of it stays where it is until that is gone)
                if !is_free(place, true) {
                    return Err(ErrorKind::AlreadyExists.into());
                }
                // (from an earlier time)
                self.rescue(copies, place)?;
                delete(&self.old)?;
                crate::rename(place, &self.old)?;
            }
            let there = || place.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| crate::rename(&self.new, place));
            // (nobody is left without any)
            there().inspect_err(|_| _ = self.old.exists().then(|| crate::rename(&self.old, place)))?;
        }
        self.rescue(copies, place)?;
        List::read(place).filter(|_| !is_link(place)).iter().for_each(|l| l.lock(place));
        _ = std::fs::remove_file(&self.word);
        // (where somebody still has one of its files open, the next start does it)
        _ = delete(&self.old);
        Ok(())
    }

    /// What must not go with the old folder: the player's own files come to the same place in the new one, or into a folder of
    /// their own if there is none. Nothing comes into a folder that is not ours, or through a link.
    fn rescue(&self, copies: &Path, place: &Path) -> Result<()> {
        if !self.old.exists() {
            return Ok(());
        }
        let (is_ours, aside) = (is_free(place, true), kept(copies, place));
        let to = if is_ours && origin(place).is_some() { place } else { &aside };
        for file in &theirs(&self.old) {
            move_in(file, &to.join(file.strip_prefix(&self.old).unwrap_or(file)))?;
        }
        let to = if is_ours { place } else { &aside };
        added(&self.old).iter().try_for_each(|a| move_in(&self.old.join(a), &to.join(a)))
    }
}

fn kept(copies: &Path, place: &Path) -> PathBuf {
    let name = place.file_name().unwrap_or(OsStr::new("Game")).to_string_lossy();
    let of = |n: u32| copies.join(format!("{name} {KEPT}{}", if n > 1 { format!(" {n}") } else { String::new() }));
    (1..).map(of).find(|p| !p.exists()).unwrap_or_else(|| of(1))
}

/// Moves a file or a folder, also where there is one already: two folders become one, and of two files both stay.
fn move_in(from: &Path, to: &Path) -> Result<()> {
    to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    if !to.exists() {
        return crate::rename(from, to);
    }
    if from.is_dir() && !is_link(from) && to.is_dir() {
        for e in std::fs::read_dir(from)? {
            let e = e?;
            move_in(&e.path(), &to.join(e.file_name()))?;
        }
        return std::fs::remove_dir(from);
    }
    if is_same(from, to) {
        unlock(from);
        return std::fs::remove_file(from);
    }
    crate::rename(from, &numbered(to).find(|n| !n.exists()).ok_or(ErrorKind::AlreadyExists)?)
}

/// Two files with the same in them.
fn is_same(a: &Path, b: &Path) -> bool {
    let file = |p: &Path| std::fs::symlink_metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len());
    let sum = |p: &Path| sum_of(p, &Watch::default()).ok();
    file(a).is_some() && file(a) == file(b) && sum(a).is_some() && sum(a) == sum(b)
}

/// A folder of ours, with everything in it. What a link in it leads to stays.
fn delete(folder: &Path) -> Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    unlock_all(folder);
    std::fs::remove_dir_all(folder)
}

/// Gives a folder that is complete in [`UNFINISHED`] its place. `over`: also where an older copy of ours is.
pub fn put(copies: &Path, name: &str, place: &Path, over: bool) -> Result<()> {
    if !is_free(place, over) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let way = Way::new(copies, name);
    way.begin(copies, place)?;
    way.finish(copies, place).inspect_err(|_| {
        // (nothing has happened yet)
        if !way.old.exists() && way.new.exists() {
            _ = std::fs::remove_file(&way.word);
        }
    })
}

/// Whether a copy can come to this place. `over`: also if one of ours is there.
pub fn is_free(place: &Path, over: bool) -> bool {
    std::fs::symlink_metadata(place).is_err() || only_added(place) || over && !is_link(place) && origin(place).is_some_and(|o| o.made)
}

/// All copies in this folder, and those of what somebody can have besides a game, in its folder.
pub fn all(copies: &Path) -> Vec<(PathBuf, Origin)> {
    let inside = |folder: &Path| -> Vec<PathBuf> {
        let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
        all.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != UNFINISHED).map(|e| e.path()).collect()
    };
    let besides = |game: &PathBuf| -> Vec<PathBuf> { added(game).iter().map(|a| game.join(a)).flat_map(|a| inside(&a).into_iter().chain([a])).collect() };
    let games = inside(copies);
    let more: Vec<_> = games.iter().flat_map(besides).collect();
    let mut all: Vec<_> = games.into_iter().chain(more).filter_map(|f| Some((origin(&f)?, f))).map(|(o, f)| (f, o)).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// Files in this copy, and in one that lies in it, that are not in its list: the player's own. Nothing of what is [`ADDED`].
/// Without a list nobody knows of any.
fn theirs(copy: &Path) -> Vec<PathBuf> {
    fn walk(top: &Path, folder: &Path, added: &[PathBuf], list: &List, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (e.path(), e.file_name());
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if added.contains(&path) {
                    continue;
                }
                if origin(&path).is_some() { out.extend(theirs(&path)) } else { walk(top, &path, added, list, out) }
                continue;
            }
            let ours = name == NOTE || name == LIST || path.extension().is_some_and(|e| e == "part") || JUNK.iter().any(|j| name == *j);
            // (a name that cannot be listed may be ours: better one too many is kept)
            if !ours && path.strip_prefix(top).is_ok_and(|p| !list.files.contains_key(p)) {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(list) = List::read(copy) {
        let added: Vec<_> = added(copy).iter().map(|a| copy.join(a)).collect();
        walk(copy, copy, &added, &list, &mut out);
    }
    out
}

/// Deletes a copy of ours, and nothing that is not one. At once out of sight: nobody reads half of it. What the player has put
/// into it stays beside it, in a folder of its own, and what is [`ADDED`] stays where it is. A folder that we have only taken over
/// stays, too: nothing but our two files in it go.
pub fn remove(copies: &Path, copy: &Path) -> Result<()> {
    let whole = origin(copy).filter(|_| !is_link(copy) && copy.starts_with(copies));
    let Some(whole) = whole else {
        return Err(Error::new(ErrorKind::PermissionDenied, format!("{} is not ours", copy.display())));
    };
    if !whole.made {
        return let_be(copy);
    }
    std::fs::create_dir_all(copies.join(UNFINISHED))?;
    let name = |n: u32| format!("{GONE}{}-{n}", std::process::id());
    let free = |n: &u32| !Way::new(copies, &name(*n)).old.exists();
    let way = Way::new(copies, &name((1..).find(free).unwrap_or(1)));
    way.begin(copies, copy)?;
    crate::rename(copy, &way.old).inspect_err(|_| _ = std::fs::remove_file(&way.word))?;
    way.finish(copies, copy)?;
    if way.old.exists() {
        return Err(Error::new(ErrorKind::PermissionDenied, way.old.display().to_string()));
    }
    _ = std::fs::remove_dir(copies.join(UNFINISHED));
    prune(copies, copy);
    Ok(())
}

/// So began the names of folders that are on their way out, also before they had a word with them.
const GONE: &str = "gone-";

/// Folders above it with nothing in them any more, up to the one for all copies.
fn prune(copies: &Path, place: &Path) {
    for folder in place.ancestors().skip(1).take_while(|a| a.starts_with(copies)) {
        if std::fs::remove_dir(folder).is_err() {
            return;
        }
    }
}

/// This folder is the player's again, as it was before [`take_over`].
pub fn let_be(folder: &Path) -> Result<()> {
    unlock_all(folder);
    std::fs::remove_file(folder.join(NOTE))?;
    _ = std::fs::remove_file(folder.join(LIST));
    Ok(())
}

/// A folder that is complete without having come as a copy, with the sums of its files: it gets a note and a list as if it had,
/// and is locked. `made`: by us, from there; else somebody has put it there, and it stays when everything of ours goes.
pub fn take_over(folder: &Path, files: &[(PathBuf, String)], from: &Path, made: bool) -> Result<()> {
    let mut list = List::default();
    for (path, sum) in files {
        if !folder.join(path).is_file() {
            return Err(Error::new(ErrorKind::NotFound, folder.join(path).display().to_string()));
        }
        list.note(folder, path, sum.clone());
    }
    list.write(folder)?;
    crate::replace(&folder.join(NOTE), words(from, list.bytes(), made, super::FORM).as_bytes())?;
    list.lock(folder);
    Ok(())
}

/// This folder of ours is complete, but nobody has read its files yet: it gets the note of a copy, and its list later
/// ([`seal`]).
pub fn sign(folder: &Path, from: &Path) -> Result<()> {
    let bytes = Plan::new(folder, &["".into()]).bytes();
    crate::replace(&folder.join(NOTE), words(from, bytes, true, super::FORM).as_bytes())
}

/// Moves a folder with our note here from somewhere else on the same disk. If that is another one, nothing happens.
pub fn bring_in(copies: &Path, from: &Path, place: &Path) -> Result<()> {
    origin(from).ok_or(ErrorKind::NotFound)?;
    if !is_free(place, false) || is_link(from) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let way = Way::new(copies, &format!("moves-{}", std::process::id()));
    way.begin(copies, place)?;
    let there = crate::rename(from, &way.new).and_then(|()| way.finish(copies, place));
    if there.is_err() && (!way.new.exists() || crate::rename(&way.new, from).is_ok()) {
        _ = std::fs::remove_file(&way.word);
    }
    _ = std::fs::remove_dir(copies.join(UNFINISHED));
    there
}

/// At a start, while nobody else makes copies here: what was on its way to its place gets there, and what was left behind goes.
/// `goes_on`: the names of what somebody still wants to go on with.
pub fn tidy(copies: &Path, goes_on: &dyn Fn(&str) -> bool) {
    let begun = copies.join(UNFINISHED);
    // (we never make it as a link: what lies behind one is somebody else's)
    if is_link(&begun) {
        return;
    }
    let names = || std::fs::read_dir(&begun).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    for name in names().filter_map(|n| n.strip_suffix(WORD).map(str::to_owned)).collect::<Vec<_>>() {
        let way = Way::new(copies, &name);
        let Some(place) = way.place(copies) else {
            // (nothing can have happened after half a word)
            _ = std::fs::remove_file(&way.word);
            continue;
        };
        // (somebody has put something else there meanwhile)
        if way.new.exists() && !way.old.exists() && !is_free(&place, true) {
            _ = std::fs::remove_file(&way.word);
            continue;
        }
        if way.finish(copies, &place).is_ok() {
            prune(copies, &place);
        }
    }
    let waits: Vec<String> = names().filter_map(|n| n.strip_suffix(WORD).map(str::to_owned)).collect();
    for name in names().collect::<Vec<_>>() {
        let waiting = waits.iter().any(|w| name.strip_prefix(w.as_str()).is_some_and(|rest| matches!(rest, "" | OLD | WORD)));
        if waiting || goes_on(&name) {
            continue;
        }
        let path = begun.join(&name);
        if !path.is_dir() || is_link(&path) {
            _ = std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path));
            continue;
        }
        // (an earlier version may have ended before it had moved these, or the word about it is lost)
        let game = name.strip_suffix(OLD).filter(|n| !n.starts_with(GONE)).unwrap_or("Game");
        let to = kept(copies, Path::new(game));
        let mut theirs = theirs(&path).into_iter().chain(added(&path).into_iter().map(|a| path.join(a)));
        if theirs.try_for_each(|f| move_in(&f, &to.join(f.strip_prefix(&path).unwrap_or(&f)))).is_ok() {
            _ = delete(&path);
        }
    }
    _ = std::fs::remove_dir(&begun);
}

/// Deletes what is not complete. `goes_on`: but for these.
pub fn clear(copies: &Path, goes_on: &dyn Fn(&str) -> bool) -> Result<()> {
    tidy(copies, goes_on);
    _ = std::fs::remove_dir(copies);
    let begun = copies.join(UNFINISHED);
    if is_link(&begun) {
        return Ok(());
    }
    let left = std::fs::read_dir(&begun).into_iter().flatten().flatten().any(|e| !goes_on(&e.file_name().to_string_lossy()));
    if left { Err(Error::new(ErrorKind::PermissionDenied, begun.display().to_string())) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test: two games, and the one for the copies.
    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            let top = std::env::temp_dir().join(format!("wusel-place-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&top);
            let place = Place(top);
            place.write("old/Gfx/1", "one").write("old/Map/a", "a").write("old/Plugins/HDPatch/paks/1", "fine");
            place.write("new/Gfx/1", "another").write("new/Map/a", "a").write("new/Map/b", "b");
            place
        }

        fn write(&self, file: &str, text: &str) -> &Place {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
            self
        }

        fn read(&self, file: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(file)).ok()
        }

        fn copies(&self) -> PathBuf {
            self.0.join("games")
        }

        fn plan(&self, game: &str) -> Plan {
            Plan::new(&self.0.join(game), &["Gfx".into(), "Map".into()])
        }

        /// A copy of `old`, with the HD patch in its own folder, a map of the player's and another one in the place of the game's.
        fn old_copy(&self) -> PathBuf {
            let (copies, place, watch) = (self.copies(), self.copies().join("IV"), Watch::default());
            self.plan("old").carry(&copies, "IV", &place, &watch).unwrap();
            Plan::new(&self.0.join("old/Plugins/HDPatch"), &["paks".into()]).carry(&copies, "HD", &place.join("Plugins/HDPatch"), &watch).unwrap();
            self.write("games/IV/Map/mine", "mine").write("games/IV/Map/b", "my own b");
            place
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            unlock_all(&self.0);
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_is_no_game() {
        let p = Place::new("only");
        p.write("games/II/add-ons/10th Anniversary/x", "x").write("games/II/.DS_Store", "").write("games/IV/Plugins/HDPatch/y", "y");
        let (ii, iv) = (p.copies().join("II"), p.copies().join("IV"));
        assert!(only_added(&ii) && only_added(&iv) && !only_added(&p.copies().join("III")));
        assert_eq!(added(&ii), [PathBuf::from("add-ons")]);
        p.write("games/IV/Plugins/other", "");
        assert!(!only_added(&iv) && added(&iv).len() == 1);
        // a game comes to what is there already
        p.plan("new").carry(&p.copies(), "II", &ii, &Watch::default()).unwrap();
        assert_eq!((p.read("games/II/add-ons/10th Anniversary/x").as_deref(), p.read("games/II/Map/b").as_deref()), (Some("x"), Some("b")));
        // (but not to what somebody else has put there)
        assert_eq!(p.plan("new").anew(&p.copies(), "IV", &iv, &Watch::default()).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert!(p.read("games/IV/Plugins/other").is_some());
    }

    fn is_new(p: &Place, when: &str) {
        let text = |f: &str| p.read(&format!("games/IV/{f}"));
        assert_eq!(text("Gfx/1").as_deref(), Some("another"), "{when}");
        assert_eq!((text("Map/b").as_deref(), text("Map/b (2)").as_deref()), (Some("b"), Some("my own b")), "{when}");
        assert_eq!((text("Map/mine").as_deref(), text("Plugins/HDPatch/paks/1").as_deref()), (Some("mine"), Some("fine")), "{when}");
        assert!(!p.copies().join(UNFINISHED).exists(), "{when}");
        assert_eq!(all(&p.copies()).len(), 2, "{when}");
        assert!(look(&p.copies().join("IV"), &Watch::default()).unwrap().is_empty() && is_locked(&p.copies().join("IV/Gfx/1")), "{when}");
    }

    #[test]
    fn a_new_copy_takes_the_place_of_the_old_one() {
        let p = Place::new("anew");
        let place = p.old_copy();
        assert_eq!(p.plan("new").carry(&p.copies(), "IV", &place, &Watch::default()).unwrap_err().kind(), ErrorKind::AlreadyExists);
        p.plan("new").anew(&p.copies(), "IV", &place, &Watch::default()).unwrap();
        is_new(&p, "at once");
    }

    /// Counted with everything that comes between and behind: the system says no in the middle of it otherwise.
    #[test]
    fn how_long_a_path_gets() {
        let p = Place::new("long");
        let (copies, plan) = (p.copies(), p.plan("new"));
        let long = |p: &Path| p.to_string_lossy().encode_utf16().count() + 1;
        let most = plan.files().map(|f| long(f.1)).max().unwrap();
        assert_eq!(plan.longest(&copies, "IV", &copies.join("IV")), long(&copies.join("unfinished").join("IV")) + most + ".part".len());
        assert_eq!(plan.longest(&copies, "IV", &copies.join("x".repeat(300))), long(&copies) + 301 + most + ".part".len());
    }

    /// The program ends after each step: the next start goes on, and nothing is lost.
    #[test]
    fn ended_in_the_middle() {
        for step in 0..7 {
            let p = Place::new(&format!("step{step}"));
            let (copies, place) = (p.copies(), p.old_copy());
            // (what `make` does before)
            p.plan("new").carry(&copies, "other", &copies.join("other"), &Watch::default()).unwrap();
            let way = Way::new(&copies, "IV");
            std::fs::create_dir_all(copies.join(UNFINISHED)).unwrap();
            crate::rename(&copies.join("other"), &way.new).unwrap();
            let steps: [&dyn Fn(); 6] = [
                &|| way.begin(&copies, &place).unwrap(),
                &|| crate::rename(&place, &way.old).unwrap(),
                &|| crate::rename(&way.new, &place).unwrap(),
                &|| move_in(&way.old.join("Map/mine"), &place.join("Map/mine")).unwrap(),
                &|| way.rescue(&copies, &place).unwrap(),
                &|| std::fs::remove_file(&way.word).unwrap(),
            ];
            steps.iter().take(step).for_each(|s| s());
            tidy(&copies, &|_| false);
            if step == 0 {
                // nobody has said where it is to be: the old one stays as it was
                assert_eq!((p.read("games/IV/Gfx/1").as_deref(), p.read("games/IV/Map/b").as_deref()), (Some("one"), Some("my own b")));
                assert!(!copies.join(UNFINISHED).exists());
            } else {
                is_new(&p, &format!("after step {step}"));
            }
        }
    }

    /// The program ends between the old folder and the new one, and somebody puts a game of their own there: it is not ours.
    #[test]
    fn somebody_else_was_faster() {
        let p = Place::new("faster");
        let (copies, place) = (p.copies(), p.old_copy());
        p.plan("new").carry(&copies, "other", &copies.join("other"), &Watch::default()).unwrap();
        let way = Way::new(&copies, "IV");
        std::fs::create_dir_all(copies.join(UNFINISHED)).unwrap();
        crate::rename(&copies.join("other"), &way.new).unwrap();
        way.begin(&copies, &place).unwrap();
        crate::rename(&place, &way.old).unwrap();
        p.write("games/IV/Gfx/1", "theirs");
        for _ in 0..2 {
            tidy(&copies, &|_| false);
            assert_eq!(p.read("games/IV/Gfx/1").as_deref(), Some("theirs"));
            assert!(!place.join("Map").exists() && way.old.join("Map/mine").is_file() && way.new.join("Map/a").is_file());
        }
        // it goes on when that is gone
        std::fs::remove_dir_all(&place).unwrap();
        tidy(&copies, &|_| false);
        is_new(&p, "later");
    }

    /// A copy was on its way out, and a folder of somebody else is in its place now.
    #[test]
    fn a_copy_that_was_going_from_under_another_folder() {
        let p = Place::new("under");
        let (copies, place) = (p.copies(), p.old_copy());
        let way = Way::new(&copies, "gone-1-1");
        std::fs::create_dir_all(copies.join(UNFINISHED)).unwrap();
        way.begin(&copies, &place).unwrap();
        crate::rename(&place, &way.old).unwrap();
        p.write("games/IV/Gfx/1", "theirs");
        tidy(&copies, &|_| false);
        assert!(std::fs::read_dir(&place).unwrap().count() == 1 && p.read("games/IV/Gfx/1").as_deref() == Some("theirs"));
        assert_eq!((p.read("games/IV (your files)/Map/mine").as_deref(), p.read("games/IV (your files)/Plugins/HDPatch/paks/1").as_deref()), (Some("mine"), Some("fine")));
        assert!(!copies.join(UNFINISHED).exists());
    }

    #[test]
    fn a_copy_goes_and_what_is_besides_it_stays() {
        let p = Place::new("goes");
        let (copies, place) = (p.copies(), p.old_copy());
        remove(&copies, &place).unwrap();
        assert!(only_added(&place) && p.read("games/IV/Plugins/HDPatch/paks/1").is_some());
        assert_eq!((p.read("games/IV (your files)/Map/mine").as_deref(), p.read("games/IV (your files)/Map/b").as_deref()), (Some("mine"), Some("my own b")));
        // and then that, too, with the folders above it
        remove(&copies, &place.join("Plugins/HDPatch")).unwrap();
        assert!(!place.exists() && all(&copies).is_empty());
    }

    /// It ended while a copy was on its way out.
    #[test]
    fn a_copy_that_was_going() {
        let p = Place::new("going");
        let (copies, place) = (p.copies(), p.old_copy());
        let way = Way::new(&copies, "gone-1-1");
        way.begin(&copies, &place).unwrap();
        // (not yet)
        tidy(&copies, &|_| false);
        assert!(p.read("games/IV/Map/mine").is_some() && !copies.join(UNFINISHED).exists());
        way.begin(&copies, &place).unwrap();
        crate::rename(&place, &way.old).unwrap();
        // what an earlier version has left behind, and what somebody goes on with
        p.write("games/unfinished/gone-77/Gfx/1", "one").write("games/unfinished/hd.zip.part", "half").write("games/unfinished/III/x", "x");
        tidy(&copies, &|n| n == "hd.zip.part");
        assert!(only_added(&place) && p.read("games/IV (your files)/Map/mine").is_some());
        let left: Vec<_> = std::fs::read_dir(copies.join(UNFINISHED)).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["hd.zip.part"]);
    }

    /// The word about an old copy is lost: nobody knows where it was, and what is the player's stays all the same.
    #[test]
    fn a_copy_without_its_word() {
        let p = Place::new("word");
        let (copies, place) = (p.copies(), p.old_copy());
        let way = Way::new(&copies, "IV");
        for word in [None, Some("half/../a word")] {
            _ = std::fs::create_dir_all(copies.join(UNFINISHED));
            if place.exists() {
                crate::rename(&place, &way.old).unwrap();
            }
            word.iter().for_each(|w| std::fs::write(&way.word, w).unwrap());
            tidy(&copies, &|_| false);
            assert!(!copies.join(UNFINISHED).exists());
            let text = |f: &str| p.read(&format!("games/IV (your files)/{f}"));
            assert_eq!((text("Map/mine").as_deref(), text("Map/b").as_deref(), text("Plugins/HDPatch/paks/1").as_deref()), (Some("mine"), Some("my own b"), Some("fine")));
            assert!(text("Gfx/1").is_none());
        }
    }

    /// A folder that somebody has put there themselves.
    #[test]
    fn taken_over() {
        let p = Place::new("taken");
        p.write("games/III/a", "a").write("games/III/mine", "mine");
        let place = p.copies().join("III");
        let sum = sum_of(&place.join("a"), &Watch::default()).unwrap();
        assert!(take_over(&place, &[("b".into(), sum.clone())], &place, false).is_err() && origin(&place).is_none());
        take_over(&place, &[("a".into(), sum)], &place, false).unwrap();
        assert!(!origin(&place).unwrap().made && is_locked(&place.join("a")) && !is_locked(&place.join("mine")));
        // (by this word earlier versions know what is theirs to delete)
        assert!(!p.read("games/III/wusel-copy.txt").unwrap().lines().any(|l| l.starts_with("from")));
        assert!(look(&place, &Watch::default()).unwrap().is_empty());
        // no copy takes its place, and it stays when our copies go
        assert!(p.plan("new").anew(&p.copies(), "III", &place, &Watch::default()).is_err());
        remove(&p.copies(), &place).unwrap();
        let mut left: Vec<_> = std::fs::read_dir(&place).unwrap().flatten().map(|e| e.file_name()).collect();
        left.sort();
        assert!(left == ["a", "mine"] && !is_locked(&place.join("a")));
    }

    /// Nothing outside of the folder is touched.
    #[cfg(unix)]
    #[test]
    fn links() {
        let p = Place::new("links");
        let (copies, place) = (p.copies(), p.old_copy());
        std::os::unix::fs::symlink(p.0.join("new"), place.join("Map/link")).unwrap();
        std::os::unix::fs::symlink(&place, copies.join("linked")).unwrap();
        assert!(remove(&copies, &copies.join("linked")).is_err() && place.join("Gfx/1").is_file());
        remove(&copies, &place).unwrap();
        assert!(p.read("new/Gfx/1").is_some() && p.read("new/Map/b").is_some());
        // also where the folder for what is not complete is a link
        std::os::unix::fs::symlink(p.0.join("new"), copies.join(UNFINISHED)).unwrap();
        tidy(&copies, &|_| false);
        clear(&copies, &|_| false).unwrap();
        assert!(p.read("new/Gfx/1").is_some() && p.read("new/Map/b").is_some());
    }
}
