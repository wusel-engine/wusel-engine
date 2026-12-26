// SPDX-License-Identifier: GPL-3.0-or-later

//! What the client does when somebody presses something on the pages.

use super::{Act, Home, MENU, Mission, Opened, Read, folders::Wanted, gather, last_setup, say};
use crate::menu::MenuAction;
use crate::online::{self, HostMap, Target, friends};
use crate::options::{self, Scope};
use crate::platform::ToAccount;
use crate::rooms::Room;
use crate::session::Session;
use crate::{launch, outside, platform, remembered, replay, savegame, settings, updater};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use wusel_catalog::campaigns::Difficulty;
use wusel_match::cheats::is_marked;
use wusel_match::setup::{Device, Machine, MapData, Setup, Wish};
use wusel_match::starts::Spots;
use wusel_match::{GameId, files};
use wusel_menu::Out;
use wusel_menu::world::{Door, Loading, Lobby, Net, Picture};
use wusel_ui::node::Id;
use wusel_ui::ui::{Event, What};

/// Frames until the page "loading" can be seen.
pub(super) const SHOWN: u8 = 3;

impl Home {
    pub(super) fn serve(&mut self, out: Out) {
        match out {
            // ---- matches ----
            Out::Continue => {
                if let Some(id) = self.menu.world.last.as_ref().and_then(|l| l.save.clone()) {
                    self.load(&id);
                }
            }
            Out::Mission { campaign, mission, difficulty } => self.mission(Mission { campaign, id: mission, difficulty }, true),
            Out::OpenMission { campaign, mission, difficulty } => self.mission(Mission { campaign, id: mission, difficulty }, false),
            Out::Speak(of) => {
                let all = &self.menu.world.campaigns;
                let of = of.and_then(|(c, m)| all.iter().find(|x| x.id == c)?.mission(&m)?.speech.clone());
                if let Some(n) = &mut self.noise {
                    n.speak(of.as_deref());
                }
                self.hear_reader();
            }
            Out::OpenAnyway { campaign, missions } => super::keep_progress(|p| p.open_anyway(&campaign, missions)),
            Out::Land => self.survey(),
            Out::OpenMap { path, name, .. } => self.read_map(path, name, None, false),
            Out::OpenKey { key, teams } => {
                // (the menu of the original deals them out as that one did, also on a mirrored map)
                let teams = if self.menu.is_as_it_was() { key.teams(teams) } else { key.sides(teams) };
                self.read_map_with(key.path(), key.title(), None, false, teams);
            }
            Out::Start(setup) => self.start(*setup),
            Out::Simulate(setup) => {
                self.start(*setup);
                self.simulating = true;
            }
            Out::Setup(setup) => {
                if let Some(Room::Host { lobby, .. }) = &mut self.rooms.room {
                    lobby.change(|s| *s = *setup);
                }
            }
            Out::Wish(w) => {
                if let Some(r) = &mut self.rooms.room {
                    r.wish(w);
                }
            }
            Out::Door(door) => self.door(door),
            Out::Say(text) => {
                if let Some(r) = &mut self.rooms.room {
                    r.say(&text);
                }
            }

            // ---- other people's matches ----
            Out::Look(on) => {
                self.browser = on.then(|| online::provider().browser());
                self.menu.world.online.state = if on { Net::Busy } else { Net::Ready };
            }
            Out::Join(id) => self.join(Target::Room { id, secret: None }),
            Out::JoinCode(code) => self.join(Target::Code(code)),
            Out::Watch(id) => self.watch_room(Target::Room { id, secret: None }),
            Out::OtherRelease { version, errand } => self.to_release(version, errand),
            Out::Seek(Some(game)) => {
                self.menu.world.online.seeking = Some((game, 0));
                if let Err(e) = self.rooms.seek() {
                    self.error(&format!("{e:#}"));
                }
                self.menu.refresh(&mut self.ui);
            }
            Out::Seek(None) => {
                self.rooms.stop_seeking();
                self.menu.world.online.seeking = None;
                self.menu.refresh(&mut self.ui);
            }
            Out::AddFriend(name) => self.friend(friends::Op::Add(name)),
            Out::AnswerFriend { id, yes } => {
                if let Ok(id) = id.parse() {
                    self.friend(friends::Op::Answer(id, yes));
                }
            }
            Out::Account(n) => self.account(ToAccount::Number(n)),
            Out::NewAccount(name) => self.account(ToAccount::New(name)),
            Out::LinkAccount(code) => self.account(ToAccount::Link(code)),
            Out::RemoveFriend(name) => self.friend(friends::Op::Remove(name)),

            // ---- savegames and replays ----
            Out::Load(id) => self.load(&id),
            Out::HostSave(id) => {
                let r = self.rooms.host_save(Path::new(&id));
                self.connecting(r);
            }
            Out::FetchSave(id) => self.acts.push(Act::Platform(MenuAction::Download(id))),
            Out::RenameSave { id, name } => {
                let r = savegame::rename(Path::new(&id), &name);
                self.files_changed(r);
            }
            Out::DeleteSave(id) => {
                let r = std::fs::remove_file(&id).with_context(|| id);
                self.files_changed(r);
            }
            Out::RenameReplay { id, name } => {
                let r = replay::rename(Path::new(&id), &name);
                self.files_changed(r);
            }
            Out::DeleteReplay(id) => {
                let r = replay::delete(Path::new(&id));
                self.files_changed(r);
            }
            Out::WatchReplay(id) => self.acts.push(Act::Watch(id.into())),
            Out::ShowReplay { id, door } => {
                self.close_room();
                let r = self.rooms.host_show(Path::new(&id), gather::vis(door), self.joining());
                self.connecting(r);
            }
            Out::WatchFrom(id, second) => self.acts.push(Act::WatchFrom(id.into(), second)),
            Out::ToReplay => self.acts.push(Act::ToReplay),
            Out::Rewatch(second) => self.acts.push(Act::Rewatch(second)),
            Out::KeepReplay { id, keep } => {
                let r = replay::keep(Path::new(&id), keep);
                self.files_changed(r);
            }

            // ---- maps ----
            Out::Describe(path) => self.describe(path),
            Out::Economy(tribe) => self.cook(tribe),
            Out::Duel { armies, place, runs } => self.fight(*armies, place, runs),
            Out::EndDuel => self.stop_fighting(),
            Out::Generate(r) => self.generate(&r),
            Out::MakeKey(key) => self.make_key(key),
            Out::Surprise(r, kept) => self.surprise(&r, &kept),
            Out::OtherGame(r, game) => self.other_game(&r, game),
            Out::CopyRecipe(r) => self.copy_recipe(&r),
            Out::ReadRecipe(json) => self.read_recipe(&json),
            Out::OpenGenerated(r) => self.open_generated(&r),
            Out::EditMap(path) => self.edit_map(path),
            Out::EditGenerated(r) => self.edit_generated(&r),
            Out::Sketch(r) => self.sketch(&r),
            Out::NewMap { game, width, height, players, ground } => self.new_map(game, (width, height), players, ground),
            Out::NewSketch { game, width, height, players } => self.new_sketch(game, (width, height), players),
            Out::Listen { id, pad } => self.listen(&id, pad),
            Out::Unbind { id, pad } => self.unbind(&id, pad),
            Out::ResetKey(id) => self.reset_key(&id),
            Out::ResetKeys(group) => self.reset_keys(group.as_deref()),
            Out::TakeKeys => self.take_keys(),
            Out::Offers(at_once) => self.look_for_offers(at_once),
            Out::CountParts => self.count_parts(),
            Out::FirstDay(parts) => self.start_anew(crate::fresh::Order::Reset(parts)),
            Out::BringBack(id) => self.start_anew(crate::fresh::Order::Back(id)),
            Out::Download(id) => self.download(&id),
            Out::StopDownload(id) => self.stop_download(&id),
            Out::Remove(id) => self.remove(&id),
            Out::ShowFolder(path) if path.is_dir() => _ = outside::folder(&path),
            Out::ShowFolder(path) => _ = outside::folder(path.parent().unwrap_or(&path)),

            Out::Modes => {
                self.menu.world.modes = gather::modes();
                self.menu.refresh(&mut self.ui);
            }

            // ---- computer players ----
            Out::NewMind => self.new_mind(),
            Out::EditMind(id) => self.edit_mind(&id),
            Out::CopyMind(id) => self.copy_mind(&id),
            Out::DeleteMind(id) => self.delete_mind(&id),
            Out::ReadMind(json) => self.read_mind(json),
            Out::TakeMind(m) => self.take_mind(*m),

            // ---- options ----
            Out::Set { key, value } => self.set(&key, value),
            Out::SavePreset(p) => {
                match gather::save_preset(&p) {
                    Ok(own) if own.id == options::active().id => options::set_active(own),
                    Ok(_) => {}
                    Err(e) => self.error(&e.to_string()),
                }
                // (the window may be another)
                self.acts.push(Act::Display);
            }
            Out::DeletePreset { id, kept } => {
                let store = options::store();
                if let Err(e) = kept.map_or_else(|| store.forget(&id), |new| store.delete_as(&id, &new)) {
                    self.error(&e.to_string());
                }
            }
            Out::RestorePreset { id, new } => {
                if let Err(e) = options::store().restore_as(&id, &new) {
                    self.error(&e.to_string());
                }
            }
            Out::KeepMarks(all) => {
                if let Err(e) = options::store().save_marks(all.iter().map(|(id, m)| (id.as_str(), m))) {
                    log::warn!("stars and groups of the presets are not saved: {e}");
                }
            }
            Out::SaveText { name, text } => self.save_text(&name, &text),
            Out::Remember(m) => remembered::set(MENU, m.to_json()),
            Out::SavePlan(p) => {
                if let Err(e) = remembered::save_plan(&p) {
                    self.error(&e.to_string());
                }
            }
            Out::DeletePlan(id) => {
                if let Err(e) = remembered::delete_plan(&id) {
                    self.error(&e.to_string());
                }
            }
            Out::SaveStart(s) => {
                if let Err(e) = remembered::save_start(&s) {
                    self.error(&e.to_string());
                }
            }
            Out::DeleteStart(id) => {
                if let Err(e) = remembered::delete_start(&id) {
                    self.error(&e.to_string());
                }
            }
            Out::UsePreset(id) => {
                if let Some(p) = options::store().load(&id) {
                    options::set_active(p);
                }
                self.acts.push(Act::Display);
                self.options_changed();
            }
            Out::CampaignPreset(n) => settings::update(|s| s.campaign_preset = n.min(2) as u8),
            Out::Folder { tag, folder } => self.folder(&tag, &folder),
            Out::ChooseFolder(tag) => self.acts.push(Act::Choose(Wanted::Game(tag))),
            Out::UseCopy { tag, folder } => self.use_copy(&tag, &folder),
            Out::ForgetCopy(folder) => self.forget_copy(&folder),
            Out::ChooseFile(source) => self.acts.push(Act::Choose(Wanted::Files(source))),
            Out::ChooseShelf(source) => self.acts.push(Act::Choose(Wanted::Shelf(source))),
            Out::HandOver { files, source, copy } => self.hand_over(files, source, copy),
            Out::StopHanding => self.stop_handing(),
            Out::LookInDownloads => self.look_in_downloads(),
            Out::Switch { source, on } => self.switch(&source, on),
            Out::IsCampaign { id, yes } => self.is_campaign(&id, yes),
            Out::Forget(id) => match id.strip_prefix(super::own::ID) {
                Some(copy) => self.drop_copies(vec![copy.into()], false),
                None => self.forget(&id),
            },
            // (the look follows, see `Home::change_look`)
            Out::Original(g) => settings::update(|s| s.original = Some(wusel_menu::world::tag(g).into())),
            Out::Intro(g) => self.acts.push(Act::Intro(g)),
            Out::Manual(g) => _ = files::folder(g).is_some_and(|f| outside::manual(&f)),
            Out::AskAccess => super::folders::ask_access(),
            Out::Rescan => {
                super::folders::look_again();
                self.games_changed();
                self.menu.games_found(&mut self.ui);
            }

            // ---- people ----
            Out::Joining(on) => (self.input.seats.open, self.input.seats.single) = (on, !on && self.menu.world.people.len() < 2),
            Out::LeaveSeat(seat) => self.leave_seat(seat),

            // ---- the rest ----
            Out::Answer { id, answer, .. } => self.answered(&id, answer),
            Out::Web(page) => {
                if !outside::web(&page) {
                    self.error(&page);
                }
            }
            Out::Copy(text) => outside::copy(&text),
            Out::Paste => self.menu.pasted(&mut self.ui, &outside::paste()),
            // (a phone's installer asks first, and ends the app itself)
            Out::RestartNow => self.restart_now(),
            Out::PlayOld => self.past_update(),
            Out::LoadUpdate => updater::load_now(),
            Out::KeepBeside => self.keep_beside(),
            Out::Install => match crate::setup::again() {
                Ok(()) => self.acts.push(Act::Quit),
                Err(e) => self.error(&e.to_string()),
            },
            Out::Installing(step) => self.setup_step(step),
            Out::Own(step) => self.own_step(step),
            Out::Edition(step) => self.edition_step(step),
            Out::Places(step) => self.places_step(step),
            Out::OldPlace(gone) => self.old_place(gone),
            Out::NewsSeen => {
                updater::was_read();
                settings::set_last_seen_version(online::VERSION);
                self.menu.world.news.iter_mut().for_each(|n| n.new = false);
            }
            Out::Welcomed => {
                crate::desktop::settle();
                settings::set_first_launch_done();
                updater::start();
                self.menu.world.first = false;
                settings::set_last_seen_version(online::VERSION);
            }
            Out::Extra => self.acts.extend(platform::get().main_button_clicked().map(Act::Platform)),
            Out::StopLoading => {
                self.close_room();
                (self.opening, self.starting, self.drafting, self.preparing) = (None, None, None, None);
                self.release = Default::default();
                if std::mem::take(&mut self.begun) {
                    // (the page before it was that of the room)
                    self.menu.world.loading = Loading::default();
                    self.menu.home(&mut self.ui);
                } else {
                    self.loaded();
                }
            }
            Out::Next => self.next_mission(),
            Out::Again => self.again(),
            Out::GiveUp(player) => self.acts.push(Act::GiveUp(player)),
            Out::Ended { leave } => self.acts.push(Act::Ended { leave }),
            Out::Cheats(yes) => self.acts.push(Act::Cheats(yes)),
            Out::SaveMatch(name) => self.acts.push(Act::SaveMatch(name)),
            Out::Away(away) => self.acts.push(Act::Away(away)),
            Out::Trick { player, trick } => self.acts.push(Act::Trick { player, trick }),
            Out::AskHelp => self.acts.push(Act::Help),
            // (from the help about what was there before it, not about the help)
            Out::AskReport => self.acts.push(Act::Report { before: self.menu.page() == "help" }),
            Out::SendReport(w) => self.send_report(*w),
            Out::DropReport(id) => self.drop_report(&id),
            Out::Quit => self.acts.push(Act::Quit),
        }
    }

