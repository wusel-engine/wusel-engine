#!/usr/bin/env bash
# The packages of this commit, if the branch `candidate` has built them already ("A release that
# is ready before its tests are" in AGENTS.md). For the workflow "Release" on main.
#   candidate.sh packages <folder with this run's notes>   the number of that run, or nothing: then
#                                                          they are built here
#   candidate.sh macos <run>                               waits until its job macos is over
# Needs GH_TOKEN, GITHUB_REPOSITORY and GITHUB_SHA. What it has to say goes to stderr.
set -euo pipefail
at=repos/$GITHUB_REPOSITORY/actions
say() { echo "$*" >&2; }
# how job $1 of run $run is: "completed success", "in_progress null", or nothing if it has not begun
job() { grep "^$1 " <<< "$jobs" | cut -d' ' -f2- || true; }
ask() { # the run's state in $state, its jobs in $jobs
  state=$(gh api "$at/runs/$run" --jq .status)
  jobs=$(gh api "$at/runs/$run/jobs?per_page=50" --jq '.jobs[] | "\(.name) \(.status) \(.conclusion)"')
}

if [ "$1" = macos ]; then
  run=$2
  for _ in $(seq 120); do
    ask
    case $(job macos) in completed*) exit 0 ;; esac
    [ "$state" != completed ] || exit 0
    sleep 30
  done
  exit 0
fi

notes=$2
run=$(gh api "$at/workflows/release.yml/runs?branch=candidate&event=push&head_sha=$GITHUB_SHA&per_page=1" --jq '.workflow_runs[0].id // empty')
[ -n "$run" ] || { say "this commit was no candidate: the packages are built here"; exit 0; }
say "candidate: run $run"
for i in $(seq 100); do
  ask
  waits=
  for j in linux windows android portmaster; do
    case $(job $j) in
      "completed success") ;;
      completed*) say "$j was not built there: all packages are built here"; exit 0 ;;
      *) waits="$waits $j" ;;
    esac
  done
  # (a release goes out without an AppImage if there is none)
  case $(job appimage) in completed*) ;; *) waits="$waits appimage" ;; esac
  [ -n "$waits" ] || break
  [ "$state" != completed ] || { say "it ended without$waits: all packages are built here"; exit 0; }
  [ "$i" -lt 100 ] || { say "still no$waits: all packages are built here"; exit 0; }
  say "waits for$waits"
  sleep 30
done

# The programs carry the notes of all releases. If another release went out in between, or this
# one is called otherwise now, they are not the right ones. (The day alone makes no difference.)
there=$(mktemp -d)
trap 'rm -rf "$there"' EXIT
gh run download "$run" --repo "$GITHUB_REPOSITORY" --name notes --dir "$there"
for f in notes.md rules.txt stamps.txt; do
  cmp "$there/$f" "$notes/$f" >&2 || { say "$f is another one now: all packages are built here"; exit 0; }
done
cmp <(jq 'del(.[0].date)' "$there/history.json") <(jq 'del(.[0].date)' "$notes/history.json") >&2 ||
  { say "the history is another one now: all packages are built here"; exit 0; }
say "its packages are taken"
echo "$run"
