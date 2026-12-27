"""Build Hunter v41 from SHA-locked v40 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v40"
NEW = "classic-4944-classes-v41"
FROZEN = {
    f"content/cards/{OLD}.json": "9f6a6a652a64e1377f213367c9ad29666c30b72c1db4eda78028fd97e81ea089",
    f"content/releases/{OLD}.json": "a4d84fe09b4c693a40e0894a1511d75f85a0c7d383ca14d0364caed1b439780c",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_554": ([2,"SPELL","EPIC","EXPERT1",None,None,["SECRET"],None,True,"HUNTER","Snake Trap","<b>Secret:</b> When one of your minions is attacked, summon three 1/1 Snakes.",None], ["毒蛇陷阱","<b>奥秘：</b>当你的随从受到攻击时，召唤3条1/1的蛇。"]),
    "EX1_554t": ([0,"MINION","COMMON","EXPERT1",1,1,None,"BEAST",None,"HUNTER","Snake",None,None], ["蛇",None]),
    "EX1_611": ([2,"SPELL","COMMON","EXPERT1",None,None,["SECRET"],None,True,"HUNTER","Freezing Trap","<b>Secret:</b> When an enemy minion attacks, return it to its owner's hand and it costs (2) more.",None], ["冰冻陷阱","<b>奥秘：</b>当一个敌方随从进攻时，将其移回其拥有者的手中，并使其法力值消耗增加（2）点。"]),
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
    assert len(cards) == 314 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v102"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    for id, trigger in (("EX1_554", "SummonSnakesOnMinionAttacked"), ("EX1_611", "ReturnAttackingMinion")):
        cards.append(dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"], **{"class": "Hunter"}, kind="Spell", cost=2, attack=0, health=0, durability=0, collectible=True, rarity="Epic" if id == "EX1_554" else "Common", keywords=[], effects=[], secret={"trigger": trigger}))
    cards.append(dict(id="EX1_554t", revision="4944-r1", name="蛇", **{"class": "Hunter"}, kind="Minion", cost=0, attack=1, health=1, durability=0, collectible=False, rarity="Common", race="Beast", keywords=[], effects=[]))
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v103", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v41 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v41: 317 definitions, Hunter 22/25")

if __name__ == "__main__":
    main()
