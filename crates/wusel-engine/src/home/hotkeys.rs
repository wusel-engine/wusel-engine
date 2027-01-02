// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys for Settlers IV that somebody has set in Settlers United, whose key file lies in the
//! folder of the game: they can be taken over once, on the page of the keys. The file is only
//! read. It says for each key of the Windows keyboard what it does, alone and with one other key
//! held, by names of its own; those that this program can do as well are matched here.

use serde::Deserialize;
use std::path::Path;
use wusel_input::chord::Chord;

/// In the folder of the game.
const PLACE: &str = "Plugins/HotkeysConfig/default.json";

#[derive(Deserialize)]
struct File {
    hotkeys: Vec<Hotkey>,
}

#[derive(Deserialize)]
struct Hotkey {
    #[serde(rename = "_key")]
    key: String,
    #[serde(default)]
    actions: Vec<Does>,
}

#[derive(Deserialize)]
struct Does {
    #[serde(default)]
    combination: String,
    #[serde(default, rename = "functionToExecute")]
    function: String,
}

/// What the file says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Our name for something (`match.pause`) with its keys.
    pub keys: Vec<(String, Vec<Chord>)>,
    /// So much of it we cannot do.
    pub left: usize,
}

/// There is such a file for the game in this folder.
pub fn is_there(folder: &Path) -> bool {
    folder.join(PLACE).is_file()
}

pub fn read(folder: &Path) -> Option<Found> {
    let file = folder.join(PLACE);
    let found = parse(&crate::paths::text_of(&file));
    if found.is_none() {
        log::warn!("{}: not a file with keys", file.display());
    }
    found
}

fn parse(text: &str) -> Option<Found> {
    let file: File = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let mut found = Found::default();
    let mut left = std::collections::BTreeSet::new();
    for hotkey in &file.hotkeys {
        for does in &hotkey.actions {
            let ours = function(&does.function);
            let Some(chord) = chord(&hotkey.key, &does.combination).filter(|_| !ours.is_empty()) else {
                // (what only works with cheats is not missed)
                if !does.function.contains("Cheat") && does.function != "onReloadHotkeysKey" {
                    left.insert(&does.function);
                }
                continue;
            };
            for id in ours {
                match found.keys.iter_mut().find(|k| k.0 == id) {
                    Some(k) if k.1.contains(&chord) => {}
                    Some(k) => k.1.push(chord),
                    None => found.keys.push((id, vec![chord])),
                }
            }
        }
    }
    found.left = left.len();
    (!found.keys.is_empty()).then_some(found)
}

/// A key as Windows calls it, and what is held with it.
fn chord(key: &str, held: &str) -> Option<Chord> {
    let held = match held {
        "" => "",
        "VK_SHIFT" | "VK_LSHIFT" | "VK_RSHIFT" => "Shift+",
        "VK_CONTROL" | "VK_LCONTROL" | "VK_RCONTROL" => "Ctrl+",
        "VK_MENU" | "VK_LMENU" | "VK_RMENU" => "Alt+",
        _ => return None,
    };
    let mut one = key.chars();
    let input = match (one.next()?, one.next()) {
        // (letters are meant by what is written on them, digits stand in a row)
        (c, None) if c.is_ascii_alphabetic() => format!("'{}'", c.to_ascii_lowercase()),
        (c, None) if c.is_ascii_digit() => format!("Digit{c}"),
        _ => named(key.strip_prefix("VK_")?)?,
    };
    Chord::parse(&format!("{held}{input}"))
}

