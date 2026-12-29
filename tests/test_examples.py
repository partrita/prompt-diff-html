import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"
OUTPUTS = ("diff.html", "diff.md", "diff.json", "diff.txt")


def test_run_demo_reproduces_committed_examples(tmp_path):
    env = dict(os.environ)
    env["PROMPT_DIFF_DEMO_OUT"] = str(tmp_path)
    env["PROMPT_DIFF_HTML_BIN"] = f"{sys.executable} -m prompt_diff_html"
    result = subprocess.run(
        ["bash", str(EXAMPLES / "run_demo.sh")],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    for name in OUTPUTS:
        fresh = (tmp_path / name).read_text(encoding="utf-8")
        committed = (EXAMPLES / name).read_text(encoding="utf-8")
        assert fresh == committed, f"{name} is stale — rerun examples/run_demo.sh"


def test_committed_json_report_summary():
    data = json.loads((EXAMPLES / "diff.json").read_text(encoding="utf-8"))
    assert data["old"]["path"] == "examples/system_v1.md"
    assert data["new"]["path"] == "examples/system_v2.md"
    summary = data["summary"]
    assert summary["lines_added"] == 10
    assert summary["lines_removed"] == 1
    assert summary["lines_modified"] == 4
    assert summary["tokens_old"] == data["old"]["tokens"]
    assert summary["tokens_new"] == data["new"]["tokens"]
    assert summary["tokens_delta"] == data["new"]["tokens"] - data["old"]["tokens"]
    assert summary["tokens_growth_pct"] > 10.0
    assert summary["fail_on_growth_pct"] is None
    assert summary["growth_exceeded"] is False
    assert [s["heading"] for s in data["sections"]] == [
        "System Prompt — Atlas Support Assistant",
        "Role",
        "Style",
        "Language",
        "Tools",
        "Safety",
        "Output Format",
    ]
    statuses = [s["status"] for s in data["sections"]]
    assert statuses == ["unchanged", "modified", "modified", "modified", "modified", "modified", "added"]
    added = data["sections"][-1]
    assert added["old_tokens"] == 0 and added["token_delta"] == added["new_tokens"]
    # fenced code block inside Tools must NOT become its own section
    assert "example only" not in " ".join(s["heading"] for s in data["sections"])
    # modified rows carry old/new inline spans
    modified = [line for line in data["lines"] if line["kind"] == "modified"]
    assert len(modified) == 4
    for line in modified:
        assert line["old_spans"][-1] is not None
        assert any(span["op"] in ("delete", "insert") for span in line["new_spans"] + line["old_spans"])
        old_side = "".join(span["text"] for span in line["old_spans"])
        new_side = "".join(span["text"] for span in line["new_spans"])
        assert old_side == line["old_text"]
        assert new_side == line["new_text"]
    assert data["token_estimate"]["method"] == "heuristic-v1"


def test_committed_text_report_contents():
    text = (EXAMPLES / "diff.txt").read_text(encoding="utf-8")
    assert text.startswith("prompt-diff-html 0.1.0 — diff report\n")
    assert "tokens* : 329 -> 466 (+137, +41.6%)" in text
    assert "lines   : +10 added · -1 removed · ~4 modified · 31 unchanged" in text
    assert "sections: 1 added · 0 removed · 5 modified · 1 unchanged" in text
    assert "~ Be concise and [-brief-]{+thorough+}." in text
    assert "~ 한국어로 질문하면 [-친절-]{+정중+}하게" in text
    assert "heuristic estimate" in text
    assert "gate" not in text


def test_committed_markdown_report_contents():
    md = (EXAMPLES / "diff.md").read_text(encoding="utf-8")
    assert md.startswith("# Prompt diff report\n")
    assert "| File | `examples/system_v1.md` | `examples/system_v2.md` | |" in md
    assert "| Tokens (heuristic*) | 329 | 466 | +137 (+41.6%) |" in md
    assert "| added | 2 | Output Format |" in md
    assert "[-brief-]{+thorough+}" in md


def test_committed_html_report_is_self_contained():
    html = (EXAMPLES / "diff.html").read_text(encoding="utf-8")
    assert html.startswith("<!doctype html>")
    assert html.rstrip().endswith("</html>")
    assert "<script" not in html.lower()
    assert "<link" not in html.lower()
    assert "http://" not in html and "https://" not in html
    assert "prefers-color-scheme: dark" in html
    assert "<del>brief</del>" in html and "<ins>thorough</ins>" in html
    assert 'class="row modified"' in html
    assert "heuristic-v1" in html
    assert html.count('<div class="row ') == 46  # 45 new lines + 1 removed-only row


def test_python_module_entrypoint_version():
    result = subprocess.run(
        [sys.executable, "-m", "prompt_diff_html", "version"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0
    assert result.stdout == "prompt-diff-html 0.1.0\n"
