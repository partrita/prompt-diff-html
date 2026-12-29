from prompt_diff_html.report import (
    STATUS_ADDED,
    STATUS_MODIFIED,
    STATUS_REMOVED,
    STATUS_UNCHANGED,
    build_report,
    diff_sections,
    token_growth_pct,
)

OLD = "# Title\nintro\n\n## Role\n- stay brief\n\n## Tools\nuse lookup_order\n"

NEW = "# Title\nintro\n\n## Role\n- stay thorough\n- be kind\n\n## Tools\nuse lookup_order\n\n## Output\n- lead with the answer\n"


def test_build_report_counts_and_tokens():
    report = build_report("old.md", OLD, "new.md", NEW)
    assert report.old.path == "old.md"
    assert report.new.path == "new.md"
    assert report.old.lines == 8
    assert report.new.lines == 12
    assert report.added == 4  # "- be kind", "", "## Output", "- lead with the answer"
    assert report.modified == 1
    assert report.removed == 0
    assert report.unchanged == 7
    assert report.added + report.removed + report.modified + report.unchanged == len(report.lines)
    assert report.tokens_delta == report.new.tokens - report.old.tokens
    assert report.tokens_delta > 0
    assert report.fail_on_growth_pct is None
    assert report.growth_exceeded is False


def test_crlf_and_lf_documents_have_identical_reports():
    lf = build_report("a", OLD, "b", NEW)
    crlf = build_report("a", OLD.replace("\n", "\r\n"), "b", NEW.replace("\n", "\r\n"))
    assert lf == crlf


def test_sections_are_classified_and_ordered():
    sections = diff_sections(OLD, NEW)
    assert [s.status for s in sections] == [STATUS_UNCHANGED, STATUS_MODIFIED, STATUS_UNCHANGED, STATUS_ADDED]
    assert [s.heading for s in sections] == ["Title", "Role", "Tools", "Output"]
    role = sections[1]
    assert role.token_delta == role.new_tokens - role.old_tokens
    assert role.lines_added == 1
    assert role.lines_modified == 1
    output = sections[3]
    assert output.old_tokens == 0
    assert output.token_delta == output.new_tokens
    assert output.lines_added == 2


def test_removed_section_is_reported_after_new_sections():
    sections = diff_sections(OLD + "\n## Legacy\nold stuff\n", NEW)
    assert [s.heading for s in sections] == ["Title", "Role", "Tools", "Output", "Legacy"]
    legacy = sections[-1]
    assert legacy.status == STATUS_REMOVED
    assert legacy.new_tokens == 0
    assert legacy.token_delta == -legacy.old_tokens
    assert legacy.lines_removed == 2


def test_heading_rename_is_removed_plus_added():
    sections = diff_sections("## Old Name\nbody\n", "## New Name\nbody\n")
    assert [s.status for s in sections] == [STATUS_ADDED, STATUS_REMOVED]


def test_section_token_sums_track_document_totals():
    # Blank separator lines between sections are not part of any section body, so the
    # section sum is at most a few newline tokens below the whole-document estimate.
    report = build_report("a", OLD, "a", NEW)
    old_sum = sum(s.old_tokens for s in report.sections)
    new_sum = sum(s.new_tokens for s in report.sections)
    assert report.old.tokens - 10 <= old_sum <= report.old.tokens
    assert report.new.tokens - 10 <= new_sum <= report.new.tokens
    assert old_sum > 0 and new_sum > 0


def test_growth_gate_is_strictly_greater_than_limit():
    base = build_report("a", "hello world foo bar", "b", "hello world foo bar baz qux")
    growth = base.growth_pct
    assert growth > 0
    assert build_report("a", "hello world foo bar", "b", "hello world foo bar baz qux", fail_on_growth_pct=growth).growth_exceeded is False
    assert build_report("a", "hello world foo bar", "b", "hello world foo bar baz qux", fail_on_growth_pct=growth - 0.001).growth_exceeded is True
    assert base.fail_on_growth_pct is None


def test_negative_growth_never_exceeds_limit():
    report = build_report("a", "one two three four five six", "b", "one two", fail_on_growth_pct=0)
    assert report.tokens_delta < 0
    assert report.growth_pct < 0
    assert report.growth_exceeded is False


def test_token_growth_pct_edge_cases():
    assert token_growth_pct(0, 0) == 0.0
    assert token_growth_pct(0, 10) == 100.0
    assert token_growth_pct(100, 150) == 50.0
    assert token_growth_pct(100, 50) == -50.0
    assert token_growth_pct(100, 100) == 0.0


def test_identical_documents_report_zero_changes():
    report = build_report("a", OLD, "b", OLD)
    assert report.added == report.removed == report.modified == 0
    assert report.tokens_delta == 0
    assert report.growth_pct == 0.0
    assert all(s.status == STATUS_UNCHANGED for s in report.sections)


def test_empty_old_document():
    report = build_report("empty", "", "new", "# Hello\nworld\n", fail_on_growth_pct=50)
    assert report.old.lines == 0 and report.old.tokens == 0
    assert report.growth_pct == 100.0
    assert report.growth_exceeded is True
    assert report.added == 2
    assert [s.status for s in report.sections] == [STATUS_ADDED]
