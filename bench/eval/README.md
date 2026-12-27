# AI eval

Design: [docs/EVAL_PLAN.md](../../docs/EVAL_PLAN.md).

```text
python3 bench/eval/run.py --model MODEL           # needs ANTHROPIC_API_KEY
python3 bench/eval/run.py --replay RESULTS_DIR    # stored programs, no model
python3 bench/eval/report.py RESULTS_DIR [PREVIOUS_DIR]
```

Each task in `tasks/NNN-name/` has `TASK.md` (the only text the AI sees, the
same for SPL and Python), `gen.py SIZE SEED` for the hidden input and
`oracle.py INPUT` for the expected output. A run writes `attempts.jsonl` and
the programs in `solutions/LANG/`. Program tokens are o200k when `tiktoken`
and its data are available, else an estimate marked as such.

The weekly job (`.github/workflows/eval.yml`) runs the tasks once the owner
adds the `ANTHROPIC_API_KEY` secret and the `EVAL_MODEL` variable, and puts
the table in the job summary.

Tasks so far: 10 of the planned 100.
