# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Which houses of Widelands (wl4.py) each tribe of The Settlers IV gets."""
EVERY = "market", "scout_house", "weaving_mill", "barracks", "arena", "training_camp", "ferry_yard"
NEEDS = dict(
    roman4=EVERY + ("stonemason", "tavern", "inn", "armor_smithy", "sheep_farm", "deep_mine", "colosseum", "outpost", "barrier", "citadel"),
    viking4=EVERY + ("gamekeeper", "reed_yard", "lime_kiln", "second_brewery", "tavern", "inn", "big_inn", "war_mill", "armor_smithy", "deep_mine", "citadel",
                     "clay_pit", "coal_burner", "berry_farm", "collector", "beekeeper", "fish_breeder", "recycling_centre", "sewing_room", "tailor",
                     "smokery", "second_bakery", "diker", "sentry", "outpost", "high_tower"),
    mayan4=EVERY + ("liana_cutter", "rare_tree_cutter", "gamekeeper", "gold_smelter", "rare_trees", "stone_workshop", "tailor", "cook", "second_brewery",
                    "smokery", "gardening_centre", "second_crop", "drink_farm", "sentry", "high_tower", "citadel"),
    trojan4=EVERY + ("fish_breeder", "gold_spinner", "smokery", "armor_smithy", "second_crop", "spider_farm", "outpost", "high_tower"))


def kind(name):
    """The name that the engine has for a house: scout_house → ScoutHouse."""
    return "".join(w.title() for w in name.split("_"))
