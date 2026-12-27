"""Build Hunter v43 from SHA-locked v42 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v42"
NEW = "classic-4944-classes-v43"
FROZEN = {
    f"content/cards/{OLD}.json": "7d4e40c164819a7d80e7a29f3e2b3e2005866a136fe739654fe6c373beedab8b",
    f"content/releases/{OLD}.json": "87951313219a00492c2b011d4e00b75d210491c6329adf812cfa51ce82ff122c",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_533": ([2,"SPELL","RARE","EXPERT1",None,None,["SECRET"],None,True,"HUNTER","Misdirection","<b>Secret:</b> When a character attacks your hero, instead he attacks another random character.",None], ["误导","<b>奥秘：</b>当一个角色攻击你的英雄时，改为该角色攻击另一个随机角色。"]),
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
    assert len(cards) == 319 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v104"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    cards.append(dict(id="EX1_533", revision="4944-r1", name=archives["zhCN"]["EX1_533"]["name"], **{"class": "Hunter"}, kind="Spell", cost=2, attack=0, health=0, durability=0, collectible=True, rarity="Rare", keywords=[], effects=[], secret={"trigger": "RedirectHeroAttack"}))
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v105", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v43 snapshot drift: " + str(path))
        else:
            with path.open("xb") as output:
                output.write(blob)
    print(("Checked" if args.check else "Generated") + " v43: 320 definitions, Hunter 25/25")

if __name__ == "__main__":
    main()
