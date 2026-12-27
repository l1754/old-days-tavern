"""Standard content intake. Generate creates new snapshots. Audit writes isolated reports."""
import argparse
from collections import Counter
from datetime import date
import hashlib
import json
from pathlib import Path
import re
import sys
import subprocess
import time

import check_dev_baseline as baseline
import coverage_matrix as coverage
from check_dev_baseline import require, object_pairs

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "content"
BATCHES = CONTENT / "batches"
KINDS = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon",
         "HERO_POWER": "HeroPower", "HERO": "Hero"}
FIELDS = ("cost", "attack", "health", "durability")
SOURCE_FIELDS = FIELDS + ("type", "rarity", "set", "mechanics", "race", "collectible",
                          "playerClass", "playRequirements", "entourage", "overload", "spellDamage")
LEGACY = {f"classic-4944-classes-v{v}" for v in (45, 46, 47)}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path, pin=None):
    raw = path.read_bytes()
    require(pin is None or digest(raw) == pin, f"SHA256 mismatch: {path.name}")
    return json.loads(raw, object_pairs_hook=object_pairs)


def encode(value):
    return (json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False) + "\n").encode()


def unique(rows):
    by_id = {row["id"]: row for row in rows}
    require(by_id and len(by_id) == len(rows) and all(by_id), "empty/duplicate ID")
    return by_id


def sources(patch):
    pins = read(CONTENT / "sources/SHA256.json")
    if patch == "4944":
        return [unique(read(CONTENT / "sources" / name, pins[name]))
                for name in ("4944.enUS.cards.json", "4944.zhCN.cards.json")]
    name = f"{patch}.CardDefs.xml"
    require(digest((CONTENT / "sources" / name).read_bytes()) == pins[name], f"bad pin: {name}")


def diff():
    previous = {}
    reports = []
    for patch, _, sets in coverage.VERSIONS:
        sources(patch)
        rows = unique(coverage.pool_for(patch, sets))
        common = rows.keys() & previous.keys()
        changed = {key: [previous[key]["cost"], rows[key]["cost"]] for key in sorted(common)
                   if previous[key]["cost"] != rows[key]["cost"]}
        reports.append(dict(patch=patch, pool=len(rows),
                            added=sorted(rows.keys() - previous.keys()) if previous else [],
                            absent_review_required=sorted(previous.keys() - rows.keys()),
                            cost_changes=changed))
        previous = rows
    return reports


def legacy(spec):
    # The three historical modules are read-only sources for old mappings only.
    # No import name, executable path or command is supplied by the manifest.
    import build_classic_v45 as a
    import build_classic_v46 as b
    import build_classic_v47 as c
    mod = {m.NEW: m for m in (a, b, c)}[spec["release"]]
    require(spec["parent"] == mod.OLD and spec["ruleset"] == mod.RULESET, "legacy identity")
    for path, pin in mod.FROZEN.items():
        require(digest((ROOT / path).read_bytes()) == pin, f"frozen drift: {path}")
    require(set(mod.IDS) == set(mod.BEHAVIORS), "unmapped legacy behavior")
    mod.archives()  # keep historical source-specific assertions
    return [(k, mod.BEHAVIORS[k]) for k in mod.IDS], mod is not a


def changes(spec):
    if spec.get("legacy") is True:
        require(spec["release"] in LEGACY, "new batch cannot use legacy import")
        return legacy(spec)
    require(spec["release"] not in LEGACY, "historical batch cannot be replaced")
    entries = spec["changes"]
    require(isinstance(entries, list) and entries, "missing behavior mappings")
    # Inspect the existing Rust wire declarations, do not keep a parallel list of effect names.
    model = (ROOT / "crates/game-model/src/lib.rs").read_text(encoding="utf-8")
    card = model.split("pub struct CardDef {", 1)[1].split("\n}", 1)[0]
    fields = set(re.findall(r"^    pub (\w+):", card, re.M))
    effect = model.split("pub enum EffectOp {", 1)[1].split("\n}", 1)[0]
    ops = set(re.findall(r"^    (\w+)", effect, re.M))
    for entry in entries:
        require(set(entry) == {"id", "behavior", "kind", "tests"}, "bad change fields")
        tests = entry["tests"]
        require(isinstance(tests, list) and tests and all(isinstance(t, str) and t.strip()
                for t in tests), f"missing tests: {entry['id']}")
        behavior = entry["behavior"]
        require(isinstance(behavior, dict) and entry["kind"] in ("plain", "reuse", "compose", "new"),
                "bad behavior kind")
        if entry["kind"] == "plain":
            require(not behavior, "plain must be explicit and empty")
        else:
            require(any(behavior.values()), f"empty behavior: {entry['id']}")
        require(set(behavior) <= fields, f"unknown CardDef field: {entry['id']}")
        for field in ("effects", "deathrattle", "end_of_turn"):
            actions = behavior.get(field, [])
            require(isinstance(actions, list) and all(isinstance(a, dict) and a.get("op") in ops
                    for a in actions), f"unknown {field} operation: {entry['id']}")
    return [(row["id"], row["behavior"]) for row in entries], True


