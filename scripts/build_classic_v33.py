"""Build immutable v33 first Hunter cards from SHA-locked v32 and bilingual 4944."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v32"
NEW = "classic-4944-classes-v33"
FROZEN = {
    f"content/cards/{OLD}.json": "d8d3a720da2cc683ca18dc5e50d4a564bd09ef815805f647053fba884f71d0fc",
    f"content/releases/{OLD}.json": "5b09b36e76af234e3a080abef32ff2c477477068db4470460057bf51b7c15b5d",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
ROWS = {
    "DS1_185": (1, "SPELL", "FREE", "CORE", None, None, None, None,
                ("Arcane Shot", "Deal $2 damage."), ("奥术射击", "造成$2点伤害。")),
    "EX1_543": (9, "MINION", "LEGENDARY", "EXPERT1", 8, 8, ["CHARGE"], "BEAST",
                ("King Krush", "<b>Charge</b>"), ("暴龙王克鲁什", "<b>冲锋</b>")),
}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit("Frozen input drift: " + path)
    archives = {}
    for lang in ("enUS", "zhCN"):
        rows = json.loads((ROOT / f"content/sources/4944.{lang}.cards.json").read_text(encoding="utf-8"))
        assert len(rows) == len({row["id"] for row in rows}), "duplicate archive ID"
        archives[lang] = {row["id"]: row for row in rows if row["id"] in ROWS}
        assert set(archives[lang]) == set(ROWS)
        for id, (cost, kind, rarity, card_set, attack, health, mechanics, race, en_words, zh_words) in ROWS.items():
            row = archives[lang][id]
            assert (row.get("cost"), row.get("type"), row.get("rarity"), row.get("set"),
                    row.get("attack"), row.get("health"), row.get("mechanics"), row.get("race"),
                    row.get("collectible"), row.get("playerClass"), row.get("name"), row.get("text")) == (
                    cost, kind, rarity, card_set, attack, health, mechanics, race, True, "HUNTER",
                    *(en_words if lang == "enUS" else zh_words)), f"archive drift: {lang}/{id}"
        assert archives[lang]["DS1_185"].get("playRequirements") == {"REQ_TARGET_TO_PLAY": 0}
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 289 and len({card["id"] for card in cards}) == 289
    assert manifest["card_ids"] == [card["id"] for card in cards]
    assert manifest["ruleset_id"] == "classic-slice-rules-v95"
    assert not set(ROWS) & {card["id"] for card in cards}
    cards.extend([
        dict(id="DS1_185", revision="4944-r1", name=archives["zhCN"]["DS1_185"]["name"],
             **{"class": "Hunter"}, kind="Spell", cost=1, attack=0, health=0, durability=0,
             collectible=True, keywords=[], effects=[{"op": "Damage", "amount": 2, "target": "Chosen"}],
             rarity="Free", targeting={"kind": "Character", "requirement": "Required"}),
        dict(id="EX1_543", revision="4944-r1", name=archives["zhCN"]["EX1_543"]["name"],
             **{"class": "Hunter"}, kind="Minion", cost=9, attack=8, health=8, durability=0,
             collectible=True, keywords=["Charge"], effects=[], rarity="Legendary", race="Beast"),
    ])
    manifest.update(release_id=NEW, card_ids=[card["id"] for card in cards])
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v33 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if check else "Generated") + " " + NEW + ": 291 definitions, Hunter 2/25; frozen v32 and bilingual 4944 verified")

if __name__ == "__main__":
    main()
