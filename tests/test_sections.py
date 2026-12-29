from prompt_diff_html.sections import PREAMBLE_TITLE, split_sections


def test_empty_document_has_no_sections():
    assert split_sections("") == []


def test_preamble_and_headings():
    text = "intro line\n\n# Title\nbody\n## Sub\ndeep\n"
    sections = split_sections(text)
    assert [(s.level, s.title, s.key) for s in sections] == [
        (0, PREAMBLE_TITLE, PREAMBLE_TITLE),
        (1, "Title", "title"),
        (2, "Sub", "sub"),
    ]
    assert sections[0].body == "intro line"
    assert sections[1].body == "# Title\nbody"
    assert sections[2].body == "## Sub\ndeep"
    assert sections[1].line_count == 2
    assert sections[1].display == "# Title"
    assert sections[0].display == PREAMBLE_TITLE


def test_document_starting_with_heading_has_no_preamble():
    sections = split_sections("# Only\nhello\n")
    assert len(sections) == 1
    assert sections[0].title == "Only"


def test_fenced_code_block_headings_are_ignored():
    text = "# Real\n```python\n# not a heading\n## also not\na = 1\n```\n## After\nbody\n"
    sections = split_sections(text)
    assert [s.title for s in sections] == ["Real", "After"]
    assert "# not a heading" in sections[0].body
    assert sections[0].body.endswith("```")


def test_tilde_fence_and_four_backtick_fence_are_ignored():
    text = "# A\n~~~\n# nope\n~~~\n````md\n```\n# nope2\n```\n````\n## B\nok\n"
    sections = split_sections(text)
    assert [s.title for s in sections] == ["A", "B"]


def test_heading_needs_space_and_at_most_six_hashes():
    text = "#hashtag\n####### seven\n## ok\n"
    sections = split_sections(text)
    assert [(s.level, s.title) for s in sections] == [(0, PREAMBLE_TITLE), (2, "ok")]


def test_closing_hashes_are_stripped_from_title():
    sections = split_sections("## Title ##\nbody\n")
    assert sections[0].title == "Title"


def test_duplicate_headings_get_numbered_keys_and_casefold_matching():
    text = "# Notes\none\n## notes\ntwo\n## Notes\nthree\n"
    sections = split_sections(text)
    assert [(s.title, s.key) for s in sections] == [
        ("Notes", "notes"),
        ("notes", "notes#2"),
        ("Notes", "notes#3"),
    ]


def test_crlf_line_endings_are_normalized():
    sections = split_sections("# Title\r\nbody\r\n")
    assert sections[0].body == "# Title\nbody"
    assert "\r" not in sections[0].body


def test_document_of_only_blank_lines_has_no_sections():
    assert split_sections("\n\n   \n") == []


def test_trailing_blank_separator_lines_are_not_part_of_section_body():
    sections = split_sections("# A\nbody\n\n\n## B\nb\n")
    assert sections[0].body == "# A\nbody"
    assert sections[0].line_count == 2
    assert sections[1].body == "## B\nb"
