import json

import pytest

from prompt_diff_html import __version__
from prompt_diff_html.cli import main

OLD_TEXT = "# Title\nbe brief\nkeep\n\n## Tools\nuse `a` and `b`\n"
NEW_TEXT = "# Title\nbe thorough\nkeep\n\n## Tools\nuse `a` and `b` and `c`\n\n## Extra\nexample 한글 문장\n"


@pytest.fixture
def files(tmp_path):
    old = tmp_path / "old.md"
    new = tmp_path / "new.md"
    old.write_text(OLD_TEXT, encoding="utf-8")
    new.write_text(NEW_TEXT, encoding="utf-8")
    return old, new


def test_version_command(capsys):
    assert main(["version"]) == 0
    assert capsys.readouterr().out == f"prompt-diff-html {__version__}\n"


def test_dash_dash_version_flag(capsys):
    with pytest.raises(SystemExit) as excinfo:
        main(["--version"])
    assert excinfo.value.code == 0
    assert __version__ in capsys.readouterr().out


def test_diff_default_format_is_text(files, capsys):
    old, new = files
    assert main(["diff", str(old), str(new)]) == 0
    out = capsys.readouterr().out
    assert out.startswith("prompt-diff-html 0.1.0 — diff report")
    assert "[-brief-]{+thorough+}" in out


def test_diff_json_format(files, capsys):
    old, new = files
    assert main(["diff", str(old), str(new), "--format", "json"]) == 0
    data = json.loads(capsys.readouterr().out)
    assert data["summary"]["growth_exceeded"] is False
    assert data["token_estimate"]["method"] == "heuristic-v1"


def test_diff_output_file_writes_and_notes_stderr(files, tmp_path, capsys):
    old, new = files
    target = tmp_path / "report.html"
    assert main(["diff", str(old), str(new), "--format", "html", "--output", str(target)]) == 0
    captured = capsys.readouterr()
    assert captured.out == ""
    assert captured.err.strip() == f"wrote {target}"
    html = target.read_text(encoding="utf-8")
    assert html.startswith("<!doctype html>")
    assert "<script" not in html.lower()


def test_fail_on_growth_pct_exceeded_exits_1_and_still_writes_report(files, tmp_path, capsys):
    old, new = files
    target = tmp_path / "out.json"
    code = main(
        [
            "diff",
            str(old),
            str(new),
            "--format",
            "json",
            "--fail-on-growth-pct",
            "5",
            "--output",
            str(target),
        ]
    )
    assert code == 1
    captured = capsys.readouterr()
    assert "exceeds --fail-on-growth-pct 5%" in captured.err
    data = json.loads(target.read_text(encoding="utf-8"))
    assert data["summary"]["growth_exceeded"] is True
    assert data["summary"]["fail_on_growth_pct"] == 5.0


def test_fail_on_growth_pct_within_limit_exits_0(files, capsys):
    old, new = files
    assert main(["diff", str(old), str(new), "--fail-on-growth-pct", "5000"]) == 0
    assert "exceeds" not in capsys.readouterr().err


def test_non_finite_growth_limit_is_exit_2(files, capsys):
    old, new = files
    assert main(["diff", str(old), str(new), "--fail-on-growth-pct", "nan"]) == 2
    assert "--fail-on-growth-pct must be a finite number" in capsys.readouterr().err


def test_missing_file_is_exit_2(tmp_path, capsys):
    old = tmp_path / "old.md"
    old.write_text("hello\n", encoding="utf-8")
    assert main(["diff", str(old), str(tmp_path / "nope.md")]) == 2
    assert "cannot read" in capsys.readouterr().err


def test_directory_as_input_is_exit_2(tmp_path, capsys):
    old = tmp_path / "old.md"
    old.write_text("hello\n", encoding="utf-8")
    assert main(["diff", str(old), str(tmp_path)]) == 2
    assert "cannot read" in capsys.readouterr().err


def test_invalid_utf8_is_exit_2(tmp_path, capsys):
    bad = tmp_path / "bad.md"
    bad.write_bytes(b"\xff\xfe\x00bad")
    good = tmp_path / "good.md"
    good.write_text("ok\n", encoding="utf-8")
    assert main(["diff", str(good), str(bad)]) == 2
    assert "UTF-8" in capsys.readouterr().err


def test_unwritable_output_is_exit_2(files, tmp_path, capsys):
    old, new = files
    target = tmp_path / "missing-dir" / "report.txt"
    assert main(["diff", str(old), str(new), "--output", str(target)]) == 2
    assert "cannot write" in capsys.readouterr().err


def test_bad_option_and_missing_args_exit_2(files):
    old, new = files
    with pytest.raises(SystemExit) as excinfo:
        main(["diff", str(old), str(new), "--format", "pdf"])
    assert excinfo.value.code == 2
    with pytest.raises(SystemExit) as excinfo:
        main(["diff", str(old)])
    assert excinfo.value.code == 2
    with pytest.raises(SystemExit) as excinfo:
        main([])
    assert excinfo.value.code == 2
    with pytest.raises(SystemExit) as excinfo:
        main(["nope"])
    assert excinfo.value.code == 2


def test_tokens_text_output(files, capsys):
    old, new = files
    assert main(["tokens", str(old), str(new)]) == 0
    out = capsys.readouterr().out
    assert "token estimate (heuristic-v1)" in out
    assert "TOTAL" in out
    assert str(old) in out and str(new) in out
    assert "heuristic estimate" in out


def test_tokens_json_output_and_total(files, capsys):
    old, new = files
    assert main(["tokens", str(old), str(new), "--format", "json"]) == 0
    data = json.loads(capsys.readouterr().out)
    assert data["tool"] == "prompt-diff-html"
    assert [item["path"] for item in data["files"]] == [str(old), str(new)]
    assert data["total"]["tokens"] == sum(item["tokens"] for item in data["files"])
    assert data["total"]["lines"] == sum(item["lines"] for item in data["files"])
    assert data["token_estimate"]["method"] == "heuristic-v1"


def test_tokens_output_file(files, tmp_path, capsys):
    old, _ = files
    target = tmp_path / "tokens.json"
    assert main(["tokens", str(old), "--format", "json", "--output", str(target)]) == 0
    assert f"wrote {target}" in capsys.readouterr().err
    assert json.loads(target.read_text(encoding="utf-8"))["files"][0]["path"] == str(old)


def test_tokens_missing_file_is_exit_2(tmp_path, capsys):
    assert main(["tokens", str(tmp_path / "nope.md")]) == 2
    assert "cannot read" in capsys.readouterr().err
