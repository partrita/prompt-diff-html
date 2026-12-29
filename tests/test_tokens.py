from prompt_diff_html.tokens import (
    TOKEN_DISCLAIMER,
    TOKEN_METHOD,
    TOKEN_RULES,
    estimate_tokens,
    text_stats,
    token_estimate_info,
    tokenize,
)


def test_empty_text_is_zero_tokens():
    assert estimate_tokens("") == 0


def test_ascii_word_rule_is_ceil_len_over_four():
    assert estimate_tokens("hi") == 1  # ceil(2/4) = 1
    assert estimate_tokens("hello") == 2  # ceil(5/4) = 2
    assert estimate_tokens("abcdefgh") == 2  # 8/4
    assert estimate_tokens("hello world") == 4


def test_korean_characters_count_three_quarters_each_and_round_half_up():
    assert estimate_tokens("안녕하세요") == 4  # 5 * 0.75 = 3.75 -> 4
    assert estimate_tokens("안녕") == 2  # 1.5 -> 2
    assert estimate_tokens("가") == 1  # 0.75 -> 1


def test_mixed_korean_english_text():
    # 안녕하세요 = 3.75, space = 0, hello = 2 -> 5.75 -> 6
    assert estimate_tokens("안녕하세요 hello") == 6


def test_newlines_count_one_each_and_spaces_count_zero():
    assert estimate_tokens("\n") == 1
    assert estimate_tokens("a\nb") == 3  # 1 + newline + 1
    assert estimate_tokens("    ") == 0


def test_punctuation_runs_count_ceil_len_over_two():
    assert estimate_tokens("->") == 1  # ceil(2/2)
    assert estimate_tokens("...") == 2  # ceil(3/2)
    assert estimate_tokens("!!!!") == 2


def test_other_non_ascii_symbols_count_one_each():
    assert estimate_tokens("😀") == 1
    assert estimate_tokens("😀😀") == 2


def test_tokenize_splits_korean_into_single_characters():
    assert tokenize("가나 ab `code`") == ["가", "나", " ", "ab", " ", "`", "code", "`"]


def test_estimate_is_monotonic_when_text_is_appended():
    base = "You are a helpful assistant."
    assert estimate_tokens(base + " Be brief.") > estimate_tokens(base)


def test_token_estimate_info_is_labelled_heuristic():
    info = token_estimate_info()
    assert info["method"] == TOKEN_METHOD == "heuristic-v1"
    assert info["disclaimer"] == TOKEN_DISCLAIMER
    assert "heuristic" in info["disclaimer"].lower()
    assert info["rules"] == TOKEN_RULES
    assert info["rules"] is not TOKEN_RULES  # a copy, not the shared dict


def test_text_stats_counts_lines_chars_words_tokens():
    stats = text_stats("a.md", "hello world\n안녕 하세요\n")
    assert stats == {"path": "a.md", "lines": 2, "chars": 19, "words": 4, "tokens": estimate_tokens("hello world\n안녕 하세요\n")}
