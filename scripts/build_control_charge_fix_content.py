import json

def generate_control_charge_fix(root,check):
    for prefix in ["classic-4944","tgt-9786"]:
        for parent,suffix in [("self-damage-decks-v1","self-damage-decks-v2"),("questing-v1","questing-control-v1")]:
            base=f"{prefix}-{parent}";release=f"{prefix}-{suffix}"
            cards=(root/f"content/cards/{base}.json").read_bytes()
            manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"))
            manifest.update(release_id=release,ruleset_id=("classic" if prefix.startswith("classic") else "tgt")+"-slice-rules-v55")
            data=json.dumps(manifest,ensure_ascii=False,indent=2)+"\n"
            card_path=root/f"content/cards/{release}.json";manifest_path=root/f"content/releases/{release}.json"
            if check:
                assert card_path.read_bytes()==cards,f"Card bytes drift: {release}"
                assert manifest_path.read_text(encoding="utf-8")==data,f"Manifest drift: {release}"
            else:
                card_path.write_bytes(cards);manifest_path.write_text(data,encoding="utf-8")
            print(f"{'Checked' if check else 'Generated'} {release}")
