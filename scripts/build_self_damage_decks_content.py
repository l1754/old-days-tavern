import json

def generate_self_damage_decks(root,check):
 for prefix in ["classic-4944","tgt-9786"]:
  base=f"{prefix}-blademaster-v1";release=f"{prefix}-self-damage-decks-v1"
  cards=(root/f"content/cards/{base}.json").read_text(encoding="utf-8")
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest["release_id"]=release
  for directory,text in [("cards",cards),("releases",json.dumps(manifest,ensure_ascii=False,indent=2)+"\n")]:
   path=root/f"content/{directory}/{release}.json"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
