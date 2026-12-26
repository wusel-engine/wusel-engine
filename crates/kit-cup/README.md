# kit-cup

Tournaments for any game: who plays whom, what a result means for everybody after it, who chooses
which map, and where everything is in the picture of the bracket.

It is a model and nothing else: no network, no clock, no files, no drawing, no threads and no
opinion about your game. Whoever runs a cup tells it what has happened and what time it is; a server,
one of the players' machines and a page that only shows it can all run the same code.

- **Formats**: single and double elimination, everybody against everybody (once or twice), Swiss
  (also with a bracket for the best), groups and then a bracket. 2 to 128 people or teams.
- **Around it**: seeds, byes, a match for the third place, best of 1 to 9 (more in semifinals and
  final), signing up with a waiting list, checking in, whoever does not come, giving up, results that
  both sides confirm, a wrong result put right later.
- **Picks and bans** of maps, factions and places to begin: common ways ready made, or steps of
  your own, with a limit of time.
- **The bracket as boxes and lines** in any size, from the left to the right or from both sides to
  the final in the middle, so that a website, a launcher and a game draw the same one.

```rust
use kit_cup::{Cup, Entry, Event, Game, Rules, board::{Shape, Size}};

let now = 1_000; // seconds, from wherever you have them
let rules = Rules { maps: vec!["Harbour".into(), "Old mill".into()], ..Rules::for_people(8) };
let mut cup = Cup::new("Friday cup", rules, 42); // the last number is all the chance there is
for n in 1..=8 {
    cup.sign_up(Entry::one(&format!("Player {n}"), &format!("account-{n}"))).unwrap();
}
cup.apply(Event::Begin, now).unwrap();
let mut played = 0;
while !cup.is_over() {
    for no in cup.ready() {
        cup.call(no, now).unwrap(); // tell both sides; `cup.pass(now)` finds who does not come
        let map = cup.deal(no).map.unwrap(); // start your match on it …
        played += 1; // (every match has an id of its own: one that is told twice counts once)
        let game = Game { winner: Some(0), map, id: format!("match-{played}"), ..Game::default() };
        cup.report(no, game, now).unwrap(); // … and say how it ended
    }
}
println!("{} has won", cup.entries[cup.champion().unwrap() as usize].shown());
let bracket = cup.board(Shape::Long).lay(&Size::default()); // draw `boxes`, `lines` and `heads`
assert_eq!(bracket.boxes.len(), 8); // seven to the final, and one for the third place
```

## Running one on a server

Everything that can happen is an [`Event`]. Let it through [`Cup::apply`] with the time, and keep
what was not refused: [`Cup::replay`] makes the same cup out of it again. A [`Cup`] is also plain
data itself (`serde`), which is checked when it is read, so it can be kept or sent as it is.

- [`Cup::may`] says whether somebody who takes part may send an event themselves.
- [`Cup::pass`] does what is due by the clock (the beginning, whoever is late or too slow) and says
  what it was. Ask it now and then, and write its events down as well.
- [`Cup::ready`] are the duels that can be played now, [`Cup::call`] asks both sides to come.
- [`Game::id`] is what you know a match by. A result that is reported twice counts once.
- [`Cup::hidden`] is the cup as somebody may see it: without the number of its chance, and without
  what the other side has chosen while both choose at once. Send that one.
- [`Cup::page`] is that one together with all that is worked out about it (who plays whom, tables,
  places, titles, the bracket), for pages that do not run this code.

As JSON a cup is the same thing everywhere: what a server keeps is a [`Cup`], what it serves is a
[`Page`], which is a cup with `seen` beside it and reads as a cup as well. Both carry `version`.
Fields may be added without a new number; a cup of an older version can always be read, and
`tests/kept` holds one of every version to make sure.

```json
{ "version": 1, "name": "Friday cup", "rules": { "format": "single", … }, "entries": [ … ],
  "seed": 0, "starts": 0, "order": [0, 1, …], "duels": [ … ],
  "seen": { "phase": "running", "progress": [3, 8], "duels": [ … ], "tables": [], "board": { … },
            "places": [], "waiting": [] } }
```

## Words

A [`Cup`] has [`Entry`]s, who are one person or a team, and [`Duel`]s between two of them. A duel has
one [`Game`] or several. Numbers of entries and duels never change. Everything is whole numbers, and
the same cup is the same on every machine. Names of rounds are values ([`board::Title`]), not texts:
translate them as you like.

## Licence

MIT or Apache-2.0, as you like.
