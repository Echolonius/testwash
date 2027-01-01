#!/usr/bin/env python3
"""Verify versions, README pins, changelog entries, and benchmark counts stay in sync.

Zero external dependencies (Python 3 stdlib only).

Usage:
  python3 scripts/check_sync.py
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def read_text(rel: str) -> str:
    return (REPO_ROOT / rel).read_text(encoding="utf-8")


def extract_cargo_version() -> str:
    text = read_text("Cargo.toml")
    m = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    if not m:
        raise RuntimeError("Could not find version in Cargo.toml")
    return m.group(1)


def extract_language_count() -> int:
    text = read_text("src/model.rs")
    m = re.search(r"pub enum Language\s*\{(.*?)\}", text, re.DOTALL)
    if not m:
        raise RuntimeError("Could not find pub enum Language in src/model.rs")
    variants = re.findall(r"^\s*([A-Z][A-Za-z0-9]*)\s*,", m.group(1), re.MULTILINE)
    js_ts_family = {"JavaScript", "TypeScript", "Tsx"}
    grouped = {
        ("JavaScript/TypeScript" if v in js_ts_family else v)
        for v in variants
        if v != "Yaml"
    }
    if not grouped:
        raise RuntimeError("No language variants found in pub enum Language")
    return len(grouped)


def main() -> int:
    errors: list[str] = []
    version = extract_cargo_version()

    # 1. Manifests and wrappers
    server_json = json.loads(read_text("server.json"))
    if server_json.get("version") != version:
        errors.append(f"server.json version is {server_json.get('version')!r}, expected {version!r}")
    for pkg in server_json.get("packages", []):
        if pkg.get("version") != version:
            errors.append(
                f"server.json package {pkg.get('identifier')!r} version is {pkg.get('version')!r}, expected {version!r}"
            )

    npm_pkg = json.loads(read_text("wrappers/npm/package.json"))
    if npm_pkg.get("version") != version:
        errors.append(f"wrappers/npm/package.json version is {npm_pkg.get('version')!r}, expected {version!r}")

    root_pkg_path = REPO_ROOT / "package.json"
    if root_pkg_path.exists():
        root_pkg = json.loads(root_pkg_path.read_text(encoding="utf-8"))
        if root_pkg.get("version") != version:
            errors.append(f"package.json version is {root_pkg.get('version')!r}, expected {version!r}")

    pyproject = read_text("wrappers/pypi/pyproject.toml")
    if f'version = "{version}"' not in pyproject:
        errors.append(f'wrappers/pypi/pyproject.toml missing version = "{version}"')

    pypi_cli = read_text("wrappers/pypi/testwash_cli.py")
    if f'DEFAULT_VERSION = "{version}"' not in pypi_cli:
        errors.append(f'wrappers/pypi/testwash_cli.py missing fallback DEFAULT_VERSION = "{version}"')

    formula = read_text("Formula/testwash.rb")
    if f'version "{version}"' not in formula:
        errors.append(f'Formula/testwash.rb missing version "{version}"')
    for m in re.finditer(r"releases/download/v(\d+\.\d+\.\d+)/", formula):
        if m.group(1) != version:
            errors.append(f"Formula/testwash.rb URL points to v{m.group(1)}, expected v{version}")

    # 2. README.md version pins
    readme = read_text("README.md")
    for m in re.finditer(r"Echolonius/testwash@v(\d+\.\d+\.\d+)", readme):
        if m.group(1) != version:
            errors.append(f"README.md action pin is @v{m.group(1)}, expected @v{version}")
    for m in re.finditer(r"repo:\s*https://github\.com/Echolonius/testwash\s*\n\s*rev:\s*v(\d+\.\d+\.\d+)", readme):
        if m.group(1) != version:
            errors.append(f"README.md pre-commit rev is v{m.group(1)}, expected v{version}")

    # 3. CHANGELOG.md has an entry for the current version
    changelog = read_text("CHANGELOG.md")
    if f"## [{version}]" not in changelog:
        errors.append(f"CHANGELOG.md missing heading '## [{version}]'")

    # 4. Benchmark counts match benchmarks/manifest.json
    manifest = json.loads(read_text("benchmarks/manifest.json"))
    patches = manifest.get("patches", [])
    total = len(patches)
    adv = sum(1 for p in patches if p.get("suite") == "adversarial")
    real = total - adv

    if (
        f"**{total} SHA-256-pinned patches**" not in readme
        or f"**{adv} checked-in adversarial AI-agent weakening patches**" not in readme
        or f"**{adv}/{adv} caught" not in readme
        or f"across the {total} total entries" not in readme
    ):
        errors.append(
            f"README.md benchmark counts out of sync (expected {adv} adversarial, {total} total)"
        )

    bench_readme = read_text("benchmarks/README.md")
    if f"{adv} realistic small patches" not in bench_readme or f"{real} unique merged pull requests" not in bench_readme or f"({total} total entries)" not in bench_readme:
        errors.append(f"benchmarks/README.md counts out of sync (expected {adv} adversarial, {real} real, {total} total)")

    status = read_text("docs/STATUS.md")
    if f"`v{version}`" not in status:
        errors.append(f"docs/STATUS.md does not mention `v{version}`")
    if f"{adv}/{adv} checked-in patches caught" not in status or f"{total} total manifest entries" not in status:
        errors.append(f"docs/STATUS.md benchmark counts out of sync (expected {adv}/{adv} and {total} total)")

    roadmap = read_text("ROADMAP.md")
    if f"v{version})" not in roadmap:
        errors.append(f"ROADMAP.md Shipped heading does not reference v{version}")
    if f"{total}-patch manifest" not in roadmap or f"{adv} checked-in adversarial patches" not in roadmap:
        errors.append(f"ROADMAP.md benchmark counts out of sync (expected {total}-patch and {adv} adversarial)")

    # 5. Landing page & i18n canonical contract
    index_html = read_text("docs/index.html")
    if f'"softwareVersion": "{version}"' not in index_html or f"v{version} &middot;" not in index_html:
        errors.append(f"docs/index.html version out of sync (expected {version})")
    if f"{adv} / {adv} caught" not in index_html or f"{total} SHA-256-pinned patches" not in index_html:
        errors.append(f"docs/index.html benchmark counts out of sync (expected {adv}/{adv} and {total} total)")

    marker = "testwash:i18n primary=en secondary=ja scope=top20 policy=translate-prose-preserve-identifiers"
    for rel in ("docs/I18N.md", "AGENTS.md"):
        if marker not in read_text(rel):
            errors.append(f"{rel} missing canonical i18n marker")

    # 6. Lossless TRANSPARENCY.md self-verification (rule count, source map, zero network deps)
    rules_rs = read_text("src/rules.rs")
    rule_count = len(re.findall(r"^\s+RuleMeta\s*\{", rules_rs, re.MULTILINE))
    lang_count = extract_language_count()
    transparency = read_text("TRANSPARENCY.md")
    tp_marker = "testwash:transparency-policy mode=self-verified source=Cargo.toml,src/rules.rs,src/"
    for rel in ("TRANSPARENCY.md", "AGENTS.md"):
        if tp_marker not in read_text(rel):
            errors.append(f"{rel} missing transparency policy marker")
    if f"({rule_count} rules " not in transparency:
        errors.append(f"TRANSPARENCY.md rule count out of sync (expected {rule_count} rules)")
    if f"**{rule_count} toggleable**" not in readme:
        errors.append(f"README.md rule count out of sync (expected {rule_count} toggleable)")
    if readme.count(f"**{lang_count} + CI & configs**") < 2:
        errors.append(
            f"README.md language count out of sync (expected at least two '**{lang_count} + CI & configs**' entries)"
        )
    if f"View all {rule_count} rules across {lang_count} languages," not in readme:
        errors.append(
            f"README.md rules summary heading out of sync (expected {rule_count} rules across {lang_count} languages)"
        )
    for m in re.finditer(r"\b(\d+) \+ CI\b", readme):
        if int(m.group(1)) != lang_count:
            errors.append(
                f"README.md has stale language count '{m.group(0)}' (expected {lang_count} + CI)"
            )
    for m in re.finditer(r"View all (\d+) rules across (\d+) languages", readme):
        if int(m.group(1)) != rule_count or int(m.group(2)) != lang_count:
            errors.append(
                f"README.md has stale summary count '{m.group(0)}' (expected {rule_count} rules across {lang_count} languages)"
            )
    if f"**{rule_count} toggleable rules**" not in roadmap:
        errors.append(f"ROADMAP.md rule count out of sync (expected {rule_count} toggleable rules)")
    if f"{rule_count} toggleable rules" not in status:
        errors.append(f"docs/STATUS.md rule count out of sync (expected {rule_count} toggleable rules)")
    if f"({rule_count} rules " not in status:
        errors.append(f"docs/STATUS.md snapshot rule count out of sync (expected ({rule_count} rules ...)")
    if f"**Languages ({lang_count} + CI/build configs):**" not in status:
        errors.append(
            f"docs/STATUS.md language count out of sync (expected {lang_count} + CI/build configs)"
        )
    for m in re.finditer(r"\b(\d+) \+ CI(?:/build)?\b", status):
        if int(m.group(1)) != lang_count:
            errors.append(
                f"docs/STATUS.md has stale language count '{m.group(0)}' (expected {lang_count} + CI)"
            )
    if f"Formula/testwash.rb" in status and f"synced to published `v{version}`" not in status:
        errors.append(f"docs/STATUS.md Homebrew version out of sync (expected v{version})")
    if f"<strong>{rule_count} rules</strong>" not in index_html:
        errors.append(f"docs/index.html rule count out of sync (expected {rule_count} rules)")

    for rs_file in sorted((REPO_ROOT / "src").rglob("*.rs")):
        if rs_file.name not in transparency:
            rel_rs = rs_file.relative_to(REPO_ROOT).as_posix()
            errors.append(f"TRANSPARENCY.md missing source file reference for {rel_rs}")

    analyzer_line = next(
        (ln for ln in transparency.splitlines() if ln.startswith("- **Language & domain analyzers:**")),
        "",
    )
    if analyzer_line:
        seen_rs: set[str] = set()
        for name in re.findall(r"`([a-z_]+\.rs)`", analyzer_line):
            if name in seen_rs:
                errors.append(f"TRANSPARENCY.md lists duplicate analyzer entry `{name}`")
            seen_rs.add(name)

    cargo_toml = read_text("Cargo.toml")
    deps_match = re.search(r"\[dependencies\]\s*(.*?)(?:\n\[|\Z)", cargo_toml, re.DOTALL)
    if deps_match:
        deps_section = deps_match.group(1)
        forbidden_net = ("reqwest", "hyper", "ureq", "curl", "attohttpc", "surf", "isahc", "tokio", "socket2")
        for crate in forbidden_net:
            if re.search(rf"^\s*{crate}\s*=", deps_section, re.MULTILINE):
                errors.append(f"Cargo.toml [dependencies] includes unexpected network/async crate `{crate}`")

    # 7. No opaque binary/WASM blobs or embedded byte payloads in src/
    forbidden_exts = {".wasm", ".bin", ".dll", ".so", ".dylib"}
    for path in sorted((REPO_ROOT / "src").rglob("*")):
        if path.is_file() and path.suffix.lower() in forbidden_exts:
            rel = path.relative_to(REPO_ROOT).as_posix()
            errors.append(f"Unexpected binary/WASM blob in src/: {rel}")
        elif path.is_file() and path.suffix == ".rs":
            text = path.read_text(encoding="utf-8")
            if "include_bytes!" in text:
                rel = path.relative_to(REPO_ROOT).as_posix()
                errors.append(f"Unexpected include_bytes! embedded payload in {rel}")

    # 8. Dynamic glossary matches src/rules.rs
    glossary_script = REPO_ROOT / "scripts" / "gen_glossary.py"
    if glossary_script.exists():
        import subprocess

        res = subprocess.run(
            [sys.executable, str(glossary_script), "--check"],
            capture_output=True,
            text=True,
        )
        if res.returncode != 0:
            detail = (res.stderr or res.stdout).strip()
            errors.append(detail or "docs/GLOSSARY.md is out of sync with src/rules.rs")

    if errors:
        print("Sync check failed:", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(
        f"Sync check passed: v{version}, {lang_count} languages, {rule_count} rules, "
        f"{adv} adversarial + {real} real = {total} benchmark entries."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
