// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What ships are called.

use crate::data::Nation;

pub const COUNT: usize = 55;

pub fn names(nation: Nation) -> &'static [&'static str; COUNT] {
    match nation {
        Nation::Africans => &AFRICANS,
        Nation::Japanese => &JAPANESE,
        Nation::Romans => &ROMANS,
        Nation::Vikings => &VIKINGS,
    }
}

#[rustfmt::skip]
const AFRICANS: [&str; COUNT] = [
    "Aica", "Aida", "Ainra", "Alayna", "Alisha", "Alma", "Amila", "Anina", "Armina", "Banu", "Baya",
    "Bea", "Bia", "Bisa", "Cheche", "Dafina", "Daria", "Dina", "Do", "Dofi", "Efia", "Erin", "Esi",
    "Esra", "Fahari", "Faraya", "Fujo", "Ghiday", "Habiaba", "Hajunza", "Ina", "Layla", "Lenia",
    "Lillian", "Malika", "Mona", "Naja", "Neriman", "Nyela", "Olufunmilayo", "Panyin", "Rayyan",
    "Rhiannon", "Safiya", "Sahra", "Selda", "Senna", "Shaira", "Shakira", "Sharina", "Sinah",
    "Suada", "Sulamith", "Tiada", "Yelda",
];

#[rustfmt::skip]
const JAPANESE: [&str; COUNT] = [
    "Ai", "Aiko", "Aimi", "Akemi", "Amaya", "Aoi", "Ayaka", "Ayano", "Beniko", "Chiyo", "Chiyoko",
    "Emi", "Fumiko", "Haruka", "Hiroko", "Hotaru", "Kaori", "Kasumi", "Kazuko", "Kazumi", "Keiko",
    "Kiriko", "Kumiko", "Mai", "Mayumi", "Megumi", "Midori", "Misaki", "Miu", "Moe", "Nanami",
    "Naoko", "Naomi", "Natsuki", "Noriko", "Reika", "Sachiko", "Sadako", "Sakura", "Satsuki",
    "Sayuri", "Setsuko", "Shigeko", "Teiko", "Tomomi", "Umeko", "Yoko", "Yoshiko", "Youko",
    "Yukiko", "Yumi", "Yumiko", "Yuna", "Yuuka", "Yuzuki",
];

#[rustfmt::skip]
const ROMANS: [&str; COUNT] = [
    "Antia", "Ateia", "Aurelia", "Camilia", "Claudia", "Duccia", "Epidia", "Equitia", "Fabia",
    "Galeria", "Helvetia", "Iunia", "Iusta", "Iuventia", "Lafrenia", "Livia", "Longinia", "Maelia",
    "Maxima", "Nigilia", "Nipia", "Norbana", "Novia", "Orania", "Otacilia", "Petronia", "Pinaria",
    "Piscia", "Pisentia", "Placidia", "Quintia", "Quirinia", "Rusonia", "Rutilia", "Sabucia",
    "Sallustia", "Salonia", "Salvia", "Scribonia", "Secundia", "Secundinia", "Tadia", "Talmudia",
    "Tanicia", "Tertinia", "Tita", "Ulpia", "Umbrenia", "Valeria", "Varia", "Vassenia", "Vatinia",
    "Vedia", "Velia", "Verania",
];

#[rustfmt::skip]
const VIKINGS: [&str; COUNT] = [
    "Adelberga", "Adelgund", "Adelheid", "Adelinde", "Alsuna", "Alwina", "Amelinde", "Astrid",
    "Baltrun", "Bernhild", "Bothilde", "Dagny", "Dankrun", "Eldrid", "Erlgard", "Fehild", "Ferun",
    "Frauke", "Freya", "Gerda", "Gesa", "Gismara", "Hella", "Henrike", "Hilke", "Ida", "Irma",
    "Irmlinde", "Isantrud", "Kunheide", "Kunigunde", "Lioba", "Lykke", "Marada", "Margard",
    "Merlinde", "Minnegard", "Nanna", "Norwiga", "Oda", "Odarike", "Osrun", "Raginhild", "Raskild",
    "Rinelda", "Runa", "Runhild", "Salgard", "Sarhild", "Tanka", "Tyra", "Ulla", "Uta", "Walda",
    "Wiebke",
];
