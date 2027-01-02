# The file of a match: `.wuselmatch`

Every match is written down while it is played, in one file that is its savegame and its recording: whoever
opens it plays on, or watches. This page describes the file for people with other programs, and says why it is made
like this. The code is in `crates/wusel-engine/src/replay/`: `file.rs` is the form, `matches.rs` says what is written when.

Savegames (`.wuselsave`, `.s4save`, `.s4mp`) and recordings (`.wuselreplay`) of every release are read as before, and nobody
converts them.

## The form

All numbers are little endian. Lengths and places are `u32`.

```
"WUSELMT1"
part, part, part … until the end of the file

part:  kind      1 byte
       length    u32, of the content
       content
       checksum  u64, of kind, length and content
```

The checksum is that of savegames (`savegame::sum`), FNV-1a over `u64` words instead of bytes: `h` is `0xcbf29ce484222325` at first, and
`h = rotate_left((h xor word) * 0x100000001b3, 29)` for each whole word. Then `h = h xor` the length in bytes, and each of the up to
seven bytes that are left counts as a word.

Whoever reads goes from part to part until one is cut off. A part that is damaged is left out: a film ends before it, and the
states behind it are as good as all others, but for those that need a state that is gone. Kinds that are not known are left
out, too. So a later version can add kinds, and a file never has to be converted.

| Kind | Name | Content |
|---|---|---|
| 1 | chapter | JSON: who plays which match from here on, by which rules |
| 2 | state | the whole match at one tick |
| 3 | turns | what was ordered in some ticks |
| 4 | note | JSON: what lists show of the match. The last one counts |
| 5 | lock | JSON: whose keys a secret match needs. The last one counts |
| 6 | closed | another part, of a secret match: its kind (1 byte), and its content, which needs the key |
| 7 | key | JSON: that key, once it is for everybody |

The last three are only in the files of secret matches, see below.

### Chapter

The first part is one, and there is another wherever the match goes on after somebody had left it. It counts from its first state
on: packing that takes a while, and the program may go in between.

- `id`: of the match. All files of one match have the same.
- `joined`: the match goes on from the state before exactly as if nothing had been in between: the same rules, the same
  state. Only then can a recording be watched across the two.
- `header`: `version` of the program, `started` (seconds since 1970), `multiplayer`, `texture_set`, `map`, `seats` (number,
  name, computer), `games`, `map_of`, `rules` (`wusel_net::release::Rules::word`), `network_values`, `parent` (the
  recording it was played on from, and the tick).

### State

```
tick      u32
needs     1 byte: 1 if the state before this one in the file is needed to unpack it
length    u32, of the unpacked state
blocks until the end of the part:
    length    u32, unpacked: 2 MB, the last one less
    from      u32  } the bytes that are known already: of the state before, unpacked,
    known     u32  } or if it is not needed, of this state as far as it is unpacked
    packed    u32
    LZMA data
```

The data are a bare LZMA stream without head and end mark, with `lc = 3, lp = 0, pb = 2`, a dictionary as large as the block and the known bytes
together (at least 4096), and the known bytes as preset dictionary. Two states of a match, two minutes apart, are almost the same, so
most of them cost little. At most eight need each other in a row; then one stands alone again.

Unpacked, a state is a row of sections: number (1 byte), length (`u32`), content.

| Number | Content |
|---|---|
| 1 | the match, `Match::to_bytes`. It names the layout it was written in, and every later version converts it |
| 2 | what the computer players remember, `Crew::to_bytes` |
| 3 | JSON: what the screen remembers (`savegame::Desk`) |
| 4 | who sat where in a match with others, `wusel_net::msg::Roster` |
| 5 | the curves of the statistics of Settlers IV |

### Turns

```
first, last   u32: the ticks that it is about; nothing is missing in between
packed        1 byte: 1 if the rest is packed: its length (u32), then LZMA as above with nothing known
records:      tick u32, kind 1 byte, length u32, content
```

Kind 0: the orders of the tick in the order in which they were carried out (`bincode` of `Vec<(u8, Order)>`). Kind 1:
`Match::quick_hash` after the tick, a `u64`, once a second.

### Note

`head` (`savegame::Head`: the games, the map, the time played, the people …), `tick`, `written` (milliseconds since 1970),
`debug` (who had the debug view), `host` (as whom a service knew the host), `token` (the number that a match with others has for
all in it), `beginning` (numbers for how the match began: the first for the size of the land and the tribes, then one for each of the
first five minutes). There is one behind every state.

### Secret matches

Players can agree before a match that nobody sees more of it than their own team until it is over ("Secret match"). Then the states and
the turns are closed parts, and the note says nothing but the map, the time played and who took part. Everything else is as in any other file.

```
closed:  kind      1 byte: what it is
         nonce     24 bytes, random
         the rest  XChaCha20-Poly1305 of: length of the content (u64), content, zeros up to the next full step
                   (256 bytes; of more than 4 KB a sixteenth, rounded up to a power of two)
                   with the number of the match (`id` of the lock, as text) and the kind as additional data
```