    // ---- waiting ----

    /// The page that says what everybody waits for.
    pub(super) fn loading(&mut self, title: String, picture: Option<Picture>, can_stop: bool) {
        if self.menu.page() != "loading" {
            self.before = self.menu.page();
        }
        self.menu.world.loading = Loading { title, picture, can_stop, ..Loading::default() };
        self.menu.open(&mut self.ui, "loading");
    }

    /// Back to where people were before it.
    pub(super) fn loaded(&mut self) {
        if self.menu.page() == "loading" {
            self.menu.open(&mut self.ui, self.before);
        }
        self.menu.world.loading = Loading::default();
    }

    // ---- maps ----

    fn mission(&mut self, m: Mission, start: bool) {
        let found = self.menu.world.campaigns.iter().find(|c| c.id == m.campaign).and_then(|c| c.mission(&m.id));
        let Some((path, title)) = found.and_then(|f| Some((f.path()?.to_owned(), f.title.show(gather::language())))) else {
            return self.error(&format!("{} {}", m.campaign, m.id));
        };
        self.read_map(path, title, Some(m), start);
    }

    /// Reading a large map takes a moment: somebody else does it.
    pub(super) fn read_map(&mut self, path: PathBuf, title: String, mission: Option<Mission>, start: bool) {
        self.read_map_with(path, title, mission, start, Vec::new());
    }