def validate_spec(spec):
    require(spec["patch"] in {"4944", "6284", "7234"}, "unsupported patch")
    xml = spec["patch"] != "4944"
    prefix = {"4944":"classic-4944", "6284":"naxx-6284", "7234":"gvg-7234"}[spec["patch"]]
    pattern = r"-classes-v[1-9][0-9]*" if xml else r"-[a-z0-9_-]+"
    require(re.fullmatch(prefix + pattern, spec["release"]), "invalid release id")
    require(re.fullmatch(r"classic-4944-[a-z0-9_-]+", spec["parent"]) or
            (xml and re.fullmatch(r"naxx-6284-classes-v[0-9]+",spec["parent"])), "invalid parent")
    keys = {"schema", "parent", "release", "ruleset", "rng", "sha256", "patch",
            "corrections", "matrix", "checkpoints"}
    keys.add("legacy" if "legacy" in spec else "changes")
    if xml:
        keys.add("text_review")
    if spec["patch"] == "7234":
        keys.add("removals")
        require(spec["parent"] == "naxx-6284-classes-v2", "expected complete Naxx parent")
    require(set(spec) == keys and spec["schema"] == 1 and spec["parent"] != spec["release"],
            "invalid schema, fields or parent")
    require(set(spec["sha256"]) == {"cards", "releases"} and all(
        re.fullmatch("[0-9a-f]{64}", s) for s in spec["sha256"].values()), "bad parent pins")
    rules = prefix if xml else "classic-slice"
    require(re.fullmatch(rules+r"-rules-v[0-9]+", spec["ruleset"]), "bad ruleset")
    rows = spec["matrix"]
    classes = [r["class"] for r in rows]
    require(classes and len(classes) == len(set(classes)) and
            set(classes) <= set(coverage.CLASSES) - {"Neutral"}, "invalid matrix roster")
    for row in rows:
        require(set(row) in ({"class"}, {"class", "cards"}, {"class", "extras"}), "bad deck type")
        for field in ("cards", "extras"):
            if field in row:
                ids = row[field]
                require(isinstance(ids, list) and all(isinstance(i, str) and i for i in ids)
                        and (field != "cards" or len(ids) == 30), "bad deck list")
    require(spec["checkpoints"], "no disk cases")
    for case in spec["checkpoints"]:
        require(set(case) == {"classes", "seed", "after", "resume"} and len(case["classes"]) == 2
                and set(case["classes"]) <= set(classes)
                and all(type(case[k]) is int for k in ("seed", "after", "resume"))
                and 0 <= case["seed"] < 2**64 and 0 <= case["after"] <= 600
                and 1 <= case["resume"] <= 600, "invalid checkpoint")


def xml_archive(patch):
    import card_audit
    sources(patch)
    return card_audit.load_xml(patch, CONTENT / "sources" / f"{patch}.CardDefs.xml")


