"""Generate archive-locked Classic v26 Choose One cards without modifying v25."""
import argparse
import hashlib
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v25"
NEW = "classic-4944-classes-v26"
FROZEN = {
    f"content/cards/{OLD}.json": "88eaca13b6ef27ab8f22733bc0a3cbb2be741103b0d135599e745c66dc556466",
    f"content/releases/{OLD}.json": "0be53168c93e44cc815212dc29f23315b715e0285090f28e8e63079601e2f578",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
WORDS = {
    "enUS": {
        "EX1_154": ("Wrath", "<b>Choose One</b> - Deal $3 damage to a minion; or $1 damage and draw a card."),
        "EX1_154a": ("Wrath", "Deal $3 damage to a minion."),
        "EX1_154b": ("Wrath", "Deal $1 damage to a minion. Draw a card."),
        "EX1_164": ("Nourish", "<b>Choose One</b> - Gain 2 Mana Crystals; or Draw 3 cards."),
        "EX1_164a": ("Nourish", "Gain 2 Mana Crystals."),
        "EX1_164b": ("Nourish", "Draw 3 cards."),
    },
    "zhCN": {
        "EX1_154": ("愤怒", "<b>抉择</b>：对一个随从造成$3点伤害；或者造成$1点伤害并抽一张牌。"),
        "EX1_154a": ("愤怒", "对一个随从造成$3点伤害。"),
        "EX1_154b": ("愤怒", "对一个随从造成$1点伤害，抽一张牌。"),
        "EX1_164": ("滋养", "<b>抉择</b>：获得两个法力水晶；或者抽三张牌。"),
        "EX1_164a": ("滋养", "获得两个法力水晶。"),
        "EX1_164b": ("滋养", "抽三张牌。"),
    },
}
MINION = {"kind": "Minion", "requirement": "Required"}
BRANCHES = {
    "EX1_154": [
        {"id":"EX1_154a", "targeting":MINION, "effects":[{"op":"Damage", "amount":3, "target":"Chosen"}]},
        {"id":"EX1_154b", "targeting":MINION, "effects":[{"op":"Damage", "amount":1, "target":"Chosen"},{"op":"Draw", "count":1}]},
    ],
    "EX1_164": [
        {"id":"EX1_164a", "effects":[{"op":"GainTwoManaCrystals"}]},
        {"id":"EX1_164b", "effects":[{"op":"Draw", "count":3}]},
    ],
}
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT/path).read_bytes()).hexdigest() != digest:
            raise SystemExit(f"Frozen input drift: {path}")
    archives = {}
    for language, words in WORDS.items():
        archive = json.loads((ROOT/f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        if len({c['id'] for c in archive}) != len(archive):
            raise SystemExit(f"Duplicate archive ID: {language}")
        selected = {c['id']: c for c in archive if c['id'] in words}
        if set(selected) != set(words):
            raise SystemExit(f"Missing archive branch: {language}")
        for id, source in selected.items():
            parent = id in BRANCHES
            expected = dict(cost=(2 if id == 'EX1_154' else 5 if id == 'EX1_164' else 0),type='SPELL',set='EXPERT1',playerClass='DRUID')
            for key, value in expected.items():
                if source.get(key) != value:
                    raise SystemExit(f"Archive drift: {language}/{id}/{key}")
            if (source.get('name'), source.get('text')) != words[id] or source.get('collectible') != (True if parent else None) or source.get('rarity') != ('COMMON' if id == 'EX1_154' else 'RARE' if id == 'EX1_164' else None) or source.get('playRequirements') != ({'REQ_TARGET_TO_PLAY':0,'REQ_MINION_TARGET':0} if id.startswith('EX1_154') and not parent else None):
                raise SystemExit(f"Archive wording/shape drift: {language}/{id}")
        archives[language] = selected
    cards = json.loads((ROOT/f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    if len(cards) != 271 or any(c['id'] in WORDS['enUS'] for c in cards):
        raise SystemExit('v25 catalog drift')
    for id in ('EX1_154','EX1_164'):
        src = archives['zhCN'][id]
        cards.append(dict(id=id, revision='4944-r1', name=src['name'], **{'class':'Druid'}, kind='Spell', cost=src['cost'], attack=0, health=0, durability=0, collectible=True, rarity='Common' if id == 'EX1_154' else 'Rare', keywords=[], effects=[], choices=BRANCHES[id]))
    manifest = json.loads((ROOT/f"content/releases/{OLD}.json").read_text(encoding='utf-8'))
    manifest.update(release_id=NEW,ruleset_id='classic-slice-rules-v89',card_ids=[card['id'] for card in cards])
    if len(cards) != 273 or len(set(manifest['card_ids'])) != 273:
        raise SystemExit('v26 card count drift')
    for folder, value in (('cards',cards),('releases',manifest)):
        path=ROOT/f'content/{folder}/{NEW}.json'
        data=(json.dumps(value,ensure_ascii=False,indent=2)+'\n').encode('utf-8')
        if check:
            if not path.is_file() or path.read_bytes()!=data:
                raise SystemExit(f'v26 catalog drift: {path.name}')
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {NEW}: {len(cards)} definitions, v25 frozen")
if __name__ == '__main__':
    main()
