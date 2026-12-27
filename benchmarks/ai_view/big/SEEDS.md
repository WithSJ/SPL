# Round 3 seeds: bugs planted in real example projects

Each case is a copy of an example project with one line changed. Apply the
change to a copy, never to the project itself.

| Case | Project (size) | File | Correct line | Planted line | Symptom |
|---|---|---|---|---|---|
| A_empty_id | capacity-audit (5 modules, about 230 lines) | src/lexeme.s22 | `ident s tok = if and == jt.tag tok 7 and >= jt.count tok 3 ...` | `... >= jt.count tok 2 ...` | trap[index] in `slug_codes`, cause two calls up in `ident`; plus a new test `empty_id` (input `empty_id.json`, expected `fixtures/schema.txt`) |
| B_peak_tie | capacity-audit | src/audit.s22 | `... if > r Tally.best t id Tally.peak t ...` | `... if >= r Tally.best t ...` | wrong output in test meta_tie (ties must keep the first pool) |
| C_tape_end | capacity-audit | src/json_tape.s22 | `more n t = and > Token.tag t 0 < Token.next t n` | `... <= Token.next t n` | trap[index] in `scan`, cause in `more`; 9 of 10 tests fail |
| D_ray_near | raytracer23 (37 dense lines) | src/main.s23 | `near t1 t2 = if >. t1 0.001 t1 if >. t2 0.001 t2 -1.0` | `near t1 t2 = if >. t2 0.001 t2 if >. t1 0.001 t1 -1.0` | slightly wrong image in both tests |