**The key** is 32 random bytes and in no file as long as the match is a secret. There is a share of it for every team with people
in it: all but one are random, too, and the last one is the key XOR all others. All shares XOR each other are the key; if one is missing, the others say
nothing about it. Each team's share lies with the players of that team, in `keys/<id>.json` in the folder with their settings (and with
their account, where there is one that keeps such things). `wusel_net::keys` does all of this.

- `lock`: `id` of the match, 32 hexadecimal digits; `teams`, each with `number`, `people` (place and name), `check` and, once the team is beaten, its
  share as `given`; `check` of the key. A check value is the SHA-256 of the lengths (`u32`) and the letters of `wusel secret match`, the `id` and `file` or
  `team <n>` (counted from 0), and then the 32 bytes. It says whether a key is the right one, and nothing about the key.
- `key`: the 32 bytes as hexadecimal digits. It is in the file as soon as the match is decided, or when all teams have agreed to end it. What is written
  afterwards is not closed. Whoever has opened one file of the match can open all copies of it that were made before.

To go on with a match that is not over, somebody of every team has to be there: the machines put their shares together, and the host loads the match with
the key. If a team never comes back, the file stays closed; nobody has a second key. The same holds for an ordinary savegame (`.wuselsave`) of such a match: it has this form,
with one state and a chapter without `id`.

While the match is played every machine has all shares in its memory, as each of them calculates and writes down all of it. So this protects against
looking into the files, and not against a program that somebody has changed.

## What is written when

- At the beginning: chapter, (lock,) state, note.
- Once a second: turns, not packed.
- Every two minutes, when somebody leaves the match, when the program closes and when a phone puts it away: the turns of the last
  seconds are replaced by one packed part, and behind it come a state and a note. Then the file is on the
  disk (`fsync`).

Nothing before the last note is ever touched, and a state is complete or not there. **A crash costs what came after the last state, two minutes
at most**, and that can still be watched.

## Going on

A match goes on **from its last whole state**, never from the orders after it: with other rules they would lead elsewhere, and after a
crash into the same one again. If something is missing it is said once. What came after that state is replaced, and a new chapter begins in
the same file. Only if there is more behind that state than a crash leaves (the file is damaged, or this machine has too little memory for a
later state), the file as it was stays beside the new one.

After an update with other rules the state is converted to the new layout, as in every savegame, and the match goes on by the new
rules. What was before cannot be watched any more with this version; the release that is named in the chapter still can.

A guest has loaded nothing: the host sends the match. It is one that was played here before if the first half of its `token` is the
same and it began in the same way, as far as both files know. So a host cannot pass another match off as that one.

Whoever goes back in a match and plays on from there loses nothing: if more than a minute would be gone, the file as it was stays
beside the new one, with the same `id`.

Only files in the folder below are written to. If somebody opens one from elsewhere (a friend's, or one of another build on this machine),
it is copied there first, and the copy goes on.

While a match is played there is a file with the ending `.open` beside it, which is locked. Nobody else writes to the match then,
and nobody deletes it.

Matches are in `matches` beside the savegames: `<started>-<sp or mp><texture set>-<name>.wuselmatch`.
So whatever is done with the folder of the savegames is done with them: they stay when the program is removed, unless
everything is to go, and come along into a folder or ZIP file with everything.

## In the lists

A match is shown **once**, among the savegames: the file that was written last, with "Play on", and what can be watched of it behind other
buttons. Files of the same match that are older are among the replays. The program writes ordinary savegames by itself, too (`autosave…`,
`unsaved-…`); those that a match has written beside its own file are not listed as long as that file can be read.

## On the desktop

The system knows the ending as "Wusel Engine match" (on Linux `application/x-wusel-match`), with a flag as its symbol
(`art/brand/files.py`). A double click opens the menu, which says which match it is and asks whether it goes on or is watched
(`home/opened.rs`).

## How long a match stays

`replay/space.rs`. The options `match_days` (7, 30, 90 days or never) and `match_room` (5, 10, 20 or 50 GB **for the matches of each
game**; one that mixes games counts for the game its map is from) say when old matches go, whenever one begins. It counts when a match was
played last. All files with the same `id` stay or go together.

- **Nothing goes before the player has said so**: the first time something would, the menu asks (`home/limits.rs`), and until there is an
  answer everything stays. Only a match of which nobody has played a second goes by itself, a day later.
- Whatever is too old stays for another seven days after that was found out (`due.json` in the folder says since when), and only goes
  if it has been so all the time: the clock may be wrong for an evening. A match that was written down with a date before 2027 had a wrong clock:
  it stays as long as the option says, counted from when that was found out, and is the last to go when there is no room.
- A favourite never goes: a file `<name>.keep` lies beside it. Favourites may take a tenth of the room; the next one is refused, with the reason.
- Savegames and replays (`.wuselreplay`) of older versions are never deleted for this.
