# Weekly AI eval: plan and design

Goal: one number, measured again after every change, that says whether SPL
really lets an AI finish programs with fewer tokens and fewer failed tries
than Python. Round 1 to 3 of the benchmark each measured a few programs once;
this eval measures many tasks, the same way, every week.

## What is measured

For each task and each language (SPL23 and Python 3):

| Measure | How |
| --- | --- |
| Pass on first try | the first program the AI hands in passes the checker on the hidden input |
| Pass within 3 tries | after up to two retries, each given the checker's message |
| Tokens | input and output tokens reported by the model API, for the whole attempt |
| Program tokens | o200k tokens of the final program alone |
| Run time | median of 3 runs of a passing program |

The weekly score per language is the first-try pass rate, the mean tokens per
passed task and the mean program tokens. A change to SPL is judged by how these
move, not by one benchmark.

## What is needed

1. **Tasks:** about 100, in `bench/eval/tasks/NNN-name/`, each with
   - `TASK.md`: the task text only, the same for both languages;
   - `gen.py`: a fixed-seed generator for the hidden input;
   - `oracle.py`: a Python reference answer, used only to check outputs.
   Spread: 30 small (one function, under 20 lines in Python), 50 medium
   (parsing, records, dictionaries, sorting), 20 large (a tokenizer, a graph
   algorithm, a simulation, a report). Inputs up to 1 MiB, so the default
   limits must be enough.
2. **Harness:** `bench/eval/run.py`. For each task and language it asks the
   model with a fixed prompt (task text, plus SKILL.md and SPL.md for SPL),
   takes the program from the answer, builds and runs it with a time limit,
   checks the output against the oracle, retries up to twice with the error,
   and writes one JSON line per attempt.
3. **Report:** `bench/eval/report.py` turns the JSON lines into a short
   Markdown table, saved as `docs/eval/YYYY-MM-DD.md`, with the change from
   the previous week.
4. **Replay mode:** scores stored programs again without the model, so a
   compiler change can be checked for free against last week's programs.
5. **Weekly job:** a scheduled GitHub Actions workflow that runs the harness
   once a week. It needs a model API key stored as a repository secret by the
   owner; without the secret the job only runs replay mode.

## What is not needed

- No new language features for the eval itself.
- No human grading: every task has an exact checker.
- No large models of cost: one model, fixed, named in the report; changing the
  model starts a new series.
- Not every week a full rerun of everything: replay mode covers compiler
  changes between weekly runs.

## Fairness rules

- The same task text, model, temperature and try limit for both languages.
- The SPL prompt adds only the documents an AI would read anyway (SKILL.md and
  SPL.md); their tokens are counted.
- Tasks are written before any SPL change that they motivate, and are never
  edited to suit one language.
- Results are kept, good or bad, in `docs/eval/`.

## Order of work

1. Harness, report and replay mode, with 10 tasks, to get the format right.
2. The other 90 tasks, in batches, each batch checked by running its oracles.
3. The weekly workflow, once the owner adds the API key secret.
