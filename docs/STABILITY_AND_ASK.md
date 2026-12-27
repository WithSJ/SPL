# A stable language, and `spl ask`: plan and design

## 1. Freeze the language

### Why

The worst thing for an AI is code that worked yesterday and fails today. An AI
learns from old examples, so every change to the core makes some of them
wrong.

### What others do

- **Rust editions:** each crate names its edition; the compiler keeps every
  edition working, and crates of different editions work together. Breaking
  changes go only into a new edition, every three years or so.
- **Go 1 promise:** programs written for Go 1 keep building and behaving the
  same; new things come as additions and in the standard library.
- **Python 2 to 3:** one big break that took more than ten years to finish.
  The lesson is to never do that.

### SPL today

SPL already keeps old dialects: `spl0` to `spl23` each still build, and older
entry points keep their exact generated code. SPL23 is the one documented
language. What is missing is a written promise and a check that holds it.

### The plan

1. **SPL 1 = SPL23, frozen.** Its syntax and the meaning of every built-in stay
   as they are. Allowed later: new built-ins under new names, new library
   packages, faster code, clearer messages. Not allowed: changing what an
   existing program means or rejecting a program that was accepted.
2. **Compatibility corpus.** `tests/compat/` holds programs with their exact
   outputs (the benchmark programs, examples and SPL.md snippets). CI fails if
   any of them stops building or changes its output.
3. **New features go to libraries first.** A feature enters the core only when
   a library cannot do it well (as with character literals or tuples in lists).
4. **Deprecation, never removal.** A built-in that should no longer be used
   gets a `spl check` warning naming its replacement; it keeps working.
5. **A next edition only for a real reason,** collected over time in
   `docs/EDITION_NEXT.md`, with an automatic rewrite tool (`spl fix`) before it
   ships.

## 2. `spl ask`

### Why

Reading SPL.md costs about 2,800 tokens. An AI that needs one answer, such as
"how do I count words?", should get a two-line example instead.

### Design

- `spl ask WORDS...` prints at most 3 lines: one example that builds, and the
  built-ins or package functions it uses. Example:

  ```
  $ spl ask count words in text
  dict.len fold text.split t " " dict.empty 1000 dict.set acc it 1
  uses: text.split, fold, dict.set (SPL.md 6, 9)
  ```

- **Offline and built in.** The answers come from a table of recipes compiled
  into `spl`, plus the `spm doc` signatures of installed packages.
- **Matching.** Words of the question are matched against each recipe's words
  and the names of built-ins; the best match wins. With no good match, `spl
  ask` says so and names the SPL.md section to read.
- **Recipes never go stale.** Every recipe is a test: CI builds and runs each
  example, so a recipe that stops working fails the build.
- **Token-cheap.** No prose, no markdown, one example.

### Order of work

1. A first table of about 60 recipes, covering SPL.md sections 4 to 11, with the
   test that builds each one.
2. Matching over recipes and built-in names.
3. Installed SPM packages as a second source.
4. The compatibility corpus and the written promise (part 1), in SPL.md and
   README.
