#!/usr/bin/env python3
"""Query the Horizon mod API surface for the pinned build.

The launcher keeps `surface.json` (every hook, type, handle method and trait, with signatures
and docs) in its SDK cache. This prints matching entries compactly.

  python tools/api.py break_block            # ids containing "break_block"
  python tools/api.py -x hook:break_block    # exact id
  python tools/api.py -d "action bar"        # search docs too
  python tools/api.py -f PlayerRef::         # full docs, no truncation
  python tools/api.py -k handles PlayerRef:: # only one section (hooks/types/handles/traits/...)
"""
import argparse
import json
import os
import re
import sys
from pathlib import Path

BUILD = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"


def surface_path() -> Path:
    env = os.environ.get("HORIZON_SURFACE")
    if env:
        return Path(env)
    appdata = os.environ.get("APPDATA") or str(Path.home() / "AppData/Roaming")
    return Path(appdata) / "horizon-launcher/native/sdk" / BUILD / "surface.json"


def describe(entry: dict, full: bool) -> str:
    out = [entry["id"]]
    if "signature" in entry:
        out.append("  " + entry["signature"])
    if "side" in entry:
        out.append(f"  side={entry['side']} contract={entry.get('contract')}")
    for arg in entry.get("arguments", []):
        out.append(f"  arg {arg['name']}: {arg['type']}")
    if entry["id"].startswith("type:"):
        for f in entry.get("fields", []):
            out.append(f"  field {f['id'].split('.', 1)[-1]}: {f.get('type')}")
        for v in entry.get("variants", []):
            if not isinstance(v, dict):
                out.append(f"  variant {v}")
                continue
            name = v.get("id", "").split(".", 1)[-1]
            fields = ", ".join(
                f"{f['name']}: {f['type']}" if not f["name"].isdigit() else f["type"]
                for f in v.get("fields", [])
            )
            out.append(f"  variant {name}({fields})" if fields else f"  variant {name}")
        for m in entry.get("members", []) if isinstance(entry.get("members"), list) else []:
            if isinstance(m, dict) and "signature" in m:
                out.append(f"  member {m['signature']}")
    if "methods" in entry:
        for m in entry["methods"]:
            out.append(f"  method {m.get('signature', m.get('id'))}")
    doc = entry.get("doc", "")
    if doc:
        if not full:
            doc = doc.replace("\n", " ")
            doc = doc[:400] + ("..." if len(doc) > 400 else "")
        out.append("  " + doc.replace("\n", "\n  "))
    return "\n".join(out)


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("query")
    p.add_argument("-x", "--exact", action="store_true", help="exact id match")
    p.add_argument("-d", "--docs", action="store_true", help="also search docs")
    p.add_argument("-f", "--full", action="store_true", help="print docs in full")
    p.add_argument("-k", "--kind", help="only this section: hooks, types, handles, traits, functions, parts")
    p.add_argument("-n", "--limit", type=int, default=40)
    a = p.parse_args()

    surface = json.loads(surface_path().read_text(encoding="utf-8"))
    # Trait methods (host methods live on `prelude::*Host` traits) as their own section.
    surface["methods"] = [m for t in surface.get("traits", []) for m in t.get("methods", [])]
    sections = [a.kind] if a.kind else [k for k, v in surface.items() if isinstance(v, list)]
    pattern = re.compile(re.escape(a.query), re.IGNORECASE)
    shown = 0
    for section in sections:
        for entry in surface.get(section, []):
            ident = entry.get("id", "")
            hit = ident == a.query if a.exact else bool(pattern.search(ident))
            if not hit and a.docs:
                hit = bool(pattern.search(entry.get("doc", "")))
            if hit:
                print(describe(entry, a.full))
                print()
                shown += 1
                if shown >= a.limit:
                    print(f"(limit {a.limit} reached; use -n)")
                    return 0
    if shown == 0:
        print("no match", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
