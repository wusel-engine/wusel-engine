#!/usr/bin/env bash
# The release version: major.minor from Cargo.toml, the patch counts the
# commits of main (it only grows, so no version repeats).
#   version.sh             → 0.3.42
#   version.sh code        → the Android versionCode (grows with every release)
#   version.sh test <n>    → 0.3.41-7: a version to be tried, after the newest finished one and before
#                            the next. n has to grow, too (the number of the workflow's run)
#   version.sh test-code   → its versionCode: that of the finished one before it, for the system never
#                            goes back to a smaller one, and the next finished one must be able to follow
set -euo pipefail
code() {
  local major minor patch
  IFS=. read -r major minor patch <<< "$1"
  echo $((major * 10000000 + minor * 100000 + patch))
}
finished() {
  local last
  last=$(git tag --list 'v*' --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1 || true)
  [ -n "$last" ] || { echo "no finished version yet" >&2; exit 1; }
  # (what is older than a version that is out would be sold as newer)
  git merge-base --is-ancestor "$last" HEAD || { echo "$last is not in this: merge main first" >&2; exit 1; }
  echo "${last#v}"
}
case ${1:-} in
test)
  [[ "${2:-}" =~ ^[1-9][0-9]{0,5}$ ]] || { echo "which number? version.sh test <n>" >&2; exit 1; }
  v=$(finished); echo "$v-$2" ;;
test-code)
  v=$(finished); code "$v" ;;
*)
  base=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\([0-9]*\)\.\([0-9]*\).*/\1.\2/p}' Cargo.toml | head -n1)
  v=$base.$(git rev-list --count HEAD)
  if [ "${1:-}" = code ]; then code "$v"; else echo "$v"; fi ;;
esac