fn named(key: &str) -> Option<String> {
    if let Some(n) = key.strip_prefix("NUMPAD").and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 10) {
        return Some(format!("Numpad{n}"));
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(format!("F{n}"));
    }
    let name = match key {
        "BACK" => "Backspace",
        "TAB" => "Tab",
        "RETURN" => "Enter",
        "PAUSE" => "Pause",
        "ESCAPE" => "Escape",
        "SPACE" => "Space",
        "PRIOR" => "PageUp",
        "NEXT" => "PageDown",
        "END" => "End",
        "HOME" => "Home",
        "LEFT" => "ArrowLeft",
        "UP" => "ArrowUp",
        "RIGHT" => "ArrowRight",
        "DOWN" => "ArrowDown",
        "SNAPSHOT" => "PrintScreen",
        "INSERT" => "Insert",
        "DELETE" => "Delete",
        "MULTIPLY" => "NumpadMultiply",
        "ADD" => "NumpadAdd",
        "SUBTRACT" => "NumpadSubtract",
        "DECIMAL" => "NumpadDecimal",
        "DIVIDE" => "NumpadDivide",
        "MBUTTON" => "MouseMiddle",
        "XBUTTON1" => "MouseBack",
        "XBUTTON2" => "MouseForward",
        "OEM_PLUS" => "'+'",
        "OEM_COMMA" => "','",
        "OEM_MINUS" => "'-'",
        "OEM_PERIOD" => "'.'",
        // (what is on these depends on the keyboard: by their places on an American one)
        "OEM_1" => "Semicolon",
        "OEM_2" => "Slash",
        "OEM_3" => "Backquote",
        "OEM_4" => "BracketLeft",
        "OEM_5" => "Backslash",
        "OEM_6" => "BracketRight",
        "OEM_7" => "Quote",
        "OEM_102" => "IntlBackslash",
        _ => return None,
    };
    Some(name.into())
}

