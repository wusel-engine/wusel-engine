#!/usr/bin/env bash
# Add a package to a release that is out already, with its line in SHA256SUMS.
#   add-to-release.sh <version> <package>
# Can be repeated: what is there stays. Needs GH_TOKEN and GITHUB_REPOSITORY.
set -euo pipefail
version=$1 file=$2 name=$(basename "$2")
at=repos/$GITHUB_REPOSITORY/releases
release=$(gh api "$at/tags/v$version" --jq .id)
id() { gh api "$at/$release/assets?per_page=100" --jq ".[] | select(.name == \"$1\" and .state == \"uploaded\") | .id"; }
drop() { local n; n=$(id "$1"); [ -z "$n" ] || gh api -X DELETE "$at/assets/$n"; }
rename() { gh api -X PATCH "$at/assets/$1" -f name="$2" > /dev/null; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# (somebody stopped in between: the older list is as good as the new one was)
[ -n "$(id SHA256SUMS)" ] || rename "$(id SHA256SUMS.old)" SHA256SUMS
gh api -H "Accept: application/octet-stream" "$at/assets/$(id SHA256SUMS)" > "$work/old"
if [ -n "$(id "$name")" ] && grep -q "  $name\$" "$work/old"; then
  echo "$version has $name"
  exit 0
fi
sum=$(sha256sum "$file" | cut -d' ' -f1)

# First the line, then the package: whoever sees the package finds its line. The list is there all
# the time but for the moment between two renamings.
if ! grep -qx "$sum  $name" "$work/old"; then
  { grep -v "  $name\$" "$work/old" || true; echo "$sum  $name"; } | sort -k2 > "$work/SHA256SUMS.new"
  drop SHA256SUMS.new
  drop SHA256SUMS.old
  gh release upload "v$version" --repo "$GITHUB_REPOSITORY" "$work/SHA256SUMS.new"
  old=$(id SHA256SUMS) new=$(id SHA256SUMS.new)
  rename "$old" SHA256SUMS.old
  rename "$new" SHA256SUMS || { rename "$old" SHA256SUMS; exit 1; }
fi
drop SHA256SUMS.old
gh release upload "v$version" --repo "$GITHUB_REPOSITORY" --clobber "$file"
echo "$version has $name now, later than the rest"
