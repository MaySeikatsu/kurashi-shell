#!/usr/bin/env python3
"""Each bundled mod carries its own version (K181; session 38, the user: "the kurashi version changes instead of the mod
version if a mod gets edited … actually bump the version of what's been touched").

A mod is touched when a file it owns changed since the base (default `origin/main`): `mods/<id>/**`,
`crates/kurashi-mod-<id>/**`, `i18n/<locale>/mod-<id>.toml` and `mod-<id>-*.toml` — what ships: its tests, suites and
review shots do not count. A touched mod's `mod.toml` `version`
must differ from the base's (SemVer 0.x: features -> MINOR, fixes only -> PATCH). A mod the base does not have is new and
keeps the version it was made with. Shared crates (`kurashi-mod-api`, `kurashi-mod-kit`, `kurashi-mod-hello`) are not mods.

  python3 tools/mod-versions.py --check            the ratchet `just check` runs (fails on a touched mod not bumped)
  python3 tools/mod-versions.py --list             every touched mod: base version -> version now
  python3 tools/mod-versions.py --bump minor|patch [id …]   bump the touched mods not bumped yet (or the ids given)
  --base <rev>                                     compare against another base (a stacked branch's)
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION = re.compile(r'^version\s*=\s*"([^"]+)"', re.M)


def git(*args, check=True):
    r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if check and r.returncode != 0:
        sys.exit(f"mod-versions: git {' '.join(args)}: {r.stderr.strip()}")
    return r


def version_of(text):
    m = VERSION.search(text or "")
    return m.group(1) if m else None


def touched(base):
    """{mod dir: [changed files]} since the merge base with `base`, the working tree included."""
    mb = git("merge-base", base, "HEAD", check=False)
    if mb.returncode != 0:
        # No common history (a shallow clone without the base): nothing can be judged, so nothing is claimed.
        print(f"mod-versions: no merge base with {base}; not checked")
        return None, {}
    mb = mb.stdout.strip()
    files = set(git("diff", "--name-only", mb).stdout.split())
    files |= set(git("ls-files", "--others", "--exclude-standard").stdout.split())
    # What ships: a mod's tests, suites and review shots change no version.
    shipped = lambda f: not re.search(r"(^|/)(tests?|shots)/|/test-[^/]*$|/shots-[^/]*$", f)
    files = {f for f in files if shipped(f)}
    mods = sorted(p.parent.name for p in (ROOT / "mods").glob("*/mod.toml"))
    out = {}
    for m in mods:
        own = [
            f
            for f in files
            if f.startswith(f"mods/{m}/")
            or f.startswith(f"crates/kurashi-mod-{m}/")
            or re.match(rf"i18n/[^/]+/mod-{re.escape(m)}(-[a-z0-9-]+)?\.toml$", f)
        ]
        if own:
            out[m] = sorted(own)
    return mb, out


def bump(v, part):
    major, minor, patch = (int(x) for x in v.split("."))
    return f"{major}.{minor + 1}.0" if part == "minor" else f"{major}.{minor}.{patch + 1}"


def main(argv):
    base = "origin/main"
    if "--base" in argv:
        i = argv.index("--base")
        base = argv[i + 1]
        del argv[i : i + 2]
    mb, changed = touched(base)
    if mb is None:
        return 0
    rows = []
    for m, files in changed.items():
        old = git("show", f"{mb}:mods/{m}/mod.toml", check=False)
        old = version_of(old.stdout) if old.returncode == 0 else None
        now = version_of((ROOT / "mods" / m / "mod.toml").read_text())
        rows.append((m, old, now, files))

    if "--bump" in argv:
        i = argv.index("--bump")
        part = argv[i + 1] if i + 1 < len(argv) else ""
        if part not in ("minor", "patch"):
            sys.exit("mod-versions: --bump minor|patch")
        only = set(argv[i + 2 :])
        for m, old, now, _ in rows:
            if old is None or (only and m not in only) or (not only and now != old):
                continue
            p = ROOT / "mods" / m / "mod.toml"
            t = p.read_text()
            new = bump(old, part)
            p.write_text(VERSION.sub(f'version = "{new}"', t, count=1))
            print(f"{m}: {old} -> {new}")
        return 0

    if "--list" in argv:
        for m, old, now, files in rows:
            state = "new" if old is None else ("bumped" if now != old else "NOT BUMPED")
            print(f"{m:14} {old or '-':>8} -> {now:8} {state}  ({len(files)} file(s))")
        return 0

    missing = [(m, old) for m, old, now, _ in rows if old is not None and now == old]
    if missing:
        for m, old in missing:
            print(f"mod-versions: {m} changed since {base} but its version is still {old} (mods/{m}/mod.toml)")
        print("mod-versions: bump them (features -> minor, fixes -> patch): python3 tools/mod-versions.py --bump minor|patch [id …]")
        return 1
    print(f"mod-versions: {len(rows)} touched mod(s), each bumped or new")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
