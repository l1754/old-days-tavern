"""Immutable class finishers using existing damage and weapon rules."""
import json
from check_finishers_sources import check as check_sources

def generate_finishers(root, check):
    check_sources(root)
    for prefix in ["classic-4944","tgt-9786"]:
        base=f"{prefix}-water-elemental-v1";release=f"{prefix}-finishers-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for id,name,cls,kind,cost,attack,durability,rarity,effects in [
            ("EX1_279","炎爆术","Mage","Spell",10,0,0,"Epic",[{"op":"Damage","amount":10,"target":"Chosen"}]),
            ("CS2_112","奥金斧","Warrior","Weapon",5,5,2,"Common",[]),
        ]:
            cards.append(dict(id=id,revision="4944-r1",name=name,**{"class":cls},kind=kind,cost=cost,
                attack=attack,health=0,durability=durability,collectible=True,rarity=rarity,keywords=[],effects=effects))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path.name}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} pinned finishers {release}")
