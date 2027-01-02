// SPDX-License-Identifier: GPL-3.0-or-later

//! From the options of a preset (`wusel_options`, key and value) to the types of
//! each game's rules, and back. Neither side knows the other.
//!
//! A new option of the rules needs a line in both directions here; the tests
//! below try every value of every option in the table.

use crate::{
    GameId, Match,
    race::{Goal, MINUTES, Race},
    starts::{self, Starts},
};
use wusel_game::agreed::{Agreed, COMPUTERS_PLANT_PATHS, GOODS_EARLY, LEADER_AROUND, PATHS_PLANTED, TOWN_RESTS, TRADES_AT_ONCE};
use wusel_game::game::{LIMIT_GROWS, Tweaks};
use wusel_options::{Game, find, value_in};
use wusel_s2::settings::{
    CatapultLimit, Comparison, DefenderSetting, DemolitionBan, Exploration, GoldDeposits, MilitaryControl, MineBehavior, MineFallback, Objective, OnCapture,
    FirstPace, Options as S2Options, Pace, RankStrength, SeaAttack, Settings as S2Settings, Water,
};
use wusel_s3::state::Options as S3Options;

/// The options everybody shares, by key.
pub type Values = Vec<(String, i32)>;

impl From<GameId> for Game {
    fn from(g: GameId) -> Game {
        match g {
            GameId::S1 => Game::S1,
            GameId::S2 => Game::S2,
            GameId::S3 => Game::S3,
            GameId::S4 => Game::S4,
            GameId::Wl => Game::Widelands,
        }
    }
}

/// Settlers IV has two tables of soldiers: one for matches with others, by which every free match goes, alone or not, and
/// an older one for its missions. Whether a match with these options goes by the older one: only missions do, and only
/// those that are played like Original or as the original. With Wusel (and UBO, which is Wusel) there is one table for all.
pub fn values_alone(values: &[(String, i32)], mission: bool) -> bool {
    mission && wusel_options::most_like(values, Game::S4).0 != wusel_options::RECOMMENDED
}

const START_KINDS: [starts::Kind; 3] = [starts::Kind::Map, starts::Kind::Free, starts::Kind::Areas];
const START_TIMES: [u16; 7] = [0, 30, 60, 90, 120, 180, 300];

/// Where people begin, with these options. The areas themselves are not an option.
pub fn apply_starts(values: &[(String, i32)], to: &mut Starts) {
    let v = |key: &str| usize::try_from(value_in(values, key)).unwrap_or(0);
    to.kind = START_KINDS[v("start_kind").min(START_KINDS.len() - 1)];
    to.choose = v("start_choose") != 0;
    to.time = START_TIMES[v("start_time").min(START_TIMES.len() - 1)];
    to.apart = v("start_apart") as u16;
    to.secret = v("start_secret") != 0;
}