    /// `teams`: of each player, if somebody knows better than the file.
    pub(super) fn read_map_with(&mut self, path: PathBuf, title: String, mission: Option<Mission>, start: bool, teams: Vec<u8>) {
        if start {
            let picture = mission.as_ref().map(|m| Picture::Mission(m.campaign.clone(), m.id.clone()));
            self.loading(title.clone(), picture, true);
        }
        let host = platform::own_name();
        let open = move || -> Result<Opened> {
            let begun = std::time::Instant::now();
            let mut map = HostMap::open(&path)?;
            map.title = title;
            let read = begun.elapsed();
            let mut setup = map.setup(&host)?;
            log::info!("{}: read in {read:?}, arranged in {:?}", map.title, begun.elapsed() - read);
            if let Some(m) = &mission {
                let level = match m.difficulty {
                    None | Some(Difficulty::Easy) => 0,
                    // (three levels)
                    Some(Difficulty::Hard) if ["wl:", "s4:"].iter().any(|g| m.campaign.starts_with(g)) => 2,
                    Some(_) => 1,
                };
                files::keep(crate::table::kept());
                setup.set_mission(&map.data, &m.campaign, &m.id, level).map_err(anyhow::Error::msg)?;
                setup.changes.clear();
            }
            if teams.iter().any(|t| *t > 0) {
                setup.places.iter_mut().zip(teams).for_each(|(p, t)| p.team = t);
            }
            Ok(Opened { map, setup, mission, start })
        };
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new().name("map".into());
        let thread = thread.spawn(move || _ = tx.send(open().map_err(|e| format!("{e:#}"))));
        match thread {
            // (an answer to an earlier question comes to nothing)
            Ok(_) => self.opening = Some(rx),
            Err(e) => self.error(&e.to_string()),
        }
    }

