"""Read-only daily preflight, Python 3.10+ / standard library only.
Exit 0 = lightweight checks passed; 1 = baseline error; 2 = CLI misuse.
No subprocesses, builds, data generation, user-data discovery or QA traversal.
--verify-release hashes latest published files and its direct acceptance summary,
never the summary's links. Unsupported source/schema shapes fail closed.
"""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath, PureWindowsPath
import re
import sys

NOTICE = "预检不替代 Rust/FE 测试、AI 长跑、存读档或 GUI 门禁；不验证运行时可用性。"
IDENTIFIER = "local.olddays.hearthstone"
PRERELEASE = r"(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
VERSION = re.compile(r"(0|[1-9][0-9]*)[.](0|[1-9][0-9]*)[.](0|[1-9][0-9]*)"
                     + r"(?:-(" + PRERELEASE + r"(?:[.]" + PRERELEASE + r")*))?"
                     + r"(?:[+][0-9A-Za-z-]+(?:[.][0-9A-Za-z-]+)*)?")
SHA = re.compile(r"[0-9a-fA-F]{64}")


class Invalid(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise Invalid(message)


def version_key(value):
    require(isinstance(value, str) and VERSION.fullmatch(value), f"invalid version: {value!r}")
    match = VERSION.fullmatch(value)
    prerelease = tuple((0, int(part)) if part.isdigit() else (1, part)
                       for part in (match[4] or "").split(".") if part)
    # SemVer precedence ignores build metadata; numeric prereleases sort numerically.
    return (*map(int, match.group(1, 2, 3)), match[4] is None, prerelease)


def object_pairs(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate JSON key: {key}")
        result[key] = value
    return result


class Reader:
    def __init__(self, root):
        self.root = Path(root).resolve(strict=True)
        require(self.root.is_dir(), "root is not a directory")
        self.reads = []

    def path(self, name):
        require(isinstance(name, str) and name, "empty/non-string path")
        # Both dialects are checked on every OS; colon also blocks NTFS streams.
        require(not PureWindowsPath(name).drive and not PureWindowsPath(name).is_absolute()
                and not PurePosixPath(name).is_absolute() and ":" not in name
                and "\\" not in name and "\x00" not in name,
                f"unsafe absolute/Windows path: {name!r}")
        require(all(part not in ("", ".", "..") for part in name.split("/")),
                f"unsafe relative path: {name!r}")
        target = (self.root / name).resolve()
        require(target.is_relative_to(self.root), f"path escapes root (including symlink): {name}")
        require(target == self.root / name, f"symlink/redirection input is not supported: {name}")
        return target

    def data(self, name):
        path = self.path(name)
        require(path.is_file(), f"missing regular file: {name}")
        self.reads.append(name)
        return path.read_bytes()

    def text(self, name):
        return self.data(name).decode("utf-8-sig")

    def json(self, name):
        return json.loads(self.text(name), object_pairs_hook=object_pairs)

    def digest(self, name):
        path = self.path(name)
        require(path.is_file(), f"missing regular file: {name}")
        self.reads.append(name)
        digest, size = hashlib.sha256(), 0
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                size += len(chunk)
                digest.update(chunk)
        return size, digest.hexdigest()


def unique_rows(rows, label):
    require(isinstance(rows, list) and rows, f"{label}: empty/non-list data")
    result = {}
    for row in rows:
        require(isinstance(row, dict) and isinstance(row.get("id"), str) and row["id"],
                f"{label}: missing/invalid id")
        require(row["id"] not in result, f"{label}: duplicate id {row['id']}")
        result[row["id"]] = row
    return result


def without_comments(source):
    # Preserve quoted strings (including URLs) while excluding stale commented code.
    return re.sub(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
                  lambda match: match[0] if match[0].startswith('"') else " " + "\n" * match[0].count("\n"),
                  source, flags=re.S)


def rust_body(source, name):
    # Narrow structural reader, not a Rust interpreter; unrecognized shapes fail.
    source = without_comments(source)
    matches = list(re.finditer(r"(?:pub(?:[(][^)]*[)])?\s+)?fn\s+" + re.escape(name)
                              + r"\s*[(][^)]*[)][^{;]*[{]", source))
    require(len(matches) == 1, f"Rust function missing/ambiguous: {name}")
    start = matches[0].end()
    depth, pos = 1, start
    while pos < len(source):
        if source.startswith("//", pos):
            end = source.find("\n", pos)
            pos = len(source) if end < 0 else end + 1
        elif source.startswith("/*", pos):
            end = source.find("*/", pos + 2)
            require(end >= 0, "unclosed Rust comment")
            pos = end + 2
        elif source[pos] == '"':
            pos += 1
            while pos < len(source) and source[pos] != '"':
                pos += 2 if source[pos] == "\\" else 1
            pos += 1
        else:
            depth += (source[pos] == "{") - (source[pos] == "}")
            if depth == 0:
                return source[start:pos]
            pos += 1
    raise Invalid(f"unclosed Rust function: {name}")


def desktop(reader):
    package = reader.json("apps/desktop/package.json")
    lock = reader.json("apps/desktop/package-lock.json")
    tauri = reader.json("apps/desktop/src-tauri/tauri.conf.json")
    cargo = reader.text("apps/desktop/src-tauri/Cargo.toml")
    section = re.search(r"(?ms)^\s*\[package\]\s*(.*?)(?=^\s*\[|\Z)", cargo)
    require(section, "Cargo [package] missing")
    cargo_version = re.findall(r'^version\s*=\s*"([^"\n]+)"\s*$', section[1], re.M)
    require(len(cargo_version) == 1, "Cargo package version missing/ambiguous")
    cargo_lock = reader.text("apps/desktop/src-tauri/Cargo.lock")
    locked = re.findall(r'name\s*=\s*"classic-desktop"\s+version\s*=\s*"([^"\n]+)"', cargo_lock)
    require(len(locked) == 1, "desktop Cargo.lock entry missing/ambiguous")
    versions = {"package": package["version"], "package_lock": lock["version"],
                "package_lock_root": lock["packages"][""]["version"], "cargo": cargo_version[0],
                "cargo_lock": locked[0], "tauri": tauri["version"]}
    for value in versions.values():
        version_key(value)
    require(len(set(versions.values())) == 1, f"desktop version mismatch: {versions}")
    require(tauri.get("identifier") == IDENTIFIER, "unexpected Tauri identifier (old app must stay isolated)")
    return {"version": tauri["version"], "identifier": tauri["identifier"], "versions": versions}


def content(reader):
    source = reader.text("crates/game-content/src/lib.rs")
    alias = rust_body(source, "classic_classes")
    target = re.fullmatch(r"\s*([A-Za-z_][A-Za-z_0-9]*)\s*[(][)]\s*", alias)
    require(target, "unrecognized classic_classes default delegation")
    loader = target[1]
    includes = re.findall(r'include_str!\s*[(]\s*"([^"]+)"\s*[)]', rust_body(source, loader))
    require(len(includes) == 2, "default loader must bind exactly manifest and cards")
    names = []
    for include, category in zip(includes, ("releases", "cards")):
        require(include.startswith("../../../"), "unexpected embedded content path")
        name = include[len("../../../"):]
        reader.path(name)
        require(name.startswith(f"content/{category}/") and name.endswith(".json"), "embedded manifest/cards path mismatch")
        names.append(name)
    registry = rust_body(source, "available_catalogs")
    require(re.search(r"\bclassic_classes\s*[(][)]\s*[?]", registry), "default content absent from available_catalogs")
    manifest = reader.json(names[0])
    cards = unique_rows(reader.json(names[1]), "default cards")
    release_id, rules = manifest["release_id"], manifest["ruleset_id"]
    require(isinstance(release_id, str) and release_id and isinstance(rules, str) and rules, "empty default release/rules")
    require(all(Path(name).stem == release_id for name in names), "manifest release_id/path drift")
    ids = manifest["card_ids"]
    require(isinstance(ids, list) and ids and all(isinstance(x, str) and x for x in ids), "empty/invalid manifest card_ids")
    require(len(ids) == len(set(ids)) and set(ids) == set(cards), "manifest/cards set drift")
    seed = without_comments(reader.text("apps/desktop/src-tauri/src/deck_logic.rs"))
    seeded = re.findall(r'const\s+SEEDED_RELEASE\s*:\s*&str\s*=\s*"([^"]+)"', seed)
    require(seeded == [release_id], "desktop native default release drift")
    require(re.fullmatch(r"\s*id[.]unwrap_or[(]SEEDED_RELEASE[)]\s*", rust_body(seed, "requested_release")), "unrecognized native requested_release default")
    app = without_comments(reader.text("apps/desktop/src/App.tsx"))
    ui = re.findall(r'\[releaseId,\s*setReleaseId\]\s*=\s*useState[(]"([^"]+)"[)]', app)
    require(ui == [release_id], "frontend default release drift")
    profile = rust_body(reader.text("crates/game-engine/src/lib.rs"), "rules_profile")
    binding = re.findall(r'"' + re.escape(rules) + r'"\s*=>\s*[(]\s*([0-9]+)\s*,\s*"([^"]+)"\s*[)]', profile)
    require(len(binding) == 1, "default rules missing/ambiguous in engine rules_profile")
    level, revision = int(binding[0][0]), binding[0][1]
    require(level > 0 and revision, "empty engine profile")
    require(manifest.get("historical_patch") == "1.0.0.4944", "default is not pinned Classic 4944; update preflight explicitly for later pools")
    sources = manifest.get("sources")
    require(isinstance(sources, list) and all(f"https://api.hearthstonejson.com/v1/4944/{lang}/cards.json" in sources
            for lang in ("enUS", "zhCN")), "default manifest missing fixed 4944 sources")
    pins = reader.json("content/sources/SHA256.json")
    archives = []
    for lang in ("enUS", "zhCN"):
        name = f"4944.{lang}.cards.json"
        expected = pins[name]
        require(isinstance(expected, str) and SHA.fullmatch(expected), f"invalid source SHA pin: {name}")
        raw = reader.data("content/sources/" + name)
        require(hashlib.sha256(raw).hexdigest() == expected.lower(), f"fixed archive SHA mismatch: {name}")
        archives.append(unique_rows(json.loads(raw, object_pairs_hook=object_pairs), name))
    english, chinese = archives
    def pool_of(archive):
        return {cid for cid, row in archive.items() if row.get("collectible") is True
                and row.get("type") in ("MINION", "SPELL", "WEAPON")}
    pool = pool_of(english)
    require(pool and pool == pool_of(chinese), "empty/bilingual Classic collectible pool drift")
    class_map = {x.upper(): x for x in ("Druid", "Hunter", "Mage", "Paladin", "Priest", "Rogue", "Shaman", "Warlock", "Warrior", "Dream")}
    kinds = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower", "HERO": "Hero"}
    counts, collectible = {}, set()
    for cid, card in cards.items():
        require(cid in english and cid in chinese, f"card absent from fixed archives: {cid}")
        en, cn = english[cid], chinese[cid]
        for field in ("cost", "attack", "health", "durability", "rarity", "type", "playerClass", "collectible"):
            require(en.get(field) == cn.get(field), f"bilingual archive drift: {cid}.{field}")
        require(cn.get("type") in kinds, f"unsupported default card type: {cid}")
        expected = {"class": class_map.get(cn.get("playerClass"), "Neutral"), "kind": kinds[cn["type"]],
                    "collectible": cn.get("collectible", False), "name": cn.get("name")}
        expected.update({field: cn.get(field) or 0 for field in ("cost", "attack", "health", "durability")})
        if cn.get("rarity"):
            expected["rarity"] = cn["rarity"].title()
        for field, value in expected.items():
            require(card.get(field) == value, f"fixed archive metadata drift: {cid}.{field}")
        if card["collectible"]:
            require(cid in pool, f"collectible outside Classic pool: {cid}")
            collectible.add(cid)
            counts[card["class"]] = counts.get(card["class"], 0) + 1
    if release_id == "classic-4944-classes-v46":
        from build_classic_v46 import FROZEN, validate_cards, validate_sources
        for name, digest in FROZEN.items():
            require(hashlib.sha256(reader.data(name)).hexdigest() == digest, f"v46 frozen input drift: {name}")
        source = {"enUS": english, "zhCN": chinese}
        validate_sources(source)
        inherited = unique_rows(reader.json("content/cards/classic-4944-classes-v45.json"), "v45 inherited")
        validate_cards(list(cards.values()), manifest, source, list(inherited.values()))
    require(collectible, "zero collectible default data")
    return {"release": release_id, "ruleset": rules, "engine_revision": revision, "ability_level": level,
            "definitions": len(cards), "collectible": len(collectible), "classic_total": len(pool),
            "missing": len(pool - collectible), "collectible_by_class": dict(sorted(counts.items())),
            "manifest": names[0], "cards": names[1], "loader": loader, "source_archives_sha256_verified": True}


def file_records(record):
    files = record.get("files")
    require(isinstance(files, list) and files, "published files must be a nonempty list")
    seen = set()
    for item in files:
        require(isinstance(item, dict), "invalid release file record")
        name, size, sha = item.get("file"), item.get("bytes"), item.get("sha256")
        require(isinstance(name, str) and name not in seen, "duplicate/invalid release file name")
        require(type(size) is int and size > 0 and isinstance(sha, str) and SHA.fullmatch(sha), "invalid release bytes/SHA256")
        seen.add(name)
        yield name, size, sha.lower()


def published_identity(record, portable):
    identity = {field: record.get(field) for field in ("contentRelease", "ruleset")}
    metadata = record.get("sourceMetadata") if portable else record
    require(isinstance(metadata, dict), "invalid published sourceMetadata")
    identity.update({field: metadata.get(field) for field in ("engineRevision", "abilityLevel")})
    for field in ("contentRelease", "ruleset", "engineRevision"):
        require(isinstance(identity[field], str) and identity[field], f"invalid published sourceMetadata/{field}")
    require(type(identity["abilityLevel"]) is int and identity["abilityLevel"] > 0,
            "invalid published sourceMetadata/abilityLevel")
    if portable:
        for field in ("engineRevision", "abilityLevel"):
            require(field not in record or (type(record[field]) is type(identity[field]) and record[field] == identity[field]),
                    f"conflicting published sourceMetadata/{field}")
    return identity


def published_counts(record, portable, warnings):
    if portable and "content" not in record:
        warnings.append("published historical content counts unavailable in unsigned-portable-v1; not inferred from development")
        return None
    metrics = record.get("content")
    require(isinstance(metrics, dict) and all(type(metrics.get(k)) is int and metrics[k] > 0
            for k in ("definitions", "collectible", "classicTotal")), "invalid/zero published content counts")
    require(metrics["definitions"] >= metrics["collectible"] and metrics["classicTotal"] >= metrics["collectible"],
            "invalid published count ordering")
    require(type(metrics.get("missing")) is int and metrics["missing"] == metrics["classicTotal"] - metrics["collectible"],
            "published missing count drift")
    return metrics


def verify_portable_summary(reader, directory, record, files, summary):
    require(isinstance(summary, dict) and type(summary.get("schema")) is int and summary["schema"] == 1
            and all(summary.get(field) is True for field in ("passed", "complete", "verified")),
            "portable native summary is not accepted")
    for field in ("profile", "version", "applicationIdentifier", "contentRelease", "ruleset", "rng",
                  "contentDigest", "freezeSha256", "sourceFingerprint"):
        require(summary.get(field) == record[field], f"portable acceptance identity binding mismatch: {field}")
    candidates = summary.get("candidateFullfileSHA256")
    require(isinstance(candidates, dict) and all(isinstance(sha, str) and SHA.fullmatch(sha) for sha in candidates.values())
            and {name: sha.lower() for name, sha in candidates.items()} == {name: sha for name, _, sha in files},
            "portable native candidate SHA256 bindings mismatch")
    checks = summary.get("checks")
    require(isinstance(checks, dict) and set(checks) == {"releaseProfile", "nativeGui"}, "missing portable acceptance checks")
    for label, check in checks.items():
        require(isinstance(check, dict) and all(check.get(field) is True for field in ("passed", "complete", "verified"))
                and type(check.get("exitCode")) is int and check["exitCode"] == 0,
                f"portable acceptance check did not pass: {label}")
        try:
            list(file_records({"files": check.get("evidence")}))
        except Invalid as error:
            raise Invalid(f"portable acceptance check evidence: {label}: {error}") from error
        # These are reference descriptors only. Do not read their paths or payloads.
    staged_sha = summary.get("stagedManifestSha256")
    require(isinstance(staged_sha, str) and SHA.fullmatch(staged_sha), "invalid staged manifest SHA256 binding")
    staged_raw = reader.data(directory + "/stage-release.json")
    require(hashlib.sha256(staged_raw).hexdigest() == staged_sha.lower(), "portable staged manifest SHA256 mismatch")
    staged = json.loads(staged_raw, object_pairs_hook=object_pairs)
    expected = dict(record, published=False, releasePassed=False, acceptanceSha256=None)
    # JSON booleans/integers must not compare equal through Python's False == 0.
    require(json.dumps(staged, sort_keys=True) == json.dumps(expected, sort_keys=True),
            "portable staged manifest identity mismatch")


def published(reader, verify, development, current, warnings):
    folder = reader.path("artifacts/releases")
    require(folder.is_dir(), "missing artifacts/releases directory")
    records, legacy = [], 0
    for child in sorted(folder.iterdir()):
        # Staging/backup directories are not publication candidates, regardless of their manifests.
        if not VERSION.fullmatch(child.name) or not child.is_dir():
            continue
        name = f"artifacts/releases/{child.name}/release.json"
        path = reader.path(name)
        if not path.exists():
            continue
        record = reader.json(name)
        require(isinstance(record, dict), f"malformed release record: {name}")
        record_version = record.get("version", record.get("app_version"))
        key = version_key(record_version)
        require(record_version == child.name, f"release directory/version mismatch: {name}")
        if "published" not in record:
            legacy += 1
            continue
        require(type(record["published"]) is bool, f"invalid published flag: {name}")
        if record["published"]:
            records.append((key, name, record))
    if legacy:
        warnings.append(f"{legacy} legacy release record(s) lack explicit published flag; not inferred as current publication")
    if not records:
        require(not verify, "no explicitly published release to verify")
        warnings.append("no explicitly published release record found")
        return {"status": "none", "hashes_verified": False}
    _, name, record = max(records, key=lambda item: item[0])
    require(record.get("releasePassed") is True, "latest publication lacks releasePassed=true")
    require(record.get("applicationIdentifier") == IDENTIFIER, "published applicationIdentifier mismatch")
    require("profile" not in record or record["profile"] == "unsigned-portable-v1", "unsupported published profile")
    portable = record.get("profile") == "unsigned-portable-v1"
    identity = published_identity(record, portable)
    metrics = published_counts(record, portable, warnings)
    if portable:
        require(type(record.get("schema")) is int and record["schema"] == 1, "invalid portable schema")
        require(isinstance(record.get("rng"), str) and record["rng"], "invalid portable rng identity")
        require(isinstance(record.get("contentDigest"), str) and record["contentDigest"].startswith("sha256:")
                and SHA.fullmatch(record["contentDigest"][7:]), "invalid portable contentDigest")
        for field in ("freezeSha256", "sourceFingerprint", "acceptanceSha256"):
            require(isinstance(record.get(field), str) and SHA.fullmatch(record[field]), f"invalid portable {field} binding")
    files = list(file_records(record))
    if portable:
        require(any(file.lower().endswith(".exe") for file, _, _ in files), "portable publication has no executable candidate")
    directory = name.rsplit("/", 1)[0]
    for file, _, _ in files:
        reader.path(directory + "/" + file)
    acceptance_name = None
    if portable:
        acceptance = {"sha256": record["acceptanceSha256"]}
        acceptance_name = directory + "/acceptance.json"
        reader.path(acceptance_name)
    else:
        validation = record.get("validation", {})
        require(isinstance(validation, dict), "invalid published validation")
        acceptance = validation.get("nativeFinalAcceptance")
        if acceptance is not None:
            require(isinstance(acceptance, dict) and isinstance(acceptance.get("sha256"), str)
                    and SHA.fullmatch(acceptance["sha256"]), "invalid native acceptance binding")
            acceptance_name = acceptance.get("path")
            reader.path(acceptance_name)
            parts = PurePosixPath(acceptance_name).parts
            require(parts[0] == ".tools" and "acceptance" in parts[-1].lower() and parts[-1].endswith(".json")
                    and not any(re.search(r"private|opaque|^qa$", part, re.I) for part in parts),
                    "native acceptance reference is not an allowed public summary")
        else:
            warnings.append("latest published record has no nativeFinalAcceptance binding")
    relation = "unavailable"
    if development and current:
        dev_key, release_key = version_key(development["version"]), version_key(record["version"])
        relation = "same_version" if dev_key == release_key else "development_ahead" if dev_key > release_key else "development_behind"
        if relation == "development_behind":
            warnings.append("development version is behind publication; inspect checkout/entry (reported separately)")
        if relation == "development_ahead":
            warnings.append("development version is ahead of publication; allowed, not a release consistency failure")
        elif relation == "same_version":
            fields = {"contentRelease": "release", "ruleset": "ruleset", "engineRevision": "engine_revision", "abilityLevel": "ability_level"}
            matches = all(identity[k] == current[v] for k, v in fields.items()) and (metrics is None or all(
                metrics[k] == current[v] for k, v in {"definitions": "definitions", "collectible": "collectible", "classicTotal": "classic_total", "missing": "missing"}.items()))
            if not matches:
                warnings.append("development source differs from publication at the same app version; allowed before version bump, not proof of a rebuilt release")
    verified = []
    if verify:
        for file, size, sha in files:
            actual_size, actual_sha = reader.digest(directory + "/" + file)
            require((actual_size, actual_sha) == (size, sha), f"published bytes/SHA256 mismatch: {file}")
            verified.append(file)
        if acceptance_name:
            raw = reader.data(acceptance_name)
            require(hashlib.sha256(raw).hexdigest() == acceptance["sha256"].lower(), "native acceptance SHA256 mismatch")
            summary = json.loads(raw, object_pairs_hook=object_pairs)
            if portable:
                verify_portable_summary(reader, directory, record, files, summary)
            else:
                require(isinstance(summary, dict) and summary.get("accepted") is True, "native summary is not accepted")
                require(summary.get("version") == record["version"], "native acceptance version binding mismatch")
                exe_hashes = [sha for file, _, sha in files if file.lower().endswith(".exe")]
                require(isinstance(summary.get("candidateSha256"), str) and summary["candidateSha256"].lower() in exe_hashes,
                        "native candidate SHA256 does not bind a published executable")
                # A pre-publication snapshot's published=false is normal, not an error.
    return {"record": name, "version": record["version"], "published": True,
            "release": identity["contentRelease"], "ruleset": identity["ruleset"],
            "engine_revision": identity["engineRevision"], "ability_level": identity["abilityLevel"], "content": metrics,
            "content_counts_status": "available" if metrics is not None else "unavailable",
            "development_relation": relation, "hashes_verified": verify, "verified_files": verified,
            "native_acceptance_verified": bool(verify and acceptance_name)}


def check(root, verify_release=False):
    report = {"schema": 1, "ok": False, "read_only": True, "notice": NOTICE,
              "errors": [], "warnings": [], "development": None, "default_content": None, "published_release": None,
              "environment": {"python": sys.version.split()[0], "cargo": "not probed", "npm": "not probed", "GUI_WebView2": "not probed"}}
    try:
        reader = Reader(root)
        report["root"] = str(reader.root)
    except (OSError, ValueError, RuntimeError) as error:
        report["errors"].append({"check": "root", "message": str(error)})
        return report
    def run(label, action):
        try:
            return action()
        except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError, RuntimeError) as error:
            report["errors"].append({"check": label, "message": str(error)})
            return None
    report["development"] = run("desktop", lambda: desktop(reader))
    report["default_content"] = run("default_content", lambda: content(reader))
    report["published_release"] = run("published_release", lambda: published(reader, verify_release,
        report["development"], report["default_content"], report["warnings"]))
    if not verify_release:
        report["warnings"].append("release artifact/native-summary hashes not checked; opt in with --verify-release")
    report["files_read"] = sorted(set(reader.reads))
    report["ok"] = not report["errors"]
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="workspace root (also for synthetic fixtures)")
    parser.add_argument("--json", action="store_true", help="one machine-readable JSON report on stdout")
    parser.add_argument("--verify-release", action="store_true", help="hash latest explicitly published files and direct native acceptance summary")
    args = parser.parse_args(argv)
    report = check(args.root, args.verify_release)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print("PASS" if report["ok"] else "FAIL")
        if report["development"]:
            print("Development:", report["development"]["version"], report["development"]["identifier"])
        if report["default_content"]:
            item = report["default_content"]
            print(f"Default: {item['release']} / {item['ruleset']} / {item['engine_revision']} / ability {item['ability_level']}")
            print(f"Content: {item['definitions']} definitions; {item['collectible']}/{item['classic_total']} collectible")
        if report["published_release"]:
            print("Published:", json.dumps(report["published_release"], ensure_ascii=False))
        for warning in report["warnings"]:
            print("WARNING:", warning)
        for error in report["errors"]:
            print(f"ERROR [{error['check']}]: {error['message']}")
        print("Environment: Python", report["environment"]["python"], "; cargo/npm/GUI/WebView2 not probed")
        print(NOTICE)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
