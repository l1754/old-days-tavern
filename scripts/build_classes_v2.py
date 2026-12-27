"""Freeze nine-class v66 replays and generate the v67 end-turn-timing catalog.

No card definition changes: the fixed 4944 archive and v1 content digest stay intact.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
V1 = "classic-4944-classes-v1"
V2 = "classic-4944-classes-v2"
FROZEN = {
    f"content/cards/{V1}.json": "9de635ecfb9b6beeee4bba78af68e7d42e5a8be80746d403382a653cb55402db",
    f"content/releases/{V1}.json": "d27bf3f25e95e830b3a16416ab00003a2c77e664519dd095ff3c62761eb6203b",
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        actual = hashlib.sha256((ROOT / relative).read_bytes()).hexdigest()
        if actual != expected:
            raise SystemExit(f"Frozen v66 catalog drift: {relative}: {actual}")

    cards = (ROOT / f"content/cards/{V1}.json").read_bytes()
    manifest = json.loads((ROOT / f"content/releases/{V1}.json").read_text(encoding="utf-8"))
    manifest["release_id"] = V2
    manifest["ruleset_id"] = "classic-slice-rules-v67"
    output = {
        ROOT / f"content/cards/{V2}.json": cards,
        ROOT / f"content/releases/{V2}.json": (
            json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"
        ).encode("utf-8"),
    }
    for path, data in output.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v67 catalog drift: {path}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {V2}: v66 frozen, {len(json.loads(cards))} unchanged cards")


if __name__ == "__main__":
    main()
