"""Build Hunter v37 from SHA-locked v36 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v36"
NEW = "classic-4944-classes-v37"
FROZEN = {
    f"content/cards/{OLD}.json": "328d3afb728bfd68ba76a57c651948c1eb99dbdf6600b8f8b099bd54e0676c56",
    f"content/releases/{OLD}.json": "f0028c9581216e68d7ff8f0e260dfc55b691dda9265333f9c875397c24d6c889",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_531": ((2, "MINION", "COMMON", "EXPERT1", 2, 2, None, "BEAST", True, "HUNTER", "Scavenging Hyena", "Whenever a friendly Beast dies, gain +2/+1.", None), ("食腐土狼", "每当一个友方野兽死亡时，便获得+2/+1。")),
    "CS2_237": ((2, "MINION", "COMMON", "CORE", 2, 1, None, "BEAST", True, "HUNTER", "Starving Buzzard", "Whenever you summon a Beast, draw a card.", None), ("饥饿的秃鹫", "每当你召唤一个野兽，抽一张牌。")),
    "DS1_178": ((5, "MINION", "COMMON", "CORE", 2, 5, None, "BEAST", True, "HUNTER", "Tundra Rhino", "Your Beasts have <b>Charge</b>.", None), ("苔原犀牛", "你的野兽获得<b>冲锋</b>。")),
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
    assert len(cards) == 305 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v98"
    assert not set(EXPECTED) & {c["id"] for c in cards}
    def card(id, cost, attack, health, field):
        return dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"], **{"class": "Hunter"}, kind="Minion", cost=cost, attack=attack, health=health, durability=0, collectible=True, rarity="Common", race="Beast", keywords=[], effects=[], **field)
    cards.extend([
        card("EX1_531", 2, 2, 2, {"friendly_beast_death_stats": 1}),
        card("CS2_237", 2, 2, 1, {"friendly_beast_summon_draw": 1}),
        card("DS1_178", 5, 2, 5, {"friendly_beast_charge_aura": True}),
    ])
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v99", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v37 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v37: 308 definitions, Hunter 14/25")

if __name__ == "__main__":
    main()
