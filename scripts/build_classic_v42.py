"""Build Hunter v42 from SHA-locked v41 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v41"
NEW = "classic-4944-classes-v42"
FROZEN = {
    f"content/cards/{OLD}.json": "53cc499f9b7ec22f8ccafa3f18ee585190596d0625cd047a49f760e4319583b1",
    f"content/releases/{OLD}.json": "a516240f4478cb6c826800d0ea8f22f53ea715e7a7c0d9db1cc03af3eed362a0",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_544": ([1,"SPELL","RARE","EXPERT1",None,None,None,None,True,"HUNTER","Flare","All minions lose <b>Stealth</b>. Destroy all enemy <b>Secrets</b>. Draw a card.",None], ["照明弹","所有随从失去<b>潜行</b>，摧毁所有敌方<b>奥秘</b>，抽一张牌。"]),
    "EX1_536": ([3,"WEAPON","RARE","EXPERT1",3,None,None,None,True,"HUNTER","Eaglehorn Bow","Whenever a <b>Secret</b> is revealed, gain +1 Durability.",None], ["鹰角弓","每当有一张<b>奥秘</b>牌被揭示时，便获得+1耐久度。"]),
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
            required = tuple(english) if lang == "enUS" else (*english[:10], *chinese, english[12])
            assert actual == required, f"archive field drift: {lang}/{id}: {actual!r}"
            if args.archive:
                print(lang, id, json.dumps(dict(zip(FIELDS, actual)), ensure_ascii=False))
    if args.archive:
        return
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    release = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 317 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v103"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    assert archives["enUS"]["EX1_536"]["durability"] == archives["zhCN"]["EX1_536"]["durability"] == 2
    for id, kind, cost, attack, durability, effects in (("EX1_544", "Spell", 1, 0, 0, [{"op": "Flare"}]), ("EX1_536", "Weapon", 3, 3, 2, [])):
        cards.append(dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"], **{"class": "Hunter"}, kind=kind, cost=cost, attack=attack, health=0, durability=durability, collectible=True, rarity="Rare", keywords=[], effects=effects))
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v104", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v42 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v42: 319 definitions, Hunter 24/25")

if __name__ == "__main__":
    main()
