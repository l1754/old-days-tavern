"""Python acceptance for Paladin v44 (does not invoke Cargo)."""
import copy
import hashlib
import json
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import build_classic_v44 as v44


class PaladinContentTests(unittest.TestCase):
    def test_archive_and_cumulative_snapshot(self):
        cards, release, changes = v44.build()
        self.assertEqual(len(cards), 347)
        self.assertEqual(sum(c["collectible"] for c in cards), 282)
        self.assertEqual(release["ruleset_id"], "classic-slice-rules-v106")
        self.assertEqual(release["card_ids"], [c["id"] for c in cards])
        self.assertEqual(len(changes), 83)
        self.assertEqual({c["field"] for c in changes}, {"rarity"})
        before = v44.load(f"content/cards/{v44.OLD}.json")
        for old, new in zip(before, cards):
            expected = copy.deepcopy(old)
            if "rarity" in new:
                expected.update(rarity=new["rarity"])
            self.assertEqual(expected, new, old["id"])
        self.assertEqual({c["id"] for c in cards[320:]}, set(v44.IDS))
        self.assertEqual(sum(c["collectible"] for c in cards[320:]), 25)

    def test_every_new_id_drift_is_rejected(self):
        cards, release, _ = v44.build()
        original = v44.ROOT
        with tempfile.TemporaryDirectory(prefix="paladin-content-") as directory:
            root = Path(directory)
            for relative in v44.FROZEN:
                target = root / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(original / relative, target)
            for folder, value in (("cards", cards), ("releases", release)):
                (root / f"content/{folder}/{v44.NEW}.json").write_text(json.dumps(value, ensure_ascii=False, indent=2)+"\n", encoding="utf-8", newline="\n")
            with patch.object(v44, "ROOT", root):
                v44.generate(check=True)
                for id in v44.IDS:
                    changed = copy.deepcopy(cards)
                    row = next(c for c in changed if c["id"] == id)
                    row["cost"] += 1
                    (root / f"content/cards/{v44.NEW}.json").write_text(json.dumps(changed, ensure_ascii=False, indent=2)+"\n", encoding="utf-8", newline="\n")
                    with self.assertRaisesRegex(ValueError, "v44 snapshot drift"):
                        v44.generate(check=True)

    def test_current_build_check_includes_v44(self):
        text = (v44.ROOT / "scripts/build_content.py").read_text(encoding="utf-8")
        self.assertIn("from build_classic_v44 import generate", text)
        self.assertIn("check_classic_v44(check=True)", text)

    def test_all_27_bilingual_full_records_are_source_locked(self):
        source = v44.archives()
        for lang in ("enUS", "zhCN"):
            path = f"content/sources/4944.{lang}.cards.json"
            self.assertEqual(hashlib.sha256((v44.ROOT/path).read_bytes()).hexdigest(), v44.FROZEN[path])
            self.assertTrue(all("name" in source[lang][id] for id in v44.IDS))
        for id in v44.IDS:
            self.assertEqual(set(source["enUS"][id]), set(source["zhCN"][id]))


if __name__ == "__main__":
    unittest.main()
