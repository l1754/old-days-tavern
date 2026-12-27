"""Build Hunter v39 from SHA-locked v38 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v38"
NEW = "classic-4944-classes-v39"
FROZEN = {
    f"content/cards/{OLD}.json": "529a07aa33f764898236ff3b2ba59ec52484f508b25436f92efe145b16ed1b0d",
    f"content/releases/{OLD}.json": "b70e4375edac477d18cad8166b7a8ddadd6da86dc434fe2e685fb2e75ba5f5e5",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "DS1_184": ((1, "SPELL", "FREE", "CORE", None, None, None, None, True, "HUNTER", "Tracking", "Look at the top three cards of your deck. Draw one and discard the others.", None), ("追踪术", "检视你的牌库顶的三张牌，将其中一张置入手牌，弃掉其余牌。")),
}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--archive", action="store_true")
    args = parser.parse_args()
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit("Frozen input drift: " + path)
    archives = {}
    for lang in ("enUS", "zhCN"):
        rows = json.loads((ROOT / f"content/sources/4944.{lang}.cards.json").read_text(encoding="utf-8"))
        assert len(rows) == len({r["id"] for r in rows}), "duplicate archive ID"
        archives[lang] = {r["id"]: r for r in rows if r["id"] in EXPECTED}
        assert set(archives[lang]) == set(EXPECTED)
    for id, (english, chinese) in EXPECTED.items():
        for lang in ("enUS", "zhCN"):
            actual = tuple(archives[lang][id].get(key) for key in FIELDS)
            required = english if lang == "enUS" else (*english[:10], *chinese, english[12])
            assert actual == required, f"archive field drift: {lang}/{id}: {actual!r}"
            if args.archive:
                print(lang, id, json.dumps(dict(zip(FIELDS, actual)), ensure_ascii=False))
    if args.archive:
        return
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    release = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 311 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v100"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    cards.append(dict(id="DS1_184", revision="4944-r1", name=archives["zhCN"]["DS1_184"]["name"], **{"class": "Hunter"}, kind="Spell", cost=1, attack=0, health=0, durability=0, collectible=True, rarity="Free", keywords=[], effects=[{"op": "Tracking"}]))
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v101", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v39 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v39: 312 definitions, Hunter 18/25")

if __name__ == "__main__":
    main()