    pub(super) fn map_read(&mut self, read: Result<Opened, String>) {
        if self.rooms.room.as_ref().is_some_and(|r| !r.is_host()) {
            // asked for before we went to somebody else, who chooses the map
            return self.menu.forget_map();
        }
        match read {
            Ok(Opened { map, mut setup, mission, start }) => {
                if let Some(Room::Host { map: hosted, .. }) = &mut self.rooms.room {
                    *hosted = Some(map.clone());
                }
                if mission.is_none() {
                    settings::update(|s| s.last_map = Some(map.path.clone()));
                }
                // (the page wants to know where a map is that was made for it)
                self.menu.world.last_map = Some(map.path.clone());
                (self.map, self.mission, self.surveying) = (Some(map), mission, None);
                let door = self.door_for.take();
                if !start {
                    self.menu.map_opened(&mut self.ui, Ok(setup));
                    // (others were to come in before there was a map)
                    return door.into_iter().for_each(|d| self.door(d));
                }
                // everybody at this screen plays the player's tribe together
                for p in &self.menu.world.people {
                    setup.apply(0, Wish::Join { local: p.seat as u8, name: p.name.clone(), device: p.device });
                }
                if setup.people.is_empty() {
                    let name = platform::own_name();
                    setup.apply(0, Wish::Join { local: 0, name, device: Device::Mouse });
                }
                (self.menu.world.setup, self.menu.world.machine) = (None, 0);
                self.start(setup);
            }
            Err(why) => {
                // (whoever has pressed the start already goes back to the page of the match)
                if !self.menu.starts_soon() {
                    self.loaded();
                }
                self.menu.map_opened(&mut self.ui, Err(why));
            }
        }
    }

