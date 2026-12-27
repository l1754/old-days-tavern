"""Report card coverage against the pinned 4944 archive; no network or mutations."""
import json
import sys
from collections import Counter
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
ROOT = Path(__file__).resolve().parents[1]
def latest_classic_release():
    manifests = [json.loads(p.read_text(encoding="utf-8")) for p in (ROOT / "content/releases").glob("classic-4944-*.json")]
    return max(manifests, key=lambda m: (int(m["ruleset_id"].rsplit("v", 1)[1]), len(m["card_ids"]), m["release_id"]))["release_id"]

RELEASE = sys.argv[1] if len(sys.argv) > 1 else latest_classic_release()
if not RELEASE.startswith("classic-4944-") or any(c not in "abcdefghijklmnopqrstuvwxyz0123456789-" for c in RELEASE):
    raise SystemExit("Pass a classic-4944 release identifier")
cards = json.loads((ROOT / f"content/cards/{RELEASE}.json").read_text(encoding="utf-8"))
archive = json.loads((ROOT / "content/sources/4944.enUS.cards.json").read_text(encoding="utf-8"))
known = {card["id"] for card in cards}
report = {"release": RELEASE, "scope": "collectible minions, spells and weapons only", "classes": {}}
for name in ["Mage", "Warrior", "Neutral"]:
    reference = [card for card in archive if card.get("collectible")
                 and card.get("type") in {"MINION", "SPELL", "WEAPON"}
                 and card.get("playerClass", "NEUTRAL") == name.upper()]
    supported = [card for card in cards if card["collectible"] and card["class"] == name]
    missing = [{"id": card["id"], "name": card["name"], "cost": card.get("cost"),
                "text": card.get("text", "")} for card in reference if card["id"] not in known]
    report["classes"][name] = {
        "supported": len(supported), "archive_total": len(reference),
        "supported_kinds": dict(sorted(Counter(card["kind"] for card in supported).items())),
        "missing": sorted(missing, key=lambda card: card["id"]),
    }
print(json.dumps(report, ensure_ascii=False, indent=2))