def check_deck_preview(data, patch, archive):
    """Check historical deck references without registering a playable release."""
    require(data["patch"] == patch and set(data) == {"patch", "cards", "decks"}, "wrong preview patch")
    cards = data["cards"]
    fields = ("name", "cost", "class", "kind", "rarity")
    for key, card in cards.items():
        ref = archive[key]
        require(ref["collectible"] and ref["kind"] in {"Spell", "Weapon", "Minion"}
                and card == {f: ref[f] for f in fields}, f"invalid preview card: {key}")
    classes = {c["class"] for c in archive.values() if c["collectible"] and c["kind"] == "Hero"}
    decks = unique(data["decks"])
    used, seen, links = set(), set(), set()
    counts = Counter()
    for key, deck in decks.items():
        hero, ids = deck["class"], deck["cards"]
        require(hero in classes and len(ids) == 30 and deck["name"].strip(), f"bad deck: {key}")
        source = deck["source"]
        require(re.fullmatch(r"https://(?:www|linuxtest)\.hearthpwn\.com/decks/\d+-[a-z0-9-]+", source)
                and source not in links and date.fromisoformat(deck["date"]), f"bad source: {key}")
        links.add(source)
        signature = tuple(sorted(ids))
        require(signature not in seen, f"duplicate deck: {key}")
        seen.add(signature)
        for cid, copies in Counter(ids).items():
            require(cards[cid]["class"] in {hero, "Neutral"} and
                    copies <= (1 if cards[cid]["rarity"] == "Legendary" else 2),
                    f"illegal card or count: {key}/{cid}")
        used.update(ids)
        counts[hero] += 1
    require(used == set(cards) and set(counts) == classes, "preview coverage mismatch")
    return dict(patch=patch, decks=len(decks), cards=len(used), classes=dict(counts))


def xml_transition(spec, old, release):
    patch = spec["patch"]
    archive = xml_archive(patch)
    previous = release["historical_patch"].split(".")[-1]
    changed = set()
    if previous != patch:
        if previous == "4944":
            _, zh = sources(previous)
            parent_pool = set(unique(coverage.load_4944()))
        else:
            zh = xml_archive(previous)
            parent_pool = {k for k,c in zh.items() if c["collectible"] and c["kind"] in ("Minion","Weapon","Spell")}
        def normalized(text):
            return re.sub(r"\s+|<[^>]+>|[$#]", "", text or "")
        changed = {k for k in old if k in archive and normalized(zh[k].get("text")) != normalized(archive[k]["text"])}
        require({k for k,v in old.items() if v["collectible"]} == parent_pool,
                "incomplete parent pool")
        require(spec.get("removals", []) == sorted(old.keys() - archive.keys()), "unreviewed removals")
        for cid in spec.get("removals", []):
            del old[cid]
    review = spec["text_review"]
    require(isinstance(review, dict) and set(review) == changed
            and all(isinstance(v, str) and v.strip() for v in review.values()), "unreviewed text changes")
    expected = []
    for cid, card in old.items():
        src = archive[cid]
        for field in (*FIELDS, "kind", "name", "class", "race", "rarity", "collectible"):
            if card.get(field) != src[field]:
                require((field in FIELDS or (patch=="7234" and field=="race")) and previous != patch, f"unreviewed {cid}.{field}")
                expected.append(dict(id=cid,field=field,before=card.get(field),after=src[field]))
                card[field] = src[field]
        if previous != patch:
            card["revision"] = patch + "-r1"
    require(spec["corrections"] == expected, "unreviewed stat changes")
    prefix,version,day = {"6284":("naxx","1.1.0.6284","2014-08-20"),"7234":("gvg","2.0.0.7234","2014-12-08")}[patch]
    ref = read(CONTENT / "releases" / f"{prefix}-{patch}-slice-v1.json")
    require(ref["historical_patch"] == version and ref["date"] == day
            and any(url.endswith("/CardDefs.xml") for url in ref["sources"]), "archive reference mismatch")
    release.update({k:ref[k] for k in ("historical_patch","date","sources")})
    release["status"] = "partial-support-experimental-freeze"
    return archive