    /// Where on the open map there is room to begin.
    fn survey(&mut self) {
        let Some(map) = self.map.clone() else { return };
        let setup = self.menu.world.setup.as_ref();
        let repeat = setup.map(|s| s.repeat.clone()).unwrap_or_default();
        let rules = setup.map_or(map.game(), |s| s.rules());
        let (tx, rx) = channel();
        let text = |e: anyhow::Error| format!("{e:#}");
        let look = move || Spots::with_rules(&*map.land(&repeat).map_err(text)?, rules, &online::rulebook(true).map_err(text)?);
        match std::thread::Builder::new().name("survey".into()).spawn(move || _ = tx.send(look())) {
            Ok(_) => self.surveying = Some(rx),
            Err(e) => log::warn!("no thread for the land: {e}"),
        }
    }

    fn describe(&mut self, path: PathBuf) {
        let Some(map) = self.menu.world.maps.iter().find(|m| m.path() == Some(&path)).cloned() else { return };
        let (tx, rx) = channel();
        self.reading.push(rx);
        let work = move || {
            let d = wusel_catalog::describe(&map, files::folder(GameId::S4).as_deref(), gather::language());
            _ = tx.send(Read::Described(path, d));
        };
        if let Err(e) = std::thread::Builder::new().name("description".into()).spawn(work) {
            log::warn!("no thread for a description: {e}");
        }
    }

