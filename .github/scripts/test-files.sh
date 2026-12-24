#!/bin/bash
# The test files of a crate are modules of one program, tests/all.rs: one that is not named there
# would never run. Says so for each such file, in the words of the compiler.
cd "$(dirname "$0")/../.." || exit 1
bad=0
for all in crates/*/tests/all.rs; do
  [ -f "$all" ] || continue
  crate=${all%/tests/all.rs}
  for f in "$crate"/tests/*.rs; do
    n=$(basename "$f" .rs)
    [ "$n" = all ] || grep -qx "mod $n;" "$all" || grep -q "^path = \"tests/$n.rs\"" "$crate/Cargo.toml" || {
      echo "error: $f is in no test program: add \`mod $n;\` to $all"; bad=1; }
  done
done
# and a crate that says it has no tests in its sources has none
for t in $(grep -l '^test = false' crates/*/Cargo.toml warpzone/Cargo.toml); do
  python3 -I - "$t" <<'P' || bad=1
import glob, os, re, sys, tomllib
t = tomllib.load(open(sys.argv[1], "rb")); d = os.path.dirname(sys.argv[1]); bad = 0
def has(files): return [f for f in files if re.search(r"#\[(\w+::)?test\]", open(f).read())]
bins = [b["path"] for b in t.get("bin", []) if b.get("test") is False]
for b in bins:
    for f in has([os.path.join(d, b)]): print(f"error: {f} has tests, but its program is marked `test = false` in {sys.argv[1]}"); bad = 1
if t.get("lib", {}).get("test") is False:
    every = [f for f in glob.glob(d + "/src/**/*.rs", recursive=True) if "/src/bin/" not in f and os.path.relpath(f, d) not in bins and not f.endswith("/src/main.rs")]
    for f in has(every): print(f"error: {f} has tests, but the crate is marked `test = false` in {sys.argv[1]}"); bad = 1
sys.exit(bad)
P
done
exit $bad
