#!/usr/bin/env python3
"""Every page, card and row of Settings, in the order it is shown (W117, docs/ux/settings-rework.md).

The core's from the schema's golden (crates/kurashi-schema/tests/golden/settings_meta.json, which its tests hold to the
code), the bundled mods' from their manifests. Written to docs/ux/settings-inventory.md, never by hand.

  python3 -I settings/inventory.py            write the table
  python3 -I settings/inventory.py --check    fail when the table is not the code's
  python3 -I settings/inventory.py --counts   one line per page: rows, Advanced
"""
import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/ux/settings-inventory.md"
GOLDEN = ROOT / "crates/kurashi-schema/tests/golden/settings_meta.json"


def strings():
    out = {}
    for f in sorted((ROOT / "i18n/en").glob("*.toml")):
        out |= {k: v for k, v in tomllib.loads(f.read_text()).items() if isinstance(v, str)}
    return out


def pages(tr):
    """[(group, page name, page id, [(card name, card id, [(row name, key, advanced)])])]"""
    meta = json.loads(GOLDEN.read_text())
    group = {g["id"]: tr(g["label"]) for g in meta["groups"]}
    out = []
    for p in meta["pages"]:
        cards = [(tr(s["label"]), s["id"], [(tr(r["label"]), r["key"], r["advanced"]) for r in s["rows"]])
                 for s in p["sections"]]
        out.append((group[p["group"]], tr(p["label"]), p["id"], cards))
    mods = []
    for f in sorted(ROOT.glob("mods/*/mod.toml")):
        m = tomllib.loads(f.read_text())
        rows = [(tr(s["label"]), f"mods.{m['id']}.{s['key']}", s.get("advanced", False)) for s in m.get("setting", [])]
        if rows:
            mods.append(("Mods", tr(m["name"]), f"mods.{m['id']}", [("Settings", "main", rows)]))
    return out + sorted(mods, key=lambda m: m[1])


def counts(rows):
    return len(rows), sum(1 for r in rows if r[2])


def main():
    names = strings()
    all_pages = pages(lambda k: names.get(k, k))
    total = [0, 0]
    lines, summary = [], []
    group = ""
    for g, name, pid, cards in all_pages:
        n, adv = counts([r for c in cards for r in c[2]])
        total = [total[0] + n, total[1] + adv]
        summary.append(f"| {g} | {name} | `{pid}` | {len(cards)} | {n - adv} | {adv} |")
        if g != group:
            lines += ["", f"## {g}"]
            group = g
        lines += ["", f"### {name} (`{pid}`)", "", "| card | row | key | |", "|---|---|---|---|"]
        for card, _, rows in cards:
            for i, (label, key, advanced) in enumerate(rows):
                lines.append(f"| {'**' + card + '**' if i == 0 else ''} | {label} | `{key}` | {'Advanced' if advanced else ''} |")
    head = [
        "# Settings: every page, card and row",
        "Made by `python3 -I settings/inventory.py` from the schema and the mods' manifests; do not edit by hand. The brief is",
        "`docs/ux/settings-rework.md`. Rows stand in the order Settings shows them.",
        "",
        f"{len(all_pages)} pages, {total[0]} rows: {total[0] - total[1]} plain, {total[1]} Advanced.",
        "",
        "| group | page | id | cards | plain | Advanced |",
        "|---|---|---|---|---|---|",
    ]
    text = "\n".join(head + summary + lines) + "\n"
    if "--counts" in sys.argv:
        print("\n".join(head[4:] + summary))
    elif "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit(f"inventory: {OUT.relative_to(ROOT)} is not the code's; run python3 -I settings/inventory.py")
    else:
        OUT.write_text(text)
        print(f"inventory: {OUT.relative_to(ROOT)}: {total[0]} rows")


if __name__ == "__main__":
    main()