pub fn of_starts(s: &Starts) -> Values {
    let time = START_TIMES.iter().rposition(|t| *t <= s.time).unwrap_or(0);
    let kind = START_KINDS.iter().position(|k| *k == s.kind).unwrap_or(0);
    let all = [
        ("start_kind", kind as i32),
        ("start_choose", s.choose.into()),
        ("start_time", time as i32),
        ("start_apart", s.apart.into()),
        ("start_secret", s.secret.into()),
    ];
    all.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// The options a running match was begun with, whatever the preset says today.
pub fn of(m: &Match) -> Values {
    let s2 = m.s2().map(|g| {
        let mut all = of_s2(&g.settings);
        if m.games() == [GameId::S1] {
            // the rules are the same, but the first game has fewer choices
            all.retain(|(key, _)| wusel_options::find(key).is_some_and(|o| o.fits(&[Game::S1])));
            all.push(("first_fog".into(), i32::from(g.settings.exploration != Exploration::Disabled)));
        }
        all
    });
    let s3 = m.s3().map(|g| of_s3(&g.options));
    let s4 = m.s4().map(|g| of_s4(&g.tweaks));
    let mut all: Values = [s2, s3, s4].into_iter().flatten().flatten().collect();
    if m.s3().is_some() || m.s4().is_some() {
        if m.race().is_some_and(|r| r.goal == Goal::LastSoldier) {
            // (this goal decides itself who has lost)
            all.iter_mut().filter(|(key, _)| key == "no_defeat").for_each(|(_, v)| *v = 0);
        }
        all.extend(of_race(m.race()));
    }
    if m.games().iter().any(|g| matches!(g, GameId::S2 | GameId::S4)) {
        all.push(("cheats".into(), m.cheats().is_rule().into()));
    }
    all
}

/// The goal of a match on a map of Settlers III or IV; `None`: the usual one.
pub fn race(values: &[(String, i32)]) -> Option<Race> {
    let v = |key: &str| usize::try_from(value_in(values, key)).unwrap_or(0);
    let goal = Goal::ALL.get(v("goal")).copied().unwrap_or_default();
    Race::new(goal, MINUTES.get(v("goal_time")).copied().unwrap_or(MINUTES[0]))
}

pub fn of_race(race: Option<&Race>) -> Values {
    let at = |r: &Race| {
        let goal = Goal::ALL.iter().position(|g| *g == r.goal).unwrap_or(0);
        (goal as i32, MINUTES.iter().position(|m| *m == r.minutes).unwrap_or(0) as i32)
    };
    let (goal, time) = race.map_or((0, 0), at);
    values([("goal", goal), ("goal_time", time)])
}

// The values of a choice, in the order of the table. The original comes first.
const PACE: [Pace; 2] = [Pace::Original, Pace::Roots];
const FIRST_PACE: [FirstPace; 2] = [FirstPace::Original, FirstPace::Quick];
const WATER: [Water; 3] = [Water::Inexhaustible, Water::Everywhere, Water::Exhaustible];
const MINES: [MineBehavior; 8] = [
    MineBehavior::Default,
    MineBehavior::Inexhaustible,
    MineBehavior::SlowExhaustion,
    MineBehavior::WorksEverywhere,
    MineBehavior::LastsHalfLonger,
    MineBehavior::Lasts2,
    MineBehavior::Lasts3,
    MineBehavior::Lasts4,
];
/// In the order of `S2Options::mines`.
const MINE_KEYS: [&str; 4] = ["granite_mines", "coal_mines", "iron_mines", "gold_mines"];
const FALLBACK: [MineFallback; 5] =
    [MineFallback::Nothing, MineFallback::Granite25, MineFallback::Granite50, MineFallback::Granite100, MineFallback::LowerGrade];
const GOLD: [GoldDeposits; 5] =
    [GoldDeposits::Keep, GoldDeposits::Remove, GoldDeposits::ToIronOre, GoldDeposits::ToCoal, GoldDeposits::ToGranite];
const WATERWAYS: [u8; 6] = [5, 3, 9, 13, 21, 0];
const SHIPS: [u8; 5] = [2, 0, 1, 3, 4];
const RANKS: [u8; 5] = [4, 3, 2, 1, 0];
const STRENGTH: [RankStrength; 3] = [RankStrength::Medium, RankStrength::Maximum, RankStrength::Minimum];
const CAPTURED: [OnCapture; 3] = [OnCapture::Keep, OnCapture::Enable, OnCapture::Disable];
const CONTROL: [MilitaryControl; 3] = [MilitaryControl::None, MilitaryControl::Minimal, MilitaryControl::Full];
const DEFENDERS: [DefenderSetting; 3] = [DefenderSetting::Free, DefenderSetting::Fixed, DefenderSetting::LimitsReoccupation];
const BAN: [DemolitionBan; 3] = [DemolitionBan::Off, DemolitionBan::UnderAttack, DemolitionBan::NearBorder];
const SEA: [SeaAttack; 3] = [SeaAttack::Off, SeaAttack::HarborsBlock, SeaAttack::Free];
const CATAPULTS: [CatapultLimit; 8] = [
    CatapultLimit::None,
    CatapultLimit::Proportional,
    CatapultLimit::AtMost(0),
    CatapultLimit::AtMost(3),
    CatapultLimit::AtMost(5),
    CatapultLimit::AtMost(10),
    CatapultLimit::AtMost(20),
    CatapultLimit::AtMost(30),
];
/// Minutes of a match for the most goods, by the value; 0 is without end.
const CONTEST: [u16; 10] = [0, 15, 30, 60, 90, 120, 150, 180, 240, 480];
const COMPARISON: [Comparison; 3] = [Comparison::Everybody, Comparison::Allies, Comparison::Nobody];
/// Halves of the usual distance.
const STRANDED: [u8; 4] = [2, 1, 4, 8];

/// The rules of Settlers II with these options. What is not an option (start
/// goods, goal, teams) stays as it is in `settings`.
pub fn apply_s2(values: &[(String, i32)], settings: &mut S2Settings) {
    let v = |key: &str| value_in(values, key);
    let on = |key: &str| v(key) != 0;
    fn of<T: Copy>(list: &[T], v: i32) -> T {
        list[usize::try_from(v).unwrap_or(0).min(list.len() - 1)]
    }
    // an amount: 0 stands for the rules' own number
    let amount = |key: &str, original: i32| if on(key) { v(key) } else { original };

    if on("open_map") {
        settings.exploration = Exploration::Disabled;
    }
    // (a goal of its own is not for a mission: those do not come here)
    if let Ok(n @ 1..) = usize::try_from(v("economy_match")) {
        settings.objective = Objective::Economy { minutes: CONTEST[(n - 1).min(CONTEST.len() - 1)] };
    }
    // the original has no treaties
    settings.locked_teams = !on("treaties");
    let old = S2Options::default();
    settings.options = S2Options {
        pace: of(&PACE, v("pace")),
        first_pace: of(&FIRST_PACE, v("first_pace")),
        refund_quarters: (v("demolition_refund") / 25) as u8,
        refund_in_emergency: on("emergency_refund"),
        water: of(&WATER, v("well_water")),
        endless_fish: on("endless_fish"),
        mines: MINE_KEYS.map(|key| of(&MINES, v(key))),
        mine_fallback: of(&FALLBACK, v("empty_mines")),
        gold_deposits: of(&GOLD, v("gold_deposits")),
        manual_donkey_roads: on("donkey_roads"),
        idle_metalworks: on("idle_metalworks"),
        tool_ordering: on("tool_ordering"),
        custom_build_order: on("build_order"),
        charburner: on("charburner"),
        wine: on("wine"),
        leather: on("leather"),
        trade: on("trade"),
        half_cost_weapons: on("cheap_weapons"),
        auto_flags: on("auto_flags"),
        demolish_exhausted: on("demolish_exhausted"),
        trees_per_animal: amount("trees_per_animal", old.trees_per_animal.into()) as u8,
        sign_durability: (amount("sign_duration", i32::from(old.sign_durability) * 100) / 100) as u8,
        burn_percent: amount("fire_duration", old.burn_percent.into()) as u16,
        foresters_avoid_farms: on("foresters_avoid_farms"),
        foresters_avoid_harbors: on("foresters_avoid_harbors"),
        forester_radius: amount("forester_range", old.forester_radius.into()) as u8,
        woodcutter_radius: amount("woodcutter_range", old.woodcutter_radius.into()) as u8,
        stonemason_radius: amount("stonemason_range", old.stonemason_radius.into()) as u8,
        waterway_length: of(&WATERWAYS, v("waterway_length")),
        ship_speed: of(&SHIPS, v("ship_speed")),
        exploration_scouts: amount("exploration_scouts", old.exploration_scouts.into()) as u8,
        sea_attack: of(&SEA, v("sea_attacks")),
        catapults: of(&CATAPULTS, v("catapult_limit")),
        max_rank: of(&RANKS, v("highest_rank")),
        rank_strength: of(&STRENGTH, v("rank_strength")),
        defenders: of(&DEFENDERS, v("defenders")),
        demolition_ban: of(&BAN, v("demolition_ban")),
        coins_on_capture: of(&CAPTURED, v("captured_coins")),
        armor_on_capture: of(&CAPTURED, v("captured_armor")),
        no_coins_at_first: on("no_coins_at_first"),
        no_armor_at_first: on("no_armor_at_first"),
        no_allied_push: on("no_allied_push"),
        influence: old.influence,
        battlefield_promotion: on("battlefield_promotion"),
        military_control: of(&CONTROL, v("military_control")),
        border_must_be_reachable: on("reachable_borders"),
        peaceful: on("peaceful"),
        peace: peace_of(values),
        train_single_soldier: on("single_promotion"),
        stranded_search_halves: of(&STRANDED, v("stranded_soldiers")),
        foresters_avoid_granite: on("foresters_avoid_granite"),
        more_harbors: on("more_harbors"),
        catapults_hit_allies: on("catapults_hit_allies"),
        statistics: of(&COMPARISON, v("statistics_of_others")),
        settler_limit: v("settler_limit") as u8,
    }
    .checked();
}

/// The options a match of Settlers II was begun with. A value the table does
/// not have becomes the nearest one, or the original.
pub fn of_s2(settings: &S2Settings) -> Values {
    let o = &settings.options;
    fn at<T: PartialEq>(list: &[T], v: &T) -> i32 {
        list.iter().position(|x| x == v).unwrap_or(0) as i32
    }
    let nearest = |list: &[u8], v: u8| {
        let far = |i: &usize| list[*i].abs_diff(v);
        (0..list.len()).min_by_key(far).unwrap_or(0) as i32
    };
    // 0 means "no limit" there, not "very short"
    let waterways = if o.waterway_length == 0 { 5 } else { nearest(&WATERWAYS[..5], o.waterway_length) };
    let catapults = match o.catapults {
        CatapultLimit::AtMost(n) => 2 + nearest(&[0, 3, 5, 10, 20, 30], n),
        other => at(&CATAPULTS, &other),
    };
    let contest = match settings.objective {
        Objective::Economy { minutes } => 1 + at(&CONTEST, &minutes),
        _ => 0,
    };
    let [granite, coal, iron, gold] = o.mines.map(|m| at(&MINES, &m));
    values([
        ("open_map", i32::from(settings.exploration == Exploration::Disabled)),
        ("treaties", (!settings.locked_teams).into()),
        ("pace", at(&PACE, &o.pace)),
        ("first_pace", at(&FIRST_PACE, &o.first_pace)),
        ("demolition_refund", i32::from(o.refund_quarters) * 25),
        ("emergency_refund", o.refund_in_emergency.into()),
        ("well_water", at(&WATER, &o.water)),
        ("endless_fish", o.endless_fish.into()),
        (MINE_KEYS[0], granite),
        (MINE_KEYS[1], coal),
        (MINE_KEYS[2], iron),
        (MINE_KEYS[3], gold),
        ("empty_mines", at(&FALLBACK, &o.mine_fallback)),
        ("gold_deposits", at(&GOLD, &o.gold_deposits)),
        ("donkey_roads", o.manual_donkey_roads.into()),
        ("idle_metalworks", o.idle_metalworks.into()),
        ("tool_ordering", o.tool_ordering.into()),
        ("build_order", o.custom_build_order.into()),
        ("charburner", o.charburner.into()),
        ("wine", o.wine.into()),
        ("leather", o.leather.into()),
        ("trade", o.trade.into()),
        ("cheap_weapons", o.half_cost_weapons.into()),
        ("auto_flags", o.auto_flags.into()),
        ("demolish_exhausted", o.demolish_exhausted.into()),
        ("trees_per_animal", o.trees_per_animal.into()),
        ("sign_duration", i32::from(o.sign_durability) * 100),
        ("fire_duration", o.burn_percent.into()),
        ("foresters_avoid_farms", o.foresters_avoid_farms.into()),
        ("foresters_avoid_harbors", o.foresters_avoid_harbors.into()),
        ("forester_range", o.forester_radius.into()),
        ("woodcutter_range", o.woodcutter_radius.into()),
        ("stonemason_range", o.stonemason_radius.into()),
        ("waterway_length", waterways),
        ("ship_speed", nearest(&SHIPS, o.ship_speed)),
        ("exploration_scouts", o.exploration_scouts.into()),
        ("sea_attacks", at(&SEA, &o.sea_attack)),
        ("catapult_limit", catapults),
        ("highest_rank", nearest(&RANKS, o.max_rank)),
        ("rank_strength", at(&STRENGTH, &o.rank_strength)),
        ("defenders", at(&DEFENDERS, &o.defenders)),
        ("demolition_ban", at(&BAN, &o.demolition_ban)),
        ("captured_coins", at(&CAPTURED, &o.coins_on_capture)),
        ("captured_armor", at(&CAPTURED, &o.armor_on_capture)),
        ("no_coins_at_first", o.no_coins_at_first.into()),
        ("no_armor_at_first", o.no_armor_at_first.into()),
        ("no_allied_push", o.no_allied_push.into()),
        ("battlefield_promotion", o.battlefield_promotion.into()),
        ("military_control", at(&CONTROL, &o.military_control)),
        ("reachable_borders", o.border_must_be_reachable.into()),
        ("peaceful", o.peaceful.into()),
        ("peace_time", choice_of(&PEACE, o.peace)),
        ("single_promotion", o.train_single_soldier.into()),
        ("stranded_soldiers", nearest(&STRANDED, o.stranded_search_halves)),
        ("foresters_avoid_granite", o.foresters_avoid_granite.into()),
        ("more_harbors", o.more_harbors.into()),
        ("catapults_hit_allies", o.catapults_hit_allies.into()),
        ("statistics_of_others", at(&COMPARISON, &o.statistics)),
        ("settler_limit", o.settler_limit.min(3).into()),
        ("economy_match", contest),
    ])
}

/// The rules of Settlers III with these options. They only take away what the
/// map asks for: a mission in which nobody loses by his towers stays one.
pub fn apply_s3(values: &[(String, i32)], options: &mut S3Options) {
    options.fog &= value_in(values, "open_map") == 0;
    options.players_lose &= value_in(values, "no_defeat") == 0;
    options.treaties = value_in(values, "treaties") != 0;
    options.mono_economy = value_in(values, "mono_economy") != 0;
    options.mono_military = value_in(values, "mono_military") != 0;
    options.fast_trails = value_in(values, "fast_trails") != 0;
    options.quick_steps = value_in(values, "quick_steps") != 0;
    options.stock_targets = value_in(values, "stock_targets") != 0;
    options.signs_stay = value_in(values, "signs_stay") != 0;
    options.agreed = wusel_s3::agreed::Agreed {
        peace: peace_of(values),
        axis: value_in(values, "peace_axis") != 0,
        mines: value_in(values, "all_mines") as u8,
        endless_fish: value_in(values, "endless_fish") != 0,
        allied_ferries: value_in(values, "allied_ferries") != 0,
        statistics: value_in(values, "statistics_of_others") as u8,
        given_up: value_in(values, "giving_up") as u8,
    };
    // (Transport+ is a thing of Settlers IV)
    options.transport_order = u8::from(value_in(values, "transport_order") == BALANCED);
}

/// Values of the option `transport_order`: 0 is the original.
const BALANCED: i32 = 1;
const TRANSPORT_PLUS: i32 = 2;

/// The options a match of Settlers III was begun with.
pub fn of_s3(o: &S3Options) -> Values {
    values([
        ("open_map", (!o.fog).into()),
        ("no_defeat", (!o.players_lose).into()),
        ("treaties", o.treaties.into()),
        ("quick_steps", o.quick_steps.into()),
        ("mono_economy", o.mono_economy.into()),
        ("mono_military", o.mono_military.into()),
        ("fast_trails", o.fast_trails.into()),
        ("stock_targets", o.stock_targets.into()),
        ("signs_stay", o.signs_stay.into()),
        ("peaceful", (o.agreed.peace == u16::MAX).into()),
        ("peace_time", choice_of(&PEACE, o.agreed.peace)),
        ("peace_axis", o.agreed.axis.into()),
        ("all_mines", o.agreed.mines.into()),
        ("endless_fish", o.agreed.endless_fish.into()),
        ("allied_ferries", o.agreed.allied_ferries.into()),
        ("statistics_of_others", o.agreed.statistics.into()),
        ("giving_up", o.agreed.given_up.into()),
        ("transport_order", o.transport_order.into()),
    ])
}

/// The rules of Settlers IV with these options.
pub fn s4(values: &[(String, i32)]) -> Tweaks {
    let v = |key: &str| value_in(values, key);
    Tweaks {
        // (the balanced order takes on every transport, too)
        transport_plus: v("transport_order") != 0,
        transport_order: u8::from(v("transport_order") == BALANCED) | if v("transport_limit_grows") != 0 { LIMIT_GROWS } else { 0 },
        settler_limit: v("settler_limit") as u8,
        big_selection: v("big_selection") != 0,
        make_way: v("make_way") != 0,
        sturdy_computers: v("sturdy_computers") != 0,
        keeps_towers: v("computer_towers") == 0,
        no_pioneers: v("computer_pioneers") == 0,
        never_provoked: v("computer_provoked") == 0,
        archers_retreat: v("archers_retreat") != 0,
        signs_stay: v("signs_stay") != 0,
        stock_targets: v("stock_targets") != 0,
        // (the goal of the match, `race`)
        towers_decide_later: false,
        stone_mine: v("stone_mine") != 0,
        blow_counts: v("blow_counts") != 0,
        trade_both_ways: v("trade_both_ways") != 0,
        trade_first: v("trade_first") != 0,
        sign_room: v("sign_room") as u8,
        small_repairs: v("small_repairs") != 0,
        sites_first: v("sites_first") != 0,
        healed_leave: v("healed_leave") != 0,
        site_settings: v("site_settings") != 0,
        tool_line: v("tool_line") != 0,
        pioneer_ways: v("pioneer_ways") != 0,
        pioneers_allies: v("pioneers_allies") != 0,
        tools_left: v("tools_left") as u8,
        priests_place: v("priests_place") != 0,
        houses_heal: v("houses_heal") != 0,
        // (matches from before format 9 only)
        beaten_command: false,
        // (a script's `match.usual_end`)
        script_decides: false,
        united_scripts: v("united_scripts") != 0,
        archers_alike: v("archers_alike") != 0,
        quarter_strength: v("quarter_strength") != 0,
        converted_beside: v("converted_beside") != 0,
        lasting_ground: v("lasting_ground") != 0,
        level_first: v("level_first") != 0,
        seats_count: v("seats_count") != 0,
        unload_there: v("unload_there") != 0,
        dark_full: v("dark_full") != 0,
        agreed: Agreed {
            peace: peace_of(values),
            axis: v("peace_axis") != 0,
            mines: v("all_mines") as u8,
            endless_fish: v("endless_fish") != 0,
            ground: v("ground_stays") as u8,
            allied_ferries: v("allied_ferries") != 0,
            leader_for_all: v("leader_for_all") != 0,
            statistics: v("statistics_of_others") as u8,
            given_up: v("giving_up") as u8
                + if v("beaten_rest") != 0 { TOWN_RESTS } else { 0 }
                + if v("trades_at_once") != 0 { TRADES_AT_ONCE } else { 0 }
                + if v("goods_early") != 0 { GOODS_EARLY } else { 0 }
                + if v("leader_for_all") == 2 { LEADER_AROUND } else { 0 }
                + [0, COMPUTERS_PLANT_PATHS, PATHS_PLANTED][v("paths_planted").min(2) as usize],
            wall: v("peace_wall") as u8,
            later: MACHINES.get(v("peace_machines") as usize).map_or(0, |m| *m as u8),
        },
    }
}

/// Minutes of peace, by the choice in the table.
const PEACE: [u16; 10] = [0, 10, 15, 20, 30, 45, 60, 90, 120, 180];
/// Minutes that war machines and saboteurs wait after it, by the choice in the table.
const MACHINES: [u16; 3] = [0, 15, 30];

/// How long nobody can attack, in minutes; [`u16::MAX`]: never.
fn peace_of(values: &[(String, i32)]) -> u16 {
    if value_in(values, "peaceful") != 0 {
        return u16::MAX;
    }
    PEACE.get(value_in(values, "peace_time").max(0) as usize).copied().unwrap_or(0)
}

/// The minutes of a value of the option `peace_time`.
pub fn peace_minutes(value: i32) -> u16 {
    PEACE.get(value.max(0) as usize).copied().unwrap_or(0)
}

/// The value of the option `peace_time` for so many minutes.
pub fn peace_time(minutes: u16) -> i32 {
    choice_of(&PEACE, minutes)
}

fn choice_of(list: &[u16], minutes: u16) -> i32 {
    list.iter().position(|m| *m == minutes).unwrap_or(0) as i32
}

/// The options a match of Settlers IV was begun with.
pub fn of_s4(t: &Tweaks) -> Values {
    values([
        ("transport_order", if t.balanced() { BALANCED } else { i32::from(t.transport_plus) * TRANSPORT_PLUS }),
        ("transport_limit_grows", (t.transport_order & LIMIT_GROWS != 0).into()),
        ("settler_limit", t.settler_limit.into()),
        ("big_selection", t.big_selection.into()),
        ("make_way", t.make_way.into()),
        ("sturdy_computers", t.sturdy_computers.into()),
        ("computer_towers", (!t.keeps_towers).into()),
        ("computer_pioneers", (!t.no_pioneers).into()),
        ("computer_provoked", (!t.never_provoked).into()),
        ("archers_retreat", t.archers_retreat.into()),
        ("signs_stay", t.signs_stay.into()),
        ("stock_targets", t.stock_targets.into()),
        ("stone_mine", t.stone_mine.into()),
        ("blow_counts", t.blow_counts.into()),
        ("trade_both_ways", t.trade_both_ways.into()),
        ("trade_first", t.trade_first.into()),
        ("sign_room", t.sign_room.into()),
        ("small_repairs", t.small_repairs.into()),
        ("sites_first", t.sites_first.into()),
        ("healed_leave", t.healed_leave.into()),
        ("site_settings", t.site_settings.into()),
        ("tool_line", t.tool_line.into()),
        ("pioneer_ways", t.pioneer_ways.into()),
        ("pioneers_allies", t.pioneers_allies.into()),
        ("tools_left", t.tools_left.into()),
        ("priests_place", t.priests_place.into()),
        ("houses_heal", t.houses_heal.into()),
        ("united_scripts", t.united_scripts.into()),
        ("archers_alike", t.archers_alike.into()),
        ("quarter_strength", t.quarter_strength.into()),
        ("converted_beside", t.converted_beside.into()),
        ("lasting_ground", t.lasting_ground.into()),
        ("level_first", t.level_first.into()),
        ("seats_count", t.seats_count.into()),
        ("unload_there", t.unload_there.into()),
        ("dark_full", t.dark_full.into()),
        ("peaceful", (t.agreed.peace == u16::MAX).into()),
        ("peace_time", choice_of(&PEACE, t.agreed.peace)),
        ("peace_wall", t.agreed.wall.into()),
        ("peace_machines", choice_of(&MACHINES, t.agreed.later.into())),
        ("peace_axis", t.agreed.axis.into()),
        ("all_mines", t.agreed.mines.into()),
        ("endless_fish", t.agreed.endless_fish.into()),
        ("ground_stays", t.agreed.ground.into()),
        ("allied_ferries", t.agreed.allied_ferries.into()),
        ("leader_for_all", if t.agreed.leader_around() { 2 } else { t.agreed.leader_for_all.into() }),
        ("paths_planted", t.agreed.paths_planted().into()),
        ("statistics_of_others", t.agreed.statistics.into()),
        ("giving_up", t.agreed.leaves().into()),
        ("beaten_rest", t.agreed.town_rests().into()),
        ("trades_at_once", t.agreed.trades_at_once().into()),
        ("goods_early", t.agreed.goods_early().into()),
    ])
}

fn values<const N: usize>(list: [(&str, i32); N]) -> Values {
    list.into_iter().map(|(key, v)| (key.to_owned(), find(key).map_or(v, |o| o.clean(v)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use wusel_options::{OPTIONS, Preset, Scope};

    fn s2(values: &[(String, i32)]) -> S2Settings {
        let mut s = S2Settings::default();
        apply_s2(values, &mut s);
        s
    }

    fn s3(values: &[(String, i32)]) -> S3Options {
        let mut s = S3Options::default();
        apply_s3(values, &mut s);
        s
    }

    /// Every value of every shared option comes out of the rules' types as it
    /// went in, and only that one.
    #[test]
    fn there_and_back() {
        // of the lobby or the client, not of the rules
        let elsewhere = ["shared_tribes", "match_speed", "host_speed", "coop_campaign", "debug_build_key", "more_tribes", "tribes", "repeat_map", "same_tribes", "goal", "goal_time", "cheats", "handicap"];
        let elsewhere = |key: &str| elsewhere.contains(&key) || key.starts_with("start_");
        // (the first game has the rules of the second one, and a few options for itself)
        let own = |key: &str| ["first_pace", "settler_limit"].contains(&key);
        type Turn = fn(&[(String, i32)]) -> Values;
        let games: [(Game, Turn); 3] =
            [(Game::S2, |v| of_s2(&s2(v))), (Game::S3, |v| of_s3(&s3(v))), (Game::S4, |v| of_s4(&s4(v)))];
        for (game, turn) in games {
            let mut expected = turn(&[]);
            assert!(expected.iter().all(|(_, v)| *v == 0), "nothing said is the original: {expected:?}");
            let known: BTreeSet<_> = expected.iter().map(|(k, _)| k.clone()).collect();
            let table: Vec<_> = OPTIONS
                .iter()
                .filter(|o| o.scope == Scope::Rule && !elsewhere(o.key))
                .filter(|o| o.fits(&[game]) || (game == Game::S2 && own(o.key)))
                .collect();
            assert_eq!(known, table.iter().map(|o| o.key.to_owned()).collect(), "{game:?}");
            for o in table {
                let at = expected.iter().position(|(k, _)| k == o.key).unwrap();
                let mut v = o.step(0, 1);
                while v != 0 {
                    // (a value that this game does not have is the original there)
                    expected[at].1 = o.in_games(v, &[game]);
                    assert_eq!(turn(&[(o.key.into(), v)]), expected, "{game:?}: {} = {v}", o.key);
                    v = o.step(v, 1);
                }
                expected[at].1 = 0;
            }
        }
    }

    /// Up to 0.5 there were two options about transports: matches and presets of that time mean what
    /// they meant.
    #[test]
    fn transports_of_older_matches() {
        for (plus, order, now) in [(0, 0, 0), (1, 0, TRANSPORT_PLUS), (0, 1, BALANCED), (1, 1, BALANCED)] {
            let old = vec![("transport_plus".to_owned(), plus), ("transport_order".to_owned(), order)];
            let t = s4(&old);
            assert_eq!((t.transport_order, t.transport_plus || order == 1), (order as u8, plus == 1 || order == 1), "{plus} {order}");
            assert_eq!((value_in(&old, "transport_order"), value_in(&of_s4(&t), "transport_order")), (now, now));
            assert_eq!(s3(&old).transport_order, order as u8);
            let mut new = old.clone();
            wusel_options::renew_rules(&mut new);
            assert_eq!(new, [("transport_order".to_owned(), now)]);
            // a savegame of that time
            let kept = Tweaks { transport_plus: plus == 1, transport_order: order as u8, ..Tweaks::default() };
            assert_eq!(value_in(&of_s4(&kept), "transport_order"), now);
            assert!(!t.limit_grows() && !kept.limit_grows() && value_in(&of_s4(&kept), "transport_limit_grows") == 0);
        }
    }

    /// The limit that grows is one of the original's order; with the others it stays what was chosen and does nothing.
    #[test]
    fn only_the_original_order_has_a_limit() {
        for (order, grows) in [(0, true), (BALANCED, false), (TRANSPORT_PLUS, false)] {
            let t = s4(&[("transport_order".to_owned(), order), ("transport_limit_grows".to_owned(), 1)]);
            assert_eq!((t.limit_grows(), t.balanced(), t.transport_plus), (grows, order == BALANCED, order != 0), "{order}");
            assert_eq!([value_in(&of_s4(&t), "transport_order"), value_in(&of_s4(&t), "transport_limit_grows")], [order, 1]);
        }
    }

    #[test]
    fn goals_there_and_back() {
        let turn = |goal: i32, time: i32| of_race(race(&[("goal".into(), goal), ("goal_time".into(), time)]).as_ref());
        let option = |key: &str| OPTIONS.iter().find(|o| o.key == key).unwrap();
        for (key, n) in [("goal", Goal::ALL.len()), ("goal_time", MINUTES.len())] {
            assert!(matches!(option(key).kind, wusel_options::Kind::Choice(all) if all.len() == n), "{key}");
        }
        assert!(race(&[]).is_none() && race(&[("goal_time".into(), 3)]).is_none());
        for goal in 1..Goal::ALL.len() as i32 {
            for time in 0..MINUTES.len() as i32 {
                assert_eq!(turn(goal, time), [("goal".to_owned(), goal), ("goal_time".to_owned(), time)]);
            }
        }
        // the table says the same minutes
        if let wusel_options::Kind::Choice(all) = option("goal_time").kind {
            assert_eq!(all.iter().map(|c| c.0.parse().unwrap()).collect::<Vec<u16>>(), MINUTES);
        }
    }

    #[test]
    fn starts_there_and_back() {
        let turn = |v: &[(String, i32)]| {
            let mut s = Starts::default();
            apply_starts(v, &mut s);
            of_starts(&s)
        };
        let none = turn(&[]);
        assert!(none.iter().all(|(_, v)| *v == 0) && Starts::default().kind == starts::Kind::Map);
        let table: Vec<_> = OPTIONS.iter().filter(|o| o.key.starts_with("start_")).collect();
        assert_eq!(none.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), table.iter().map(|o| o.key).collect::<Vec<_>>());
        for (at, o) in table.iter().enumerate() {
            let mut v = o.step(0, 1);
            while v != 0 {
                let mut expected = none.clone();
                expected[at].1 = v;
                assert_eq!(turn(&[(o.key.into(), v)]), expected);
                v = o.step(v, 1);
            }
        }
    }

    #[test]
    fn vanilla_is_the_original() {
        let vanilla = Preset::builtin(0).rules(&Game::ALL);
        assert_eq!(s2(&vanilla), S2Settings { locked_teams: true, ..Default::default() });
        assert_eq!(s3(&vanilla), Default::default());
        // (what those who play better than the original's may do: there are none)
        assert_eq!(s4(&vanilla), Tweaks { keeps_towers: true, no_pioneers: true, never_provoked: true, ..Default::default() });
        let recommended = s2(&Preset::builtin(2).rules(&[Game::S2])).options;
        assert!(recommended.idle_metalworks && recommended.tool_ordering && recommended.sign_durability == 3);
    }

    #[test]
    fn what_the_table_does_not_have() {
        let mut s = S2Settings::default();
        s.options.catapults = CatapultLimit::AtMost(12);
        s.options.waterway_length = 200;
        s.options.trees_per_animal = 255;
        let v = of_s2(&s);
        assert_eq!(["catapult_limit", "waterway_length", "trees_per_animal"].map(|k| value_in(&v, k)), [5, 4, 40]);
    }

    /// A mission without defeat keeps its rule whatever the preset says.
    #[test]
    fn the_map_comes_first() {
        let mut o = S3Options { players_lose: false, ..Default::default() };
        apply_s3(&[], &mut o);
        assert!(!o.players_lose && o.fog);
    }
}
