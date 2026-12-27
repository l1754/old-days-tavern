"""Build immutable v32 rules revision from SHA-locked v31 and bilingual 4944 archives."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v31"
NEW = "classic-4944-classes-v32"
FROZEN = {
    f"content/cards/{OLD}.json": "d8d3a720da2cc683ca18dc5e50d4a564bd09ef815805f647053fba884f71d0fc",
    f"content/releases/{OLD}.json": "d8e617452a8be034cbb42a01ca8610b6376ff6100eee76c6e3a78e7a5cc8abd0",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit(f"Frozen input drift: {path}")
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    if len(cards) != 289 or len({card["id"] for card in cards}) != 289:
        raise SystemExit("v31 catalog drift")
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    if manifest["ruleset_id"] != "classic-slice-rules-v94" or manifest["card_ids"] != [card["id"] for card in cards]:
        raise SystemExit("v31 manifest drift")
    manifest.update(release_id=NEW, ruleset_id="classic-slice-rules-v95")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit(f"v32 snapshot drift: {path}")
        else:
            path.write_bytes(blob)
    print(("Checked" if check else "Generated") + " " + NEW + ": 289 identical definitions; frozen v31 and bilingual 4944 verified")

if __name__ == "__main__":
    main()
