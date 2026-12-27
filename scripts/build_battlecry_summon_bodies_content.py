import json
from check_battlecry_summon_bodies_sources import check as check_sources

def generate_battlecry_summon_bodies(root, check):
    check_sources(root)
    for prefix in ["classic-4944", "tgt-9786"]:
        base = f"{prefix}-battlecry-summon-v1"
        release = f"{prefix}-battlecry-summon-bodies-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for cid, name, cost, attack, health, token in [
            ("EX1_506", "鱼人猎潮者", 2, 2, 1, "EX1_506a"),
            ("CS2_151", "白银之手骑士", 5, 4, 4, "CS2_152"),
            ("EX1_506a", "鱼人斥候", 0, 1, 1, None),
            ("CS2_152", "侍从", 1, 2, 2, None),
        ]:
            cards.append(dict(id=cid, revision="4944-r1", name=name, **{"class":"Neutral"}, kind="Minion", cost=cost, attack=attack, health=health, durability=0, collectible=token is not None, rarity="Common", keywords=[], effects=[dict(op="SummonToken",card=token,count=1)] if token else []))
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release,ruleset_id=("classic" if prefix.startswith("classic") else "tgt")+"-slice-rules-v48",card_ids=[c["id"] for c in cards])
        for directory, data in [("cards",cards),("releases",manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2)+"\n"
            if check:
                assert path.read_text(encoding="utf-8")==text, f"Drift: {path}"
            else:
                path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