def build(spec):
    validate_spec(spec)
    # Historical child batches pin immutable pre-revision parent bytes.
    parent = CONTENT
    if spec["release"] == "naxx-6284-classes-v1":
        parent = CONTENT / "history" / "0.60.18"
    cards, release = [read(parent / folder / (spec["parent"] + ".json"), spec["sha256"][folder])
                      for folder in ("cards", "releases")]
    old = unique(cards)
    parent_patch = "1.1.0.6284" if spec["parent"].startswith("naxx-") else "1.0.0.4944"
    require(release["card_ids"] == list(old) and release["release_id"] == spec["parent"]
            and release["rng_version"] == spec["rng"] and release["historical_patch"] == parent_patch,
            "parent identity/order mismatch")
    xml = spec["patch"] != "4944"
    if xml:
        archive = xml_transition(spec, old, release)
        cards = list(old.values())
    else:
        en, zh = sources(spec["patch"])
    rows, race = changes(spec)
    seen = set(old)
    edits = set()
    for edit in ([] if xml else spec["corrections"]):
        cid, field = edit["id"], edit["field"]
        require(set(edit) == {"id", "field", "before", "after"} and field == "race"
                and (cid, field) not in edits and old[cid].get(field) == edit["before"]
                and en[cid][field] == zh[cid][field] and en[cid][field].title() == edit["after"]
                and edit["before"] != edit["after"], f"unproven correction: {cid}")
        edits.add((cid, field))
        old[cid][field] = edit["after"]
    for cid, behavior in rows:
        require(cid not in seen, f"duplicate card {cid}")
        seen.add(cid)
        if xml:
            from card_audit import XML_DETAILS
            src = archive[cid]
            flags = src["mechanics"]
            # A cumulative pool can backfill an uncollectible token from the core set.
            expansion = src["set_id"] == {"6284":12,"7234":13}[spec["patch"]]
            core_token = src["set_id"] == 2 and not src["collectible"] and cid.endswith("t") and cid[:-1] in old
            require((expansion or core_token) and src["name"] and src["name_en"]
                    and bool(src["text"]) == bool(src["text_en"])
                    and (behavior or not (src["text"] or flags)),
                    f"invalid expansion card or plain behavior: {cid}")
            keywords = set(behavior.get("keywords", []))
            for flag, keyword in (("TAUNT", "Taunt"), ("POISONOUS", "Poisonous"),
                                  ("CANT_BE_TARGETED_BY_SPELLS", "Elusive"),
                                  ("CANT_BE_TARGETED_BY_HERO_POWERS", "Elusive")):
                require((flag in flags) == (keyword in keywords), f"XML keyword drift: {cid}.{flag}")
            require("DEATHRATTLE" not in flags or behavior.get("deathrattle"),
                    f"XML deathrattle missing: {cid}")
            card = {k: v for k, v in src.items() if k not in XML_DETAILS and v is not None}
            require(not (set(behavior) & (set(src) | {"id","revision"})), f"metadata override {cid}")
            card.update(id=cid,revision=spec["patch"]+"-r1",**behavior)
            card.setdefault("keywords", [])
            card.setdefault("effects", [])
            cards.append(card)
            continue
        a, b = en[cid], zh[cid]
        if not behavior and not spec.get("legacy"):
            require(not (a.get("text") or b.get("text") or a.get("mechanics")),
                    f"plain card has archived rules: {cid}")
        for field in SOURCE_FIELDS:
            require((field in a) == (field in b) and a.get(field) == b.get(field),
                    f"bilingual drift: {cid}.{field}")
        card = dict(id=cid, revision="4944-r1", name=b["name"],
                    **{"class": a.get("playerClass", "NEUTRAL").title()},
                    kind=KINDS[a["type"]], collectible=a.get("collectible", False))
        card.update({k: a.get(k, 0) for k in FIELDS})
        for field in (("rarity", "race") if race else ("rarity",)):
            if field in a:
                card[field] = a[field].title()
        require(not (set(behavior) & (set(card) | {"race", "rarity"})), f"metadata override {cid}")
        card.update(behavior)
        card.setdefault("keywords", [])
        card.setdefault("effects", [])
        cards.append(card)
    for card in cards:
        for field in ("effects", "deathrattle", "end_of_turn"):
            for action in card.get(field, []):
                for key in ("card", "into", "token", "requires"):
                    if key in action:
                        require(action[key] in seen, f"unresolved reference: {card['id']}.{field}.{key}")
    release.update(release_id=spec["release"], ruleset_id=spec["ruleset"],
                   card_ids=[c["id"] for c in cards])
    patch, _, sets = next(v for v in coverage.VERSIONS if v[0] == spec["patch"])
    pool = unique(coverage.pool_for(patch,sets))
    actual = {c["id"] for c in cards if c["collectible"]}
    require(actual <= pool.keys(), "collectible outside target archive")
    if xml and spec["ruleset"] in ("naxx-6284-rules-v2","naxx-6284-rules-v3","gvg-7234-rules-v1","gvg-7234-rules-v2","gvg-7234-rules-v3"):
        if patch=="7234":
            require({k for k,v in archive.items() if v["set_id"]==13} <= seen, "missing GvG token")
        require(actual == pool.keys(), "incomplete cumulative expansion")
        release["battlecry_ids"] = sorted(cid for cid in seen if "BATTLECRY" in archive[cid]["mechanics"])
        release["status"] = "cumulative"
    complete = {cls for cls in coverage.CLASSES if cls != "Neutral" and
                all(k in actual for k, row in pool.items() if row["class"] == cls)}
    if xml:
        complete = set(coverage.CLASSES) - {"Neutral"}
    require({r["class"] for r in spec["matrix"]} == complete, "matrix omits or adds classes")
    for row in spec["matrix"]:
        if "extras" in row:
            ids = {k for k in actual if pool[k]["class"] == row["class"]}
            require(len(ids) + len(row["extras"]) == 30 and set(row["extras"]) <= ids,
                    "bad coverage deck, use explicit cards for large pools")
    return {"cards": encode(cards), "releases": encode(release)}, len(actual), len(pool)


