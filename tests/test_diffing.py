from prompt_diff_html.diffing import (
    KIND_ADDED,
    KIND_EQUAL,
    KIND_MODIFIED,
    KIND_REMOVED,
    OP_DELETE,
    OP_EQUAL,
    OP_INSERT,
    DiffLine,
    _align_block,
    count_kinds,
    diff_lines,
    inline_diff,
    line_similarity,
)


def kinds(lines):
    return [line.kind for line in lines]


def test_identical_documents_are_all_equal():
    lines = ["a", "b", "c"]
    result = diff_lines(lines, lines)
    assert kinds(result) == [KIND_EQUAL] * 3
    assert result[0] == DiffLine(KIND_EQUAL, 1, 1, "a", "a")
    assert count_kinds(result) == {"equal": 3, "added": 0, "removed": 0, "modified": 0}


def test_pure_insert_and_delete():
    added = diff_lines(["a", "c"], ["a", "b", "c"])
    assert kinds(added) == [KIND_EQUAL, KIND_ADDED, KIND_EQUAL]
    assert added[1].old_no is None and added[1].new_no == 2
    assert added[1].old_text is None and added[1].new_text == "b"

    removed = diff_lines(["a", "b", "c"], ["a", "c"])
    assert kinds(removed) == [KIND_EQUAL, KIND_REMOVED, KIND_EQUAL]
    assert removed[1].old_no == 2 and removed[1].new_no is None
    assert removed[1].old_text == "b" and removed[1].new_text is None


def test_modified_line_pairs_similar_lines():
    result = diff_lines(
        ["hello world", "keep me"],
        ["hello brave world", "keep me"],
    )
    assert kinds(result) == [KIND_MODIFIED, KIND_EQUAL]
    mod = result[0]
    assert (mod.old_no, mod.new_no) == (1, 1)
    assert (mod.old_text, mod.new_text) == ("hello world", "hello brave world")
    assert [(s.op, s.text) for s in mod.inline] == [
        (OP_EQUAL, "hello "),
        (OP_INSERT, "brave "),
        (OP_EQUAL, "world"),
    ]
    assert [(s.op, s.text) for s in mod.old_spans()] == [(OP_EQUAL, "hello world")]
    assert [(s.op, s.text) for s in mod.new_spans()] == [
        (OP_EQUAL, "hello "),
        (OP_INSERT, "brave "),
        (OP_EQUAL, "world"),
    ]


def test_dissimilar_lines_are_removed_and_added_not_modified():
    result = diff_lines(["zzzz"], ["qqqq"])
    assert kinds(result) == [KIND_REMOVED, KIND_ADDED]


def test_korean_inline_diff_is_character_level():
    result = diff_lines(["한국어로 질문하면 친절하게 답하세요."], ["한국어로 질문하면 정중하게 답하세요."])
    assert kinds(result) == [KIND_MODIFIED]
    inline = [(s.op, s.text) for s in result[0].inline]
    assert (OP_DELETE, "친절") in inline
    assert (OP_INSERT, "정중") in inline
    assert "".join(text for op, text in inline if op != OP_DELETE) == "한국어로 질문하면 정중하게 답하세요."
    assert "".join(text for op, text in inline if op != OP_INSERT) == "한국어로 질문하면 친절하게 답하세요."


def test_similar_ascii_word_is_refined_to_characters():
    result = diff_lines(["use the configuration file"], ["use the configurations file"])
    assert kinds(result) == [KIND_MODIFIED]
    assert [(s.op, s.text) for s in result[0].inline] == [
        (OP_EQUAL, "use the configuration"),
        (OP_INSERT, "s"),
        (OP_EQUAL, " file"),
    ]


def test_dissimilar_ascii_word_replacement_is_whole_word():
    result = diff_lines(["be brief now"], ["be thorough now"])
    assert [(s.op, s.text) for s in result[0].inline] == [
        (OP_EQUAL, "be "),
        (OP_DELETE, "brief"),
        (OP_INSERT, "thorough"),
        (OP_EQUAL, " now"),
    ]


def test_whitespace_only_change():
    ops = inline_diff("a  b", "a b")
    assert [(s.op, s.text) for s in ops] == [(OP_EQUAL, "a"), (OP_DELETE, "  "), (OP_INSERT, " "), (OP_EQUAL, "b")]


def test_replace_block_pairs_in_order_and_keeps_unpaired_lines():
    old = ["alpha beta gamma", "totally unrelated zebra", "omega omega omega"]
    new = ["alpha beta gamma!", "omega omega omega?"]
    result = diff_lines(old, new)
    assert kinds(result) == [KIND_MODIFIED, KIND_REMOVED, KIND_MODIFIED]
    assert result[1].old_no == 2
    assert result[1].old_text == "totally unrelated zebra"
    assert (result[2].old_no, result[2].new_no) == (3, 2)
    assert count_kinds(result) == {"equal": 0, "added": 0, "removed": 1, "modified": 2}


def test_align_block_preserves_order_and_never_crosses():
    old = ["aaa bbb ccc", "xxx yyy zzz"]
    new = ["xxx yyy zzz.", "aaa bbb ccc."]
    pairs = _align_block(old, new)
    assert len(pairs) == 1  # crossing pairs are impossible
    assert pairs[0] in [(0, 1), (1, 0)]

    same_order = _align_block(old, ["aaa bbb ccc.", "xxx yyy zzz."])
    assert same_order == [(0, 0), (1, 1)]


def test_align_block_ignores_blank_lines_in_similarity():
    assert line_similarity("", "") == 1.0
    assert line_similarity("", "text") == 0.0
    assert line_similarity("   ", "text") == 0.0
    assert line_similarity("abc", "abc") == 1.0
    assert 0.0 < line_similarity("hello world", "hello brave world") < 1.0


def test_line_numbers_stay_in_sync_after_edits():
    old = ["one", "two", "three"]
    new = ["zero", "one", "two", "three", "four"]
    result = diff_lines(old, new)
    by_kind = {}
    for line in result:
        if line.kind == KIND_EQUAL:
            assert line.old_no is not None and line.new_no is not None
            by_kind.setdefault("equal", []).append((line.old_no, line.new_no))
        if line.kind == KIND_ADDED:
            assert line.old_no is None
        if line.kind == KIND_REMOVED:
            assert line.new_no is None
    assert by_kind["equal"] == [(1, 2), (2, 3), (3, 4)]


def test_empty_old_or_new_line_lists():
    added = diff_lines([], ["a", "b"])
    assert kinds(added) == [KIND_ADDED, KIND_ADDED]
    removed = diff_lines(["a"], [])
    assert kinds(removed) == [KIND_REMOVED]
    assert diff_lines([], []) == []