    // ---- the match ----

    /// Begin the match as it is arranged, as soon as the page that says so can
    /// be seen.
    fn start(&mut self, setup: Setup) {
        let repeated = !setup.repeat.is_once();
        let title = if repeated { setup.title() } else { self.map.as_ref().map_or_else(String::new, |m| m.title.clone()) };
        let picture = match (&self.mission, &self.map) {
            _ if repeated => self.menu.match_picture(&setup),
            (Some(m), _) => Some(Picture::Mission(m.campaign.clone(), m.id.clone())),
            // (the one its card had)
            (None, Some(m)) => Some(Picture::MapLarge(m.path.clone())),
            _ => None,
        };
        self.loading(title, picture, false);
        (self.starting, self.simulating) = (Some((SHOWN, Box::new(setup))), false);
    }

    /// Every frame.
    pub(super) fn go_on(&mut self) {
        let Some((frames, _)) = &mut self.starting else { return };
        if *frames > 0 {
            *frames -= 1;
            return;
        }
        let Some((_, setup)) = self.starting.take() else { return };
        if !std::mem::take(&mut self.settled) && setup.starts.choose && setup.starts_chosen() {
            if let Err(e) = self.prepare_land(*setup) {
                self.error(&format!("{e:#}"));
            }
            return;
        }
        options::set_campaign(setup.campaign.then(|| settings::get().campaign_preset.min(2).into()));
        self.menu.world.setup = Some((*setup).clone());
        let hosting = matches!(self.rooms.room, Some(Room::Host { .. }));
        let started = if hosting { self.start_room(*setup) } else { self.start_here(&setup) };
        match started {
            Ok((session, texture_set)) => self.begin(session, texture_set),
            Err(e) => {
                log::warn!("{e:#}");
                options::set_campaign(None);
                self.error(&format!("{e:#}"));
            }
        }
    }

    fn start_room(&mut self, setup: Setup) -> Result<(Session, u32)> {
        if let Some(Room::Host { lobby, .. }) = &mut self.rooms.room {
            lobby.change(|s| *s = setup);
        }
        self.rooms.start()
    }

    fn start_here(&mut self, setup: &Setup) -> Result<(Session, u32)> {
        let map = self.map.as_ref().context("no map")?;
        let game = map.begin(setup)?;
        let me = setup.players_of(0).into_iter().find(|p| *p > 0).unwrap_or(1);
        platform::get().game_started(launch(setup, map).as_ref());
        Ok((Session::local(game, me), map.texture_set().into()))
    }

    /// What the campaign goes on with after the mission played last.
    pub(super) fn mission_after(&self) -> Option<Mission> {
        let m = self.mission.as_ref()?;
        let c = self.menu.world.campaigns.iter().find(|c| c.id == m.campaign)?;
        let next = c.missions.get(self.menu.world.progress.mission_after(c, &m.id)?)?;
        Some(Mission { id: next.id.clone(), ..m.clone() })
    }

    fn next_mission(&mut self) {
        if let Some(m) = self.mission_after() {
            self.mission(m, true);
        }
    }

    /// The same match once more.
    fn again(&mut self) {
        if let Some(m) = self.mission.clone() {
            return self.mission(m, true);
        }
        let last = last_setup().lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (Some(setup), Some(path)) = (last, settings::get().last_map) else { return };
        match HostMap::open(&path) {
            Ok(mut map) => {
                map.title.clone_from(&setup.map.name);
                self.map = Some(map);
                self.start(setup);
            }
            Err(e) => self.error(&format!("{e:#}")),
        }
    }