def check_coverage(report, release, actual, total):
    require(not report.get("error") and report["release"] == release
            and report["pool"] == total and report["implemented"] == actual
            and sum(c["implemented"] for c in report["classes"].values()) == actual
            and sum(c["pool"] for c in report["classes"].values()) == total
            and 0 < actual <= total, "coverage report is incomplete or inconsistent")


def client_text(patch, cards):
    archive = xml_archive(patch)
    return {key: re.sub(r"<[^>]*>|[$#]", "", archive[key]["text"]).strip()
            for key in sorted(unique(cards)) if archive[key]["text"]}


def model_text_overrides():
    """Store only earlier card texts that differ from the existing 7234 table."""
    latest = read(ROOT / "apps/desktop/src/text7234.json")
    result = {}
    for patch, release in [("4944", "classic-4944-classes-v48"), ("6284", "naxx-6284-classes-v2")]:
        cards = read(CONTENT / "cards" / (release + ".json"))
        archive = sources(patch)[1] if patch == "4944" else xml_archive(patch)
        overrides = {}
        for key in sorted(unique(cards)):
            text = re.sub(r"<[^>]*>|[$#]", "", archive.get(key, {}).get("text") or "").strip()
            if text != latest.get(key, ""):
                overrides[key] = text
        result[patch] = overrides
    return result


def run(spec, mode):
    require(mode in ("plan", "generate", "check"), "unknown mode")
    data, actual, total = build(spec)
    rid = spec["release"]
    paths = {key: CONTENT / key / (rid + ".json") for key in data}
    if mode == "generate":
        require(rid not in LEGACY and not any(p.exists() for p in paths.values()),
                "refusing to overwrite existing or historical content")
        for key, path in paths.items():
            with path.open("xb") as out:
                out.write(data[key])
    if mode != "plan":
        for key, path in paths.items():
            require(path.read_bytes() == data[key], f"snapshot drift: {path}")
        if spec["patch"] == "7234":
            labels = ROOT / "apps" / "desktop" / "src" / "text7234.json"
            expected = client_text(spec["patch"], json.loads(data["cards"]))
            if mode == "generate" and not labels.exists():
                with labels.open("xb") as out:
                    out.write(encode(expected))
            require(read(labels) == expected, "desktop archive text drift")
        patch, label, sets = next(v for v in coverage.VERSIONS if v[0] == spec["patch"])
        check_coverage(coverage.summarize(patch, label, sets, rid.split("-")[0]+"-"+patch, rid), rid, actual, total)
    n = len(spec["matrix"])
    return dict(release=rid, mode=mode, normalized_batch_sha256=digest(encode(spec)),
                collectible=actual, pool=total, targets={k: digest(v) for k, v in data.items()},
                classes=n, planned_matrix=n*(n+1)*25, planned_soak=1000,
                disk_cases=len(spec["checkpoints"]), runtime_gates="NOT_RUN", publication="NOT_EVALUATED")


def load_spec(rid):
    require(re.fullmatch(r"[a-z0-9_-]+", rid), "invalid batch id")
    spec = read(BATCHES / (rid + ".json"))
    require(spec["release"] == rid, "batch filename mismatch")
    return spec


