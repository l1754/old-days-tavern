"""Check active instructions only. Historic reports and optional local QA trees are not commands."""
from pathlib import Path
import json
import re
from check_dev_baseline import require

GUIDES = ["AGENTS.md", "README.md", "docs/README.md", "docs/HANDOFF.md",
          "docs/CLASSIC_READINESS.md", "docs/DEVELOPMENT_WORKFLOW.md", "docs/ROADMAP.md"]
VERIFY = "python -B scripts/card_batch.py verify"
OBSOLETE = re.compile(
    r"build_classic_v\d+\.py|matrix-(?:shaman|warlock|priest|paladin)|classic-4944-classes-v\d+"
    r"|剩余三职业|仅授权已确认的最小改造|只交付.*流程优化|本轮只做文档"
    r"|0\.60\.\d+(?![0-9-])|(?:牧师|术士|萨满)25直到发布"
)
REQUIRED = ("card_batch.py plan $release", "card_batch.py check $release",
            "card_batch.py generate $release", "check_classes_sources.py --catalog",
            "card_batch.py audit $release", "card_audit.py", "rule_audit.py", "coverage_matrix.py",
            "fmt --all -- --check", "clippy --workspace --all-targets", "test --workspace --locked",
            "npm.cmd test", "npm.cmd run typecheck", "npm.cmd run format:check", "npm.cmd run build",
            "plan-batch $batch", "soak-batch $batch 1000 600", "matrix-batch $batch 0 25",
            "batch_checkpoints", "黄金回放", "正常关闭", "仅用户明确请求才发布")


def check_guide(name, text):
    hit = OBSOLETE.search(text)
    require(hit is None, f"{name}: historical instruction or fixed version: {hit and hit[0]}")
    if name in ("AGENTS.md", "README.md", "docs/HANDOFF.md", "docs/DEVELOPMENT_WORKFLOW.md"):
        require(VERIFY in text, f"{name}: missing common preflight")
    if name == "docs/DEVELOPMENT_WORKFLOW.md":
        for key in REQUIRED:
            require(key in text, f"missing workflow gate: {key}")


def check_status(text, report):
    dev = report["development"]["version"]
    current = report["default_content"]
    published = report["published_release"]["version"]
    require(f"开发版 **{dev}**" in text, "development status drift")
    require(f"正式版 **{published}**" in text, "headline publication drift")
    require(re.findall(r"^\| 当前正式 \| ([\d.]+)", text, re.M) == [published],
            "publication status drift")
    require(f"artifacts/releases/{published}/release.json" in text, "missing publication record")
    for title, fact in [
        ("开发身份", dev),
        ("默认内容", current["release"]),
        ("默认内容", f"{current['definitions']}定义／{current['collectible']}收藏"),
        ("Classic覆盖", f"{current['collectible']}/{current['classic_total']}"),
        ("开发身份", current["ruleset"]), ("开发身份", current["engine_revision"]),
        ("开发身份", f"ability{current['ability_level']}"),
    ]:
        rows = [line for line in text.splitlines() if line.startswith(f"| {title} |")]
        require(len(rows) == 1 and re.search(r"(?<!\d)" + re.escape(fact) + r"(?!\d)", rows[0].split("|")[2]),
                f"status drift: {title} {fact}")


def check(root: Path, report):
    for name in GUIDES:
        path = root / name
        text = path.read_text(encoding="utf-8")
        check_guide(name, text)
        for link in re.findall(r"\]\(<?([^)>]+)>?\)", text):
            if "://" in link or link.startswith("#"):
                continue
            target = (path.parent / link.split("#")[0]).resolve()
            require(target.is_relative_to(root) and target.exists(), f"{name}: invalid link {link}")
    check_status((root / "docs/STATUS.md").read_text(encoding="utf8"), report)
    nav = (root / "docs/README.md").read_text(encoding="utf8")
    for page in ("STATUS", "HANDOFF", "VALIDATION", "OPEN_ISSUES", "DEVELOPMENT_WORKFLOW",
                 "CLASSIC_READINESS", "ROADMAP"):
        require(f"({page}.md)" in nav, f"missing active page: {page}")
    # Stop known copy-per-version patterns without making old helpers new prerequisites.
    legacy = set(json.loads((root / "scripts/legacy_content_builders.json").read_text(encoding="utf-8")))
    for path in (root / "scripts").glob("build_*_content.py"):
        require(path.name in legacy, f"use a batch manifest instead: {path.name}")
    for path in (root / "scripts").glob("build_classic_v*.py"):
        match = re.fullmatch(r"build_classic_v(\d+)\.py", path.name)
        require(match and 3 <= int(match[1]) <= 47, f"register a batch instead: {path.name}")
    for path in (root / "apps/simulator/src").glob("matrix_*.rs"):
        require(path.stem in {"matrix_priest", "matrix_paladin", "matrix_warlock", "matrix_shaman"},
                f"use matrix-batch instead: {path.name}")
    for path in (root / "crates/game-storage/tests").glob("*_checkpoints.rs"):
        require(path.stem in {"batch_checkpoints", "priest_checkpoints", "warlock_checkpoints",
                              "shaman_checkpoints", "readiness_checkpoints"},
                f"use batch_checkpoints instead: {path.name}")