    fn load(&mut self, id: &str) {
        let path = PathBuf::from(id);
        if path.extension().is_some_and(|e| e == "s4mp") {
            let r = self.rooms.host_save(&path);
            return self.connecting(r);
        }
        self.acts.push(Act::Load(path));
    }

    // ---- others ----

    /// Something was begun that takes a while.
    pub(super) fn connecting(&mut self, r: Result<()>) {
        match r {
            Ok(()) => self.loading(tr!("menu-loading"), None, true),
            Err(e) => {
                self.menu.world.lobby.state = Net::Failed(format!("{e:#}"));
                self.error(&format!("{e:#}"));
            }
        }
    }

    pub(super) fn watch_room(&mut self, target: Target) {
        self.release.going(&target);
        let r = self.rooms.watch(target);
        self.connecting(r);
    }

    pub(crate) fn join(&mut self, target: Target) {
        self.close_room();
        self.release.going(&target);
        let r = self.rooms.join(target);
        self.connecting(r);
    }

    /// The people at this screen as others get to know them.
    pub(super) fn joining(&self) -> Vec<Wish> {
        let one = |p: &wusel_menu::world::Local| Wish::Join { local: p.seat as u8, name: p.name.clone(), device: p.device };
        // (the first one has the name of the account, and that is there already, but for the mark)
        self.menu.world.people.iter().filter(|p| p.seat > 0 || is_marked(&p.name)).map(one).collect()
    }

    /// The people at this screen as those who watch something.
    pub(super) fn watchers(&self) -> Vec<crate::table::Seat> {
        let device = |seat| self.input.seats.device_name(seat, &self.input.devices);
        self.menu.world.people.iter().map(|p| crate::table::Seat { player: None, name: p.name.clone(), device: device(p.seat) }).collect()
    }

    fn friend(&mut self, op: friends::Op) {
        if let Some(b) = &self.browser {
            b.friend_op(op);
        }
    }

    /// Who may come in.
    fn door(&mut self, door: Door) {
        self.close_room();
        if door != Door::Here
            && let Some(map) = &self.map
        {
            let arranged = self.menu.world.setup.clone();
            let opened = self.rooms.host(&map.path, gather::vis(door), move |s| {
                let Some(mut a) = arranged else { return };
                // (the service may know this machine by another name)
                a.machines.retain(|m: &Machine| m.number != 0);
                a.machines.splice(0..0, std::mem::take(&mut s.machines));
                *s = a;
            });
            let state = opened.map_or_else(|e| Net::Failed(format!("{e:#}")), |()| Net::Busy);
            self.menu.world.lobby = Lobby { door, state, ..Lobby::default() };
        } else if door != Door::Here {
            // the map is being chosen or read: then it opens
            self.door_for = Some(door);
            self.menu.world.lobby = Lobby { door, state: Net::Busy, ..Lobby::default() };
        }
        self.menu.refresh(&mut self.ui);
    }

    /// Nobody else is here any more, or this machine leaves the others.
    pub(super) fn close_room(&mut self) {
        self.rooms.leave();
        (self.choosing, self.preparing, self.settled) = (None, None, false);
        (self.shown, self.door_for) = (None, None);
        let w = &mut self.menu.world;
        w.lobby = Lobby::default();
        if std::mem::take(&mut w.machine) != 0 {
            w.setup = None;
        }
        if let Some(s) = &mut w.setup {
            let others: Vec<u32> = s.machines.iter().map(|m| m.number).filter(|n| *n != 0).collect();
            others.into_iter().for_each(|n| s.remove_machine(n));
        }
    }

    // ---- files ----

    fn files_changed(&mut self, r: Result<()>) {
        if let Err(e) = r {
            self.error(&format!("{e:#}"));
        }
        self.menu.world.replays = gather::replays();
        self.saves_changed();
    }

