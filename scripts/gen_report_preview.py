#!/usr/bin/env python3
"""Generate docs/report-preview.svg from `testwash --demo --format json`.

Zero external dependencies (Python 3 stdlib only).

Usage:
  python3 scripts/gen_report_preview.py
  python3 scripts/gen_report_preview.py --bin target/debug/testwash --sync-readme
  python3 scripts/gen_report_preview.py --bin target/debug/testwash --check
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import textwrap
from pathlib import Path
from xml.sax.saxutils import escape

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = REPO_ROOT / "docs" / "report-preview.svg"
README_PATH = REPO_ROOT / "README.md"


def run_demo_json(binary: str | None) -> dict:
    if binary:
        cmd = [binary, "--demo", "--format", "json"]
    else:
        cmd = ["cargo", "run", "--quiet", "--locked", "--", "--demo", "--format", "json"]
    proc = subprocess.run(cmd, cwd=REPO_ROOT, capture_output=True, text=True)
    if proc.returncode not in (0, 1):
        raise RuntimeError(
            f"testwash --demo failed (rc={proc.returncode}): {proc.stderr.strip()}"
        )
    return json.loads(proc.stdout)


def wrap_lines(text: str, width: int, max_lines: int = 3) -> list[str]:
    clean = " ".join(text.split())
    lines = textwrap.wrap(clean, width=width, break_long_words=True, break_on_hyphens=False)
    if not lines:
        return [""]
    if len(lines) > max_lines:
        lines = lines[:max_lines]
        if len(lines[-1]) >= 3:
            lines[-1] = lines[-1][:-1] + "…"
    return lines


def render_svg(data: dict) -> str:
    version = str(data.get("version", "0.0.0"))
    summary = data.get("summary", {})
    findings = data.get("findings", [])

    files_scanned = int(summary.get("files_scanned", 0))
    total = int(summary.get("total", len(findings)))
    errors = int(summary.get("errors", 0))
    warnings = int(summary.get("warnings", 0))

    badge_text = "ERRORS FOUND" if errors > 0 else ("WARNINGS FOUND" if warnings > 0 else "CLEAN")
    badge_w = max(130, len(badge_text) * 8 + 30)

    W = 940
    PAD = 32
    INNER_W = W - PAD * 2

    # Pre-compute row heights so cards and text never clip.
    col_level = PAD + 18
    col_rule = PAD + 112
    col_loc = PAD + 318
    col_detail = PAD + 492
    detail_w = W - PAD - col_detail - 20
    ev_box_chars = max(36, int((detail_w - 22) / 6.7))
    msg_chars = max(36, int(detail_w / 6.8))

    rows_layout = []
    for f in findings:
        msg_lines = wrap_lines(str(f.get("message", "")), msg_chars, max_lines=3)
        ev_raw = str(f.get("evidence", ""))
        ev_lines = wrap_lines(ev_raw, ev_box_chars, max_lines=2) if ev_raw else []
        ev_h = (len(ev_lines) * 16 + 16) if ev_lines else 0
        row_h = max(68, 20 + len(msg_lines) * 17 + (10 + ev_h if ev_h else 0) + 16)
        rows_layout.append((f, msg_lines, ev_lines, ev_h, row_h))

    header_y = 28
    header_h = 88
    cards_y = header_y + header_h + 20
    cards_h = 78
    table_y = cards_y + cards_h + 22
    table_head_h = 38
    table_body_h = sum(r[4] for r in rows_layout) if rows_layout else 64
    table_h = table_head_h + table_body_h
    footer_y = table_y + table_h + 28
    H = footer_y + 28

    status_bg = "#fef2f2" if errors > 0 else ("#fffbeb" if warnings > 0 else "#ecfdf5")
    status_fg = "#b91c1c" if errors > 0 else ("#b45309" if warnings > 0 else "#047857")
    status_bd = "#fecaca" if errors > 0 else ("#fde68a" if warnings > 0 else "#a7f3d0")

    parts: list[str] = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-label="testwash v{escape(version)} offline report preview">',
        "  <style>",
        "    text { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif; }",
        "    .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }",
        "    .title { font-size: 21px; font-weight: 700; fill: #0f172a; letter-spacing: -0.3px; }",
        "    .sub { font-size: 12px; fill: #64748b; }",
        "    .label { font-size: 10.5px; font-weight: 600; fill: #64748b; letter-spacing: 0.5px; }",
        "    .stat { font-size: 27px; font-weight: 700; fill: #0f172a; }",
        "    .th { font-size: 10.5px; font-weight: 700; fill: #475569; letter-spacing: 0.6px; }",
        "    .cell { font-size: 11.5px; fill: #334155; }",
        "    .msg { font-size: 12px; font-weight: 600; fill: #0f172a; }",
        "    .ev { font-size: 11px; fill: #475569; }",
        f"    .badge-txt {{ font-size: 10.5px; font-weight: 700; fill: {status_fg}; letter-spacing: 0.5px; }}",
        "    .lvl-txt { font-size: 9.5px; font-weight: 700; letter-spacing: 0.4px; }",
        "    .foot { font-size: 10.5px; fill: #64748b; }",
        "  </style>",
        f'  <rect x="0" y="0" width="{W}" height="{H}" fill="#f8fafc"/>',
        f'  <rect x="{PAD}" y="{header_y}" width="{INNER_W}" height="{header_h}" rx="12" fill="#ffffff" stroke="#e2e8f0" stroke-width="1"/>',
        f'  <text x="{PAD + 24}" y="{header_y + 39}" class="title">testwash report</text>',
        f'  <text x="{PAD + 24}" y="{header_y + 62}" class="sub">Offline static test-integrity gate · Zero LLM · v{escape(version)}</text>',
        f'  <rect x="{W - PAD - badge_w - 24}" y="{header_y + 28}" width="{badge_w}" height="32" rx="16" fill="{status_bg}" stroke="{status_bd}" stroke-width="1"/>',
        f'  <text x="{W - PAD - badge_w / 2 - 24}" y="{header_y + 48}" text-anchor="middle" class="badge-txt">{escape(badge_text)}</text>',
    ]

    # 4 stat cards
    gap = 16
    card_w = (INNER_W - gap * 3) / 4
    stats = [
        ("FILES SCANNED", files_scanned, "#4f46e5"),
        ("TOTAL FINDINGS", total, "#0f172a"),
        ("ERRORS", errors, "#dc2626" if errors > 0 else "#047857"),
        ("WARNINGS", warnings, "#d97706" if warnings > 0 else "#047857"),
    ]
    for idx, (lbl, val, accent) in enumerate(stats):
        cx = PAD + idx * (card_w + gap)
        parts.extend(
            [
                f'  <rect x="{cx:.1f}" y="{cards_y}" width="{card_w:.1f}" height="{cards_h}" rx="10" fill="#ffffff" stroke="#e2e8f0" stroke-width="1"/>',
                f'  <rect x="{cx + 18:.1f}" y="{cards_y + 18}" width="3" height="12" rx="1.5" fill="{accent}"/>',
                f'  <text x="{cx + 28:.1f}" y="{cards_y + 28}" class="label">{lbl}</text>',
                f'  <text x="{cx + 18:.1f}" y="{cards_y + 60}" class="stat">{val}</text>',
            ]
        )

    # Table container & header
    parts.extend(
        [
            f'  <rect x="{PAD}" y="{table_y}" width="{INNER_W}" height="{table_h}" rx="12" fill="#ffffff" stroke="#e2e8f0" stroke-width="1"/>',
            f'  <path d="M {PAD + 12} {table_y} H {PAD + INNER_W - 12} Q {PAD + INNER_W} {table_y} {PAD + INNER_W} {table_y + 12} V {table_y + table_head_h} H {PAD} V {table_y + 12} Q {PAD} {table_y} {PAD + 12} {table_y} Z" fill="#f1f5f9"/>',
            f'  <line x1="{PAD}" y1="{table_y + table_head_h}" x2="{PAD + INNER_W}" y2="{table_y + table_head_h}" stroke="#e2e8f0" stroke-width="1"/>',
            f'  <text x="{col_level}" y="{table_y + 23}" class="th">LEVEL</text>',
            f'  <text x="{col_rule}" y="{table_y + 23}" class="th">RULE</text>',
            f'  <text x="{col_loc}" y="{table_y + 23}" class="th">LOCATION</text>',
            f'  <text x="{col_detail}" y="{table_y + 23}" class="th">DETAILS</text>',
        ]
    )

    ry = table_y + table_head_h
    if not rows_layout:
        parts.append(
            f'  <text x="{W / 2}" y="{ry + 36}" text-anchor="middle" class="cell">No test-weakening findings detected.</text>'
        )
    else:
        for idx, (f, msg_lines, ev_lines, ev_h, row_h) in enumerate(rows_layout):
            if idx > 0:
                parts.append(
                    f'  <line x1="{PAD}" y1="{ry}" x2="{W - PAD}" y2="{ry}" stroke="#f1f5f9" stroke-width="1"/>'
                )
            sev = str(f.get("severity", "error")).upper()
            pill_w = 70 if sev == "WARNING" else 56
            if sev == "WARNING":
                pill_fill, pill_stroke, pill_fg = "#fffbeb", "#fde68a", "#b45309"
            else:
                pill_fill, pill_stroke, pill_fg = "#fef2f2", "#fecaca", "#b91c1c"
            parts.extend(
                [
                    f'  <rect x="{col_level}" y="{ry + 18}" width="{pill_w}" height="22" rx="11" fill="{pill_fill}" stroke="{pill_stroke}" stroke-width="1"/>',
                    f'  <text x="{col_level + pill_w / 2}" y="{ry + 32}" text-anchor="middle" class="lvl-txt" fill="{pill_fg}">{escape(sev)}</text>',
                    f'  <text x="{col_rule}" y="{ry + 32}" class="cell mono">{escape(str(f.get("rule_id", "")))}</text>',
                    f'  <text x="{col_loc}" y="{ry + 32}" class="cell mono">{escape(str(f.get("file", "")))}:{escape(str(f.get("line", "")))}</text>',
                ]
            )
            my = ry + 30
            for ml in msg_lines:
                parts.append(f'  <text x="{col_detail}" y="{my}" class="msg">{escape(ml)}</text>')
                my += 17
            if ev_lines:
                by = my - 6
                parts.append(
                    f'  <rect x="{col_detail}" y="{by}" width="{detail_w}" height="{ev_h}" rx="6" fill="#f1f5f9" stroke="#e2e8f0" stroke-width="1"/>'
                )
                ey = by + 19
                for el in ev_lines:
                    parts.append(f'  <text x="{col_detail + 10}" y="{ey}" class="ev mono">{escape(el)}</text>')
                    ey += 16
            ry += row_h

    parts.extend(
        [
            f'  <text x="{W / 2}" y="{footer_y + 6}" text-anchor="middle" class="foot">Generated locally by testwash · No scripts · No network · CSP: default-src &apos;none&apos;</text>',
            "</svg>",
            "",
        ]
    )
    return "\n".join(parts)


def sync_readme(version: str) -> bool:
    if not README_PATH.is_file():
        return False
    original = README_PATH.read_text(encoding="utf-8")
    updated = re.sub(
        r"Echolonius/testwash@v\d+\.\d+\.\d+",
        f"Echolonius/testwash@v{version}",
        original,
    )
    updated = re.sub(
        r"(repo:\s*https://github\.com/Echolonius/testwash\s*\n\s*rev:\s*)v\d+\.\d+\.\d+",
        rf"\1v{version}",
        updated,
    )
    if updated != original:
        README_PATH.write_text(updated, encoding="utf-8")
        return True
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate docs/report-preview.svg from testwash --demo")
    parser.add_argument("--bin", dest="binary", help="Path to testwash binary (defaults to cargo run)")
    parser.add_argument("--output", default=str(DEFAULT_OUT), help="Output SVG path")
    parser.add_argument("--sync-readme", action="store_true", help="Also sync version pins in README.md")
    parser.add_argument("--check", action="store_true", help="Fail with exit 1 if output SVG is out of date")
    args = parser.parse_args()

    data = run_demo_json(args.binary)
    version = str(data.get("version", "0.0.0"))
    svg = render_svg(data)
    out_path = Path(args.output)

    if args.check:
        if not out_path.is_file() or out_path.read_text(encoding="utf-8") != svg:
            print(
                f"{out_path} is out of date for v{version}. Run: python3 scripts/gen_report_preview.py --sync-readme",
                file=sys.stderr,
            )
            return 1
        print(f"{out_path} is up to date (v{version}).")
        return 0

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(svg, encoding="utf-8")
    print(f"Wrote {out_path} (v{version}, {len(svg)} bytes)")

    if args.sync_readme:
        changed = sync_readme(version)
        print("Updated README.md version pins." if changed else "README.md version pins already up to date.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