def audit(rid):
    """Run fixed content checks with fresh evidence. Never start the product or publish."""
    import workflow_guard
    status = baseline.check(ROOT)
    require(status["ok"], str(status["errors"]))
    workflow_guard.check(ROOT, status)
    spec = load_spec(rid)
    summary = run(spec, "check")
    spec_path = BATCHES / (rid + ".json")
    summary["batch_file_sha256"] = digest(spec_path.read_bytes())
    folder = ROOT / ".tools" / "batch-audits" / f"{rid}-{time.time_ns()}"
    folder.mkdir(parents=True, exist_ok=False)
    print(f"Evidence: {folder}", file=sys.stderr, flush=True)
    steps = [
        ("build_content.py", "--check"),
        ("check_classes_sources.py", "--catalog", f"content/cards/{rid}.json"),
        ("card_audit.py", "--release", rid, "--output", str(folder / "CARD_AUDIT.md")),
        ("rule_audit.py", "--release", rid, "--output", str(folder / "RULE_AUDIT.md")),
        ("coverage_matrix.py", "--release", rid, "--json"),
    ]
    records = []
    summary.update(evidence=str(folder), cwd=str(ROOT), python=sys.version, steps=records,
                   started_ns=time.time_ns(), content_checks_passed=False)
    try:
        for script, *args in steps:
            path = ROOT / "scripts" / script
            command = [sys.executable, "-B", str(path), *args]
            row = dict(argv=command, script_sha256=digest(path.read_bytes()), exit=None)
            records.append(row)
            proc = subprocess.run(command, cwd=ROOT, capture_output=True, check=False)
            row["exit"] = proc.returncode
            for stream in ("stdout", "stderr"):
                name = script + "." + stream
                raw = getattr(proc, stream)
                (folder / name).write_bytes(raw)
                row[stream] = dict(file=name, sha256=digest(raw))
            require(proc.returncode == 0, f"{script} failed: {proc.returncode}")
            if "--output" in args:
                report = Path(args[-1])
                require(rid in report.read_text(encoding="utf-8"), f"wrong target in {report.name}")
                row["report_sha256"] = digest(report.read_bytes())
            if script == "coverage_matrix.py":
                rows = json.loads(proc.stdout, object_pairs_hook=object_pairs)
                selected = [r for r in rows if r.get("patch") == spec["patch"]]
                require(len(selected) == 1, "missing or duplicate coverage row")
                check_coverage(selected[0], rid, summary["collectible"], summary["pool"])
        require(digest(spec_path.read_bytes()) == summary["batch_file_sha256"]
                and load_spec(rid) == spec and run(spec, "check")["targets"] == summary["targets"],
                "batch drift during content checks")
        summary["content_checks_passed"] = True
    finally:
        summary["ended_ns"] = time.time_ns()
        (folder / "index.json").write_bytes(encode(summary))
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["plan", "check", "generate", "diff", "verify", "audit"])
    parser.add_argument("release", nargs="?")
    args = parser.parse_args()
    if args.mode in ("diff", "verify"):
        require(args.release is None, "unexpected release")
        if args.mode == "diff":
            return diff()
        import workflow_guard
        status = baseline.check(ROOT)
        require(status["ok"], str(status["errors"]))
        workflow_guard.check(ROOT, status)
        require(read(ROOT / "apps/desktop/src/text7234.json") == client_text(
            "7234", read(CONTENT / "cards/gvg-7234-classes-v1.json")),
            "GvG model card text drift")
        require(read(ROOT / "apps/desktop/src/modelTexts.json") == model_text_overrides(),
                "historical model card text drift")
        previews = [check_deck_preview(read(CONTENT / "decks" / f"{name}-{patch}-preview.json"),
                                       patch, xml_archive(patch))
                    for name, patch in [("gvg", "7234")]]
        rid = status["default_content"]["release"]
        return dict(run(load_spec(rid), "check"), workflow_verified=True,
                    expansions=[run(load_spec(release), "check") for release in
                                ("naxx-6284-classes-v2", "gvg-7234-classes-v1") if release != rid],
                    deck_previews=previews,
                    development=status["development"]["version"],
                    formal_version=status["published_release"]["version"])
    require(args.release, "explicit release required")
    if args.mode == "audit":
        return audit(args.release)
    return run(load_spec(args.release), args.mode)


if __name__ == "__main__":
    try:
        print(json.dumps(main(), indent=2))
    except (OSError, KeyError, TypeError, ValueError, AssertionError, IndexError) as error:
        print(f"FAILED: {error}", file=sys.stderr)
        sys.exit(1)