    /// Other games are here, or the texts have another language.
    pub(super) fn games_changed(&mut self) {
        let language = gather::language();
        let w = &mut self.menu.world;
        (w.language, w.games, w.campaigns, w.numbers) = (language, gather::games(), gather::campaigns(language), gather::numbers(language));
        (w.can, w.no_access) = (gather::can(), super::folders::no_access());
        (w.maps, w.maps_done, w.maps_listed) = (Vec::new(), false, false);
        self.look.ask_again();
        if self.awake {
            // (the music and the clicks are those of a game)
            self.wake();
        }
        self.maps = wusel_catalog::MapList::start(super::maps_to_read());
        self.games_for_maps();
        self.library_campaigns();
        self.shelf_changed();
        self.look_along();
        self.menu.refresh(&mut self.ui);
    }

    // ---- options ----

    /// A setting of this machine.
    fn set(&mut self, key: &str, value: i32) {
        if let Some(who) = crate::signals::person(key) {
            return crate::signals::mute(&who, value == 0);
        }
        let Some(o) = options::find(key).filter(|o| o.scope == Scope::Global || o.personal) else { return };
        if let Err(e) = options::set(key, gather::meant(o, value)) {
            return self.error(&e.to_string());
        }
        if o.personal {
            // (the window may be another)
            self.acts.push(Act::Display);
            self.options_changed();
        }
        match key {
            "language" => self.speak(),
            "join_copies" => self.games_changed(),
            "test_versions" => crate::updater::look_anew(),
            "fullscreen" => self.acts.push(Act::Display),
            "fx_volume" | "music_volume" | "work_volume" | "own_music" => {
                if let Some(n) = &mut self.noise {
                    n.set_levels();
                }
            }
            _ => {}
        }
    }

    /// What is not in presets may have other values, and some options are there only with others.
    fn options_changed(&mut self) {
        self.menu.world.options = gather::options();
        self.menu.refresh(&mut self.ui);
    }

    /// Something to share, as a file of the player's.
    fn save_text(&mut self, name: &str, text: &str) {
        let folder = crate::paths::user_dir().join("shared");
        let clean: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
        let clean = clean.trim_matches(['.', ' ']);
        let path = folder.join(format!("{}.txt", if clean.is_empty() { "presets" } else { clean }));
        match wusel_files::replace(&path, text.as_bytes()) {
            Ok(()) => {
                self.ui.notify(&tr!("text-saved", file = path.display().to_string().as_str()), 6.0);
                outside::folder(&folder);
            }
            Err(e) => self.error(&e.to_string()),
        }
    }

    /// In the language that is set now.
    pub(super) fn speak(&mut self) {
        crate::tr::sync_language();
        self.ui.language = crate::tr::language();
        self.ui.done_word = tr!("page-ok");
        // (dates and what is new are words, too)
        let w = &mut self.menu.world;
        (w.replays, w.recent, w.news) = (gather::replays(), super::bench::recent(), gather::news(&w.update));
        self.saves_changed();
        self.menu.speak(&mut self.ui, say());
        self.games_changed();
    }

    // ---- people ----

    fn leave_seat(&mut self, seat: usize) {
        let mut out = Vec::new();
        self.input.seats.leave(seat, &mut out);
        // the pages hear of it like of everything else the seats do
        for (seat, e) in out {
            self.menu.event(&mut self.ui, &Event { seat, page: Id::NONE, id: Id::NONE, index: 0, what: What::Seat(e) });
        }
    }
}

/// The match as the platform keeps it, to start it again on another machine.
/// (Only Settlers IV has that yet.)
fn launch(setup: &Setup, map: &HostMap) -> Option<launch::Launch> {
    let MapData::S4(_) = &*map.data else { return None };
    // (it could not be told about the copies; the savegame has all of them)
    if setup.games() != [GameId::S4] || !setup.repeat.is_once() {
        return None;
    }
    let free = !setup.campaign;
    let views = setup.players_of(0);
    Some(launch::Launch {
        map: map.path.clone(),
        difficulty: setup.difficulty,
        slots: free.then(|| setup.s4_slots()),
        tribes: if free { setup.places.iter().map(|p| p.tribe.map_or(0, |t| t.number)).collect() } else { Vec::new() },
        start_resources: free.then(|| setup.goods.clamp(1, 3)),
        mode: None,
        views: views.get(1..).unwrap_or_default().to_vec(),
        changes: setup.changes_for(GameId::S4).cloned().unwrap_or_default(),
    })
}
