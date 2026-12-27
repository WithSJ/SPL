# Permissions asked once, and JSON errors: plan and design

## 1. Permissions

### Goal

A program that an AI wrote must not touch any folder, website or program the
user did not allow. SPL asks the user once, remembers the answer, and stops
anything else with a clear error, also when the attempt hides in a library.

### Today

- Ordinary SPL programs (`main`) cannot touch anything but `--input` and
  `--output`, and paths stay inside the project folder.
- Job programs (`init`, `ask`, `reply`; docs/JOBS.md) read, write, run
  programs and use HTTP only through a fixed runtime, and only what the
  operator allows with `--allow read=DIR`, `write=DIR`, `run=PROGRAM`,
  `net=HOST:PORT`. Everything else is refused with status 1.

So the check itself exists and libraries cannot pass it: every effect goes
through the runtime. What is missing is that the program says what it needs,
and that the user is asked once instead of typing flags every time.

### What others do

- **Deno:** no access by default; `--allow-read=DIR` and so on, or a prompt at
  the first use, with the choice kept for that run.
- **Phone apps:** the app declares what it needs; the user is asked once and
  can take it back in settings.
- **WASI:** a program gets only the directories it was handed at start.

### Design

1. **Declared in the project.** `spl.project` lists what the program needs:
   ```
   allow read in
   allow write out
   allow net api.example.com:443
   allow run git
   ```
   Nothing else can ever be granted to it, whatever its code or libraries do.
2. **Asked once.** At the first run, the runtime shows the list in one block
   and asks `Allow? [y/N]`. A yes is saved in `.spl/grants` in the project,
   with a hash of the program and of the list. A later run with the same
   program and list goes ahead without asking.
3. **Asked again when it changes.** A new build of the program, or a longer
   list, asks again. A shorter list does not.
4. **Deny by default.** With no terminal (CI, another AI), nothing is granted
   unless `--allow` flags are given, as today. `--allow` can only narrow the
   declared list, never widen it.
5. **Clear errors.** A refused effect stops the program with
   `denied: read /home/x/secret.txt is outside "in" (allowed: in)`, and with
   `--json`, the same as JSON (part 2).
6. **Taking it back.** `spl grants` lists the grants of a project and
   `spl grants --forget` removes them.

### What is not needed

- No sandbox for the compiler: it never runs program code.
- No per-function permissions inside one program: the program is the unit the
  user understands.

## 2. JSON errors

### Goal

An AI should fix its program from one short line, without reading prose.

### Design

`spl check --json` (and `build`, `test`, `run`) prints one JSON object per
problem, one per line:

```json
{"file":"app.s23","line":3,"col":8,"error":"fold takes 3 operands, got 2","fix":"fold xs 0 + acc it"}
```

- `error` is the short message, `fix` an example of the right form where one
  is known, else absent.
- Copy warnings from `spl check` come as `{"warning":...}` with the same place.
- Traps at run time with `--json` print
  `{"trap":"index","file":"app.s23","line":4,"col":2}`.
- Without `--json` nothing changes, so people keep the readable messages.

### Order of work

1. `--json` for check and build errors, with `fix` for the common mistakes
   (missing operand, empty `[]`, unknown name, wrong type).
2. JSON traps at run time.
3. Permissions declared in `spl.project`, asked once and saved, for job
   programs.
