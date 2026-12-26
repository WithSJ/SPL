## STDLIB profile (optional)
Optional pure SPL20 matching modules: copy needed stdlib20/*.s20 under project root, import alias stdlib20/name.s20. No implicit imports; count library/ref bytes separately from app source.
math.s20: checked_abs i64 -> res i64 (MIN overflow); sign i64 -> i64; clamp value lo hi -> opt i64, reversed None; in_range value lo hi -> bool inclusive; checked_square i64 -> res i64; checked_pow base exp -> res i64, negative Index, 0^0=1, checked overflow; safe_div_default a b fallback -> i64.
seq.s20: checked_sum/product [i64] -> res i64 first overflow L->R, empty identity0/1; min_value/max_value -> opt i64; find_index_i64/text seq target -> opt i64 first exact; count_i64/text seq target -> i64.
strings.s20: is_blank/trim_ascii text (space/tab/LF/CR only, no scalar-split cap), nonempty_lines text -> [text] LF/drop only empty (vector cap); parse_or text fallback -> i64 strict decimal; ends_with text suffix -> bool exact.
See STDLIB.md for detailed interfaces, limitations. No arbitrary file/network/process operations.
