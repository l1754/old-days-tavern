"""Build Hunter v40 from SHA-locked v39 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v39"
NEW = "classic-4944-classes-v40"
FROZEN = {
    f"content/cards/{OLD}.json": "920767252fe1378d10f19bac14d3723087cd8198e79798b0e28ae9fa4a744ef7",
    f"content/releases/{OLD}.json": "75eb28eb6caa957ea9fecb6a2bf4f3817f573fb6f0c7c2614945f579a0a2b544",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_609": ((2, "SPELL", "COMMON", "EXPERT1", None, None, ["SECRET"], None, True, "HUNTER", "Snipe", "<b>Secret:</b> When your opponent plays a minion, deal $4 damage to it.", None), ("狙击", "<b>奥秘：</b>当你的对手打出一张随从牌时，对该随从造成$4点伤害。")),
    "EX1_610": ((2, "SPELL", "COMMON", "EXPERT1", None, None, ["SECRET"], None, True, "HUNTER", "Explosive Trap", "<b>Secret:</b> When your hero is attacked, deal $2 damage to all enemies.", None), ("爆炸陷阱", "<b>奥秘：</b>当你的英雄受到攻击，对所有敌人造成$2点伤害。")),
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
    assert len(cards) == 312 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v101"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    for id, trigger in (("EX1_609", "DamagePlayedMinion"), ("EX1_610", "DamageAllEnemiesOnHeroAttacked")):
        cards.append(dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"], **{"class": "Hunter"}, kind="Spell", cost=2, attack=0, health=0, durability=0, collectible=True, rarity="Common", keywords=[], effects=[], secret={"trigger": trigger, "amount": 4 if id == "EX1_609" else 2}))
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v102", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v40 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v40: 314 definitions, Hunter 20/25")

if __name__ == "__main__":
    main()
