"""Collect crash reports from the public ntfy.sh topic into GitHub issues.

The game posts one JSON report per crash (crates/wusel-engine/src/crash.rs).
This script reads the topic's recent messages (ntfy.sh keeps them for 12
hours; the workflow runs hourly and looks back 75 minutes), drops anything
that is not a well-formed report, groups the rest by crash signature and
opens or updates one issue per signature (label `crash`): how often it
happened, on which versions and platforms, and the latest report.
"""

import hashlib
import json
import os
import re
import sys
import urllib.parse
import urllib.request

TOPIC_URL = "https://ntfy.sh/wusel-engine-crashes-66ed31e244081bd1"
SINCE = "75m"
MAX_NEW_ISSUES = 10
MAX_UPDATES = 30
API = "https://api.github.com"
REPO = os.environ["REPO"]
TOKEN = os.environ["GH_TOKEN"]
VERSION_RE = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$")


def gh(method, path, body=None):
    req = urllib.request.Request(
        API + path,
        method=method,
        data=json.dumps(body).encode() if body is not None else None,
        headers={
            "Authorization": f"Bearer {TOKEN}",
            "Accept": "application/vnd.github+json",
            "User-Agent": "wusel-engine-crash-reports",
        },
    )
    with urllib.request.urlopen(req, timeout=30) as r:
        data = r.read()
        return json.loads(data) if data else None


def fetch_reports():
    url = f"{TOPIC_URL}/json?poll=1&since={SINCE}"
    req = urllib.request.Request(url, headers={"User-Agent": "wusel-engine-crash-reports"})
    with urllib.request.urlopen(req, timeout=30) as r:
        lines = r.read().decode("utf-8", "replace").splitlines()
    out = []
    for line in lines:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("event") != "message":
            continue
        rep = valid(m.get("message", ""))
        if rep:
            rep["id"] = str(m.get("id", ""))[:40]
            out.append(rep)
    return out


def text(v, limit):
    if not isinstance(v, str):
        return None
    v = v.replace("\r", "")
    return v[:limit]


def valid(raw):
    """A report as the game sends it, or None (junk is dropped)."""
    if len(raw) > 6000:
        return None
    try:
        r = json.loads(raw)
    except ValueError:
        return None
    if not isinstance(r, dict):
        return None
    rep = {
        "version": text(r.get("version"), 40),
        "platform": text(r.get("platform"), 80),
        "gpu": text(r.get("gpu"), 160) or "",
        "settings": text(r.get("settings"), 400) or "",
        "signature": text(r.get("signature"), 400),
        "title": text(r.get("title"), 200),
        "detail": text(r.get("detail"), 4500),
    }
    if not rep["version"] or not VERSION_RE.match(rep["version"]):
        return None
    if not rep["title"] or not rep["title"].startswith("Wusel Engine "):
        return None
    if not rep["signature"] or not rep["detail"] or not rep["platform"]:
        return None
    return rep


def neutral(s):
    """Text safe to put into an issue: no mentions, no markup that breaks out."""
    s = s.replace("@", "@​").replace("```", "'''")
    return s


def sig_id(sig):
    return hashlib.sha1(sig.encode()).hexdigest()[:12]


def existing_issues():
    found = {}
    page = 1
    while page <= 5:
        items = gh("GET", f"/repos/{REPO}/issues?labels=crash&state=all&per_page=100&page={page}")
        if not items:
            break
        for it in items:
            m = re.search(r"<!-- crash-signature: ([0-9a-f]{12}) -->", it.get("body") or "")
            if m:
                found[m.group(1)] = it
        page += 1
    return found


def parse_meta(body):
    m = re.search(r"<!-- crash-meta: (\{.*?\}) -->", body or "")
    if not m:
        return {"count": 0, "versions": [], "platforms": [], "seen": []}
    try:
        return json.loads(m.group(1))
    except ValueError:
        return {"count": 0, "versions": [], "platforms": [], "seen": []}


def render(sid, rep, meta):
    versions = ", ".join(meta["versions"][-10:])
    platforms = ", ".join(meta["platforms"][-10:])
    return "\n".join(
        [
            f"<!-- crash-signature: {sid} -->",
            f"<!-- crash-meta: {json.dumps(meta, separators=(',', ':'))} -->",
            "A crash reported automatically by the game.",
            "",
            f"- **Reports:** {meta['count']}",
            f"- **Versions:** {neutral(versions)}",
            f"- **Platforms:** {neutral(platforms)}",
            f"- **Graphics:** {neutral(rep['gpu']) or '—'}",
            f"- **Settings:** {neutral(rep['settings']) or '—'}",
            "",
            "Latest report:",
            "",
            "```",
            neutral(rep["detail"]),
            "```",
        ]
    )


def main():
    reports = fetch_reports()
    print(f"{len(reports)} reports")
    if not reports:
        return
    issues = existing_issues()
    groups = {}
    for rep in reports:
        groups.setdefault(sig_id(rep["signature"]), []).append(rep)
    new = updates = 0
    for sid, reps in groups.items():
        issue = issues.get(sid)
        meta = parse_meta(issue["body"] if issue else "")
        fresh = [r for r in reps if r["id"] not in meta["seen"]]
        if not fresh:
            continue
        for r in fresh:
            meta["count"] += 1
            if r["version"] not in meta["versions"]:
                meta["versions"].append(r["version"])
            if r["platform"] not in meta["platforms"]:
                meta["platforms"].append(r["platform"])
            meta["seen"] = (meta["seen"] + [r["id"]])[-60:]
        latest = fresh[-1]
        body = render(sid, latest, meta)
        title = "Crash: " + neutral(latest["title"].removeprefix("Wusel Engine ").split(" ", 1)[-1])[:150]
        if issue is None:
            if new >= MAX_NEW_ISSUES:
                continue
            gh("POST", f"/repos/{REPO}/issues", {"title": title, "body": body, "labels": ["crash"]})
            new += 1
        else:
            if updates >= MAX_UPDATES:
                continue
            patch = {"body": body}
            # a crash that comes back in a newer version reopens its issue
            if issue.get("state") == "closed" and latest["version"] not in meta["versions"][:-1]:
                patch["state"] = "open"
            gh("PATCH", f"/repos/{REPO}/issues/{issue['number']}", patch)
            updates += 1
    print(f"{new} new issues, {updates} updated")


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # a failed run is retried by the next one
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)
