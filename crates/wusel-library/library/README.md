# The list of community maps

The game shows maps and campaigns made by players. This folder makes the list it reads. **The maps themselves are
not here**: the game loads each one from the page of its author or the site that offers it, and shows who made it,
the licence and a link to that page.

## You made a map

**Put it on the list.** Open an issue or a pull request with:

- the address of its page and, if there is one, of the file (`.map`, `.edm`, `.swd`, `.wld`, or a `.zip`),
- its title, your name as you want to read it, and the number of players,
- what others may do with it: a licence such as `CC-BY-4.0` or `GPL-3.0`, or a sentence like "The game may load it
  from my page". Without that, the list only links to your page. That is fine, too.

If the game may load it, the entry goes into `entries.toml`:

```toml
[[entry]]
id = "s4/yourname/two-rivers"        # never changes again
game = "s4"
source = "yourname"                  # a table in sources.toml: name, page, hosts
title = { und = "Two Rivers" }       # or de = "Zwei Flüsse", en = "Two Rivers"
authors = ["Your Name"]
authors_from = "hand"
page = "https://example.org/two-rivers"
licence = "CC-BY-4.0"
permission = "licence"
players = 4
get = { url = "https://example.org/two-rivers.map", bytes = 123456, sha256 = "…" }
```

A campaign has `kind = "campaign"` and its `missions` (`id`, `title`, and `file` or `map`).

**You know a page with maps, a campaign or graphics.** The page "Games and add-ons" of the program says what there is,
whose it is and where it is found, and the player loads it there and hands it over. All of that stands in
`known-sources.toml`, one entry each; its first lines explain every field. Write an entry, run `cargo test -p
wusel-library`, done: no code is needed. Whatever nobody has stated a licence for belongs there and not into
`entries.toml`. If its makers keep a list of their maps with the SHA-256 of each, `index` names it: the program reads
it from there, so that the player can look for a map and see which are there already. The maps themselves are still
loaded on their pages, unless whoever published them on their authors' behalf says that the game may load them: then
`files` names the state that was checked, who said yes and when, and `collection.py` writes which maps those are.

**Something is wrong.** Name, title, licence, players: write it into `corrections.toml`. It wins over everything a
program found.

**You want it gone.** Say so, without a reason. Its id goes into `removed.toml`, and it leaves the list with the next
build. Files that players already have stay with them. A map in the list of a collection is left out by a line
`file <SHA-256>` in `official.txt`, one that shall only not be loaded by the game in `LEFT_OUT` of `collection.py`.

**You changed the map.** Nothing to do for repositories we read by ourselves. Else tell us the new size and SHA-256:
until then the game does not install the new file, as it is not the one that was checked.

## What we do not list

- Maps of the games themselves, or changed copies of them that do not say so. `official.txt` has their hashes.
- Maps whose author or site does not want it.

## Making the list

```sh
cargo build --release --example library-tool
python3 -I library/build.py --tool target/release/examples/library-tool --work <folder> --out <folder>
```

It clones each repository in `sources.toml` whose maps may be loaded once without the maps, fetches the maps it has not read yet, reads them
with the readers of the game, and writes `index.json.gz` and `sketches.json.gz` (little pictures of the land). Nothing
is written if an entry has no author line, no page, no licence line, is an official map, or has an address without a
permission. Without `--out` it only shows the numbers. Clones in the work folder are used again; delete them to get the
newest state. `python3 -I library/test_build.py` tests its rules.

| File | |
|---|---|
| `known-sources.toml` | what others made and where it is found; read by the game itself, not by `build.py` |
| `sources.toml` | where maps come from, what is allowed there, what is still to be asked |
| `entries.toml`, `corrections.toml`, `removed.toml` | written by hand |
| `ids.json` | written by the program; keep it in the repository |
| `facts.json.gz` | what the program has read so far, not in the repository: it holds pictures of all maps. Without it everything is read again |
| `official.txt` | made once from installed games: `build.py --tool … --official <their map folders>` |
| `shipped.txt` | hashes of the maps by players that come with The Settlers IV; `collection.py` gives them no address |

- `permission` is `licence` (the licence allows it), `yes` (we asked; say in `yes_from` who, when and where), `open`
  (nobody asked yet, or no answer)
  or `no`. Only the first two get an address.
- `--for-tests` gives every map an address. That list says that it is not for publishing, has another name, cannot be
  signed, and the game does not take it.
- `library-tool sign <key> index.json.gz` writes `index.json.gz.sig`. Publish all three files in one folder.
