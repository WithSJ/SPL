# Service Log Quality Toolkit

An offline SPL22 command-line tool that summarizes, filters and validates service logs.
See `APPLICATION_SPEC.md` for the full contract.

## Input

UTF-8 rows with no header and four TAB-separated fields:

    service<TAB>severity<TAB>latency_ms<TAB>message

Rows end in LF or CRLF. Invalid rows are counted and reported, never fatal. A row is
labelled with the first rule it fails: `fields`, `service`, `severity`, then `latency`.

## Build and test

Run from the project root:

    spl --refine project check
    spl --refine project test
    spl --refine project test tests/crlf.project
    spl --refine project build

CRLF has its own manifest because `tests/crlf.s22` builds the CR bytes from escapes,
so tools that rewrite line endings cannot weaken the test.

## Use

The input path must be relative to the current directory.

    build/logquality.exe --input logs.tsv -- summary 500
    build/logquality.exe --input logs.tsv -- filter ERROR "*" 1000
    build/logquality.exe --input logs.tsv -- validate

| Mode | Result |
| --- | --- |
| `summary [threshold]` | Totals, latency metrics and per-service counts. `slow` counts latencies at or above the threshold (default 1000). |
| `filter SEVERITY SERVICE [minimum]` | Matching valid rows, unchanged apart from LF line endings. `*` matches anything. |
| `validate` | Row counts, then the line number and reason for each invalid row. |

With no arguments the tool runs `summary`. Rejected arguments print a usage line and exit 0.
That includes a service selector that could never be valid (blank or over 64 characters).

## Modules

| File | Role |
| --- | --- |
| `src/main.s22` | Argument checks and dispatch |
| `src/rules.s22` | Service, severity and number rules shared by rows and arguments |
| `src/log_entry.s22` | TSV text to typed `Entry` records |
| `src/summary.s22`, `src/filter.s22`, `src/validate.s22` | One report each |
| `src/report.s22` | `name=value` line formatting |

## Limits

- `summary` lists the first 64 services and `validate` the first 100 invalid rows. Each
  report ends with a flag saying whether anything was left out.
- If the latency sum exceeds i64, the sum and mean read `overflow`; other metrics still work.
- The host limits input and output to 1 MiB. More than 65,536 rows, or that many fields in
  one row, stops the program with an SPL trap (exit 101).

## Dictionary implementation

This optional SPL22 example uses a bounded insertion-ordered dictionary for service counts. The verified SPL20 fixed-table example remains in log-quality. Input/output contract and tests are the same. Read SPEC_SPL22.md in the release for exact dictionary semantics and limitations.