/// What we call what a function of the file does. Some place whichever of several buildings the
/// tribe has.
fn function(name: &str) -> Vec<String> {
    let one = match name {
        "onSelectNextEntityKey" => "next_of_kind",
        "onSelectPreviousEntityKey" => "previous_of_kind",
        "onSelectNextConstructionSiteKey" => "s4_next_site",
        "onSelectPreviousConstructionSiteKey" => "s4_previous_site",
        "onSelectNextEntityIfBuildingWithSameBuildingStateKey"
        | "onSelectNextEntityIfBuildingWithSameBuildingStateAndPriorityStateKey" => "s4_next_same",
        "onSelectPreviousEntityIfBuildingWithSameBuildingStateKey" => "s4_previous_same",
        "onBuildingPriorityToggleKey" => "s4_priority",
        "onBuildingSetPriorityOFFForAllBuildingsKey" => "s4_no_priority",
        "onGarrisonBuildingKey" => "s4_fill_tower",
        "onUngarrisonBuildingKey" => "s4_empty_tower",
        "onShipUnloadKey" => "s4_unload",
        "onChatClearKey" => "s4_clear_chat",
        "onGameSkipMinuteKey" => "s4_skip_minute",
        "onCenterScreenAtLastSelectionKey" | "onCenterScreenAtLastSelectionKeyAndSelectIt" => "s4_last_place",
        "onDestroyEntityKey" => "demolish",
        "onBuildingChangeWorkingAreaKey" => "work_area",
        "onBuildingPausedToggleKey" => "stop_work",
        "onBuildingPausedToggleAndSetToSameStateForAllBuildingsOfSelectedOneKey" => "stop_work_of_kind",
        "onMenuOpenBuildingsFoundationKey" => "s4_build_basic",
        "onMenuOpenBuildingsMetalKey" => "s4_build_metal",
        "onMenuOpenBuildingsFoodKey" => "s4_build_food",
        "onMenuOpenBuildingsMiscKey" => "s4_build_others",
        "onMenuOpenBuildingsMilitaryKey" => "s4_build_military",
        "onMenuOpenSettlersOverviewKey" => "s4_population",
        "onBuildingPausedToggleSelectNextOneKey" => "s4_stop_next",
        "onBuildingPausedToggleSelectNextOneWithSameBuildingStateKey" => "s4_stop_next",
        "onBuildingPriorityToggleSelectNextOneKey" => "s4_priority_next",
        "onBuildingPriorityToggleAndSetToSameStateForAllBuildingsOfSelectedOneKey" => "s4_priority_kind",
        "onSubmenuSelectedItemSetZeroKey" => "s4_nothing",
        "onSubmenuSelectedItemSetInfKey" => "s4_no_end",
        "onSubmenuSelectedItemAdd5Key" => "s4_more_5",
        "onSubmenuSelectedItemAdd1Key" => "s4_more_1",
        "onSubmenuSelectedItemSub1Key" => "s4_less_1",
        "onSubmenuSelectedItemSub5Key" => "s4_less_5",
        "onMenuOpenBuildingsMiscKeyAndEyecatcherSubmenu" => "s4_ornaments",
        "onMenuOpenExtrasMissionDescription" => "s4_task",
        "onMenuOpenStatsLand" => "s4_statistics_land",
        "onMenuOpenStatsGoods" => "s4_statistics_goods",
        "onMenuOpenStatsFighting" => "statistics",
        "onStartNextEyecatcherPlacementKey" | "onStartNextEyecatcherPlacementKeyAndOpenSubmenu" => "s4_next_ornament",
        "onStartPreviousEyecatcherPlacementKey" | "onStartPreviousEyecatcherPlacementKeyAndOpenSubmenu" => "s4_previous_ornament",
        "onSelectFinishedTOOLSMITH" | "onSelectFinishedTOOLSMITHAndCenterScreen" => "s4_go_toolsmith",
        "onSelectFinishedWEAPONSMITH" | "onSelectFinishedWEAPONSMITHAndCenterScreen" => "s4_go_weaponsmith",
        "onSelectFinishedVEHICLEHALL" | "onSelectFinishedVEHICLEHALLAndCenterScreen" => "s4_go_vehicles",
        "onSelectFinishedBARRACKS" | "onSelectFinishedBARRACKSAndCenterScreen" => "s4_go_barracks",
        "onSelectFinishedSHIPYARD" | "onSelectFinishedSHIPYARDAndCenterScreen" => "s4_go_shipyard",
        "onMenuOpenSettlersKey" => "s4_professions",
        "onMenuOpenSettlersSpecialistsKey" => "s4_specialists",
        "onMenuOpenSettlersFindKey" => "s4_find",
        "onMenuOpenProductionOverviewKey" => "s4_stock",
        // (in the order of the game's own keys for these pages: Y, X, C)
        "onMenuOpenProductionOrderKey" => "s4_shares",
        "onMenuOpenProductionGoodDistributionKey" => "s4_transport",
        "onStartBuildingPlacementOfLastBuildingPlacementKey" => "repeat_building",
        "onRedCrossKey" => "s4_wounded",
        "onRedCrossInvertedKey" => "s4_healthy",
        "onGamePauseKey" => "pause",
        "onZoomInKey" => "zoom_in",
        "onZoomOutKey" => "zoom_out",
        "onScreenJumpToStartPositionKey" => "go_home",
        "onScreenMoveLeftKey" => "scroll_left",
        "onScreenMoveUpKey" => "scroll_up",
        "onScreenMoveRightKey" => "scroll_right",
        "onScreenMoveDownKey" => "scroll_down",
        "onSelectGroupKey0" => "s4_group_0",
        "onAssignSelectionToGroupKey0" => "s4_make_group_0",
        "onGameQuickSaveKey" => "quick_save",
        "onChatHandleLatestMessageKey" => "last_message",
        _ => "",
    };
    let ours = |id: &str| format!("match.{id}");
    if !one.is_empty() {
        return vec![ours(one)];
    }
    let digit = |start: &str| name.strip_prefix(start).and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=9).contains(n));
    if let Some(n) = digit("onSelectGroupKey") {
        return vec![ours(&format!("group_{n}"))];
    }
    if let Some(n) = digit("onAssignSelectionToGroupKey") {
        return vec![ours(&format!("make_group_{n}"))];
    }
    let nth = name.strip_prefix("onStartBuildingPlacementOfCurrentBuildingMenuBuilding").and_then(|n| n.parse::<u8>().ok());
    if let Some(n) = nth.filter(|n| (1..=10).contains(n)) {
        return vec![ours(&format!("s4_nth_{n}"))];
    }
    let Some(houses) = name.strip_prefix("onStartBuildingPlacementOf") else { return Vec::new() };
    let known = |h: &&str| crate::keys::HOUSES.contains(h);
    let whole = match houses {
        "PORT" => "PORTA",
        "SHIPYARD" => "SHIPYARDA",
        other => other,
    };
    let each: Vec<&str> = if known(&whole) { vec![whole] } else { whole.split('_').filter(known).collect() };
    each.into_iter().map(|h| ours(&format!("s4_place_{}", h.to_lowercase()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(found: &Found) -> Vec<(&str, String)> {
        found.keys.iter().map(|(id, chords)| (id.as_str(), Chord::list_text(chords))).collect()
    }

    #[test]
    fn keys_of_a_file() {
        let does = |held: &str, what: &str| format!(r#"{{ "combination": "{held}", "functionToExecute": "{what}" }}"#);
        let key = |key: &str, all: &[String]| format!(r#"{{ "_key": "{key}", "actions": [{}] }}"#, all.join(","));
        let keys = [
            key("G", &[does("", "onGamePauseKey"), does("VK_LCONTROL", "onGameQuickSaveKey")]),
            key("VK_PAUSE", &[does("", "onGamePauseKey")]),
            key("4", &[does("", "onSelectGroupKey4"), does("VK_MENU", "onAssignSelectionToGroupKey4")]),
            key("VK_F6", &[does("VK_SHIFT", "onStartBuildingPlacementOfSHIPYARD"), does("", "onSubmenuToggleVisibilityKey")]),
            key("VK_XBUTTON2", &[does("", "onSelectNextEntityKey"), does("VK_CONTROL", "onCheatToggleShowMapKey")]),
            key("VK_OEM_COMMA", &[does("", "onStartBuildingPlacementOfVINYARD_BEEKEEPERHUT_AGAVEFARMERHUT_SUNFLOWERFARMERHUT")]),
            key("VK_NOBODY", &[does("", "onZoomInKey")]),
        ];
        let text = format!("\u{feff}{{ \"other\": \"VK_CONTROL\", \"hotkeys\": [{}] }}", keys.join(","));
        let found = parse(&text).unwrap();
        assert_eq!(list(&found), [
            ("match.pause", "'g', Pause".into()),
            ("match.quick_save", "Ctrl+'g'".into()),
            ("match.group_4", "Digit4".into()),
            ("match.make_group_4", "Alt+Digit4".into()),
            ("match.s4_place_shipyarda", "Shift+F6".into()),
            ("match.next_of_kind", "MouseForward".into()),
            ("match.s4_place_vinyard", "','".into()),
            ("match.s4_place_beekeeperhut", "','".into()),
            ("match.s4_place_agavefarmerhut", "','".into()),
            ("match.s4_place_sunflowerfarmerhut", "','".into()),
        ]);
        // the submenu, and the key that no keyboard has
        assert_eq!(found.left, 2);
        // everything this names is there
        let keys = crate::keys::Keys::new(Default::default(), &Default::default());
        for (id, _) in &found.keys {
            assert!(keys.all().iter().any(|a| keys.actions.list().iter().any(|i| i.action == *a && i.id == *id)), "{id}");
        }
    }

    #[test]
    fn other_files_have_none() {
        for text in ["", "{}", "[]", "{ \"hotkeys\": 3 }", "{ \"hotkeys\": [] }", "{ \"hotkeys\": [{ \"_key\": \"\", \"actions\": [{}] }] }"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    /// Everything that is matched is something the game can do.
    #[test]
    fn functions_are_real() {
        let keys = crate::keys::Keys::new(Default::default(), &Default::default());
        let text = include_str!("hotkeys.rs");
        let names = text.split('"').filter(|w| ["onMenu", "onSelect", "onStart"].iter().any(|s| w.starts_with(s)) || w.starts_with("on") && w.ends_with("Key"));
        for id in names.flat_map(function) {
            let action = keys.actions.list().iter().find(|i| i.id == id).unwrap_or_else(|| panic!("{id}")).action;
            assert!(keys.has(action), "{id}");
        }
    }
}
