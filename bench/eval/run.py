#!/usr/bin/env python3
"""Weekly AI eval: an AI writes each task in SPL and in Python, and we count
tokens and whether the first try passed (docs/EVAL_PLAN.md).

  run.py --model MODEL [--tasks GLOB] [--langs spl,python] [--tries 3] [--out DIR]
  run.py --replay DIR      score stored programs again, without the model

The model is reached through the Anthropic Messages API with the key in
ANTHROPIC_API_KEY. Nothing but the Python standard library is needed.
"""
import argparse, glob, json, os, re, shutil, subprocess, sys, tempfile, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SIZE, SEED, TIMEOUT = 2000, 7, 20

def tokens(text):
    """o200k tokens if tiktoken is installed, else an estimate (marked)."""
    try:
        import tiktoken
        return len(tiktoken.get_encoding("o200k_base").encode(text)), True
    except Exception:
        return (len(text) + 3) // 4, False

def spl_binary(given):
    if given: return given
    for p in ["target/x86_64-unknown-linux-gnu/release/spl", "target/release/spl", "target/x86_64-pc-windows-gnu/release/spl.exe"]:
        if os.path.exists(os.path.join(ROOT, p)): return os.path.join(ROOT, p)
    return shutil.which("spl") or "spl"

def task_dirs(pattern):
    return sorted(d for d in glob.glob(os.path.join(HERE, "tasks", pattern)) if os.path.isdir(d))

def hidden(task, work):
    """The hidden input and the oracle's answer for a task."""
    inp = os.path.join(work, "in.txt")
    with open(inp, "w") as f:
        subprocess.run([sys.executable, os.path.join(task, "gen.py"), str(SIZE), str(SEED)], stdout=f, check=True)
    want = subprocess.run([sys.executable, os.path.join(task, "oracle.py"), inp], capture_output=True, text=True, check=True).stdout
    return inp, want

def prompt(task, lang):
    text = open(os.path.join(task, "TASK.md")).read()
    if lang == "spl":
        docs = open(os.path.join(ROOT, "skills/spl-authoring/SKILL.md")).read() + "\n\n" + open(os.path.join(ROOT, "SPL.md")).read()
        how = ("Write the program in SPL23 as one module `module app` with `main args input = ...`; "
               "`input` is the whole input file as text, and the text it returns is printed. "
               "The SPL documentation follows.\n\n" + docs)
    else:
        how = "Write the program in Python 3. It reads the input file named by sys.argv[1] and prints to stdout."
    return (f"{how}\n\n# The task\n\n{text}\n\nReply with the whole program in one fenced code block and nothing else.")

def ask_model(model, messages):
    key = os.environ.get("ANTHROPIC_API_KEY")
    if not key: sys.exit("set ANTHROPIC_API_KEY, or use --replay")
    body = json.dumps({"model": model, "max_tokens": 8192, "temperature": 0, "messages": messages}).encode()
    req = urllib.request.Request("https://api.anthropic.com/v1/messages", body,
        {"x-api-key": key, "anthropic-version": "2023-06-01", "content-type": "application/json"})
    for wait in [0, 5, 20, 60]:
        time.sleep(wait)
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                data = json.load(r)
            text = "".join(b.get("text", "") for b in data.get("content", []))
            u = data.get("usage", {})
            return text, u.get("input_tokens", 0), u.get("output_tokens", 0)
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 529): raise
    raise RuntimeError("the model did not answer")

def code_of(answer):
    m = re.findall(r"```[a-zA-Z0-9]*\n(.*?)```", answer, re.S)
    return (m[-1] if m else answer).strip() + "\n"

def check(lang, program, inp, want, spl, work):
    """Builds and runs `program`; returns (passed, message for a retry)."""
    if lang == "spl":
        src = os.path.join(work, "app.s23")
        open(src, "w").write(program)
        shutil.rmtree(os.path.join(work, "build"), ignore_errors=True)
        b = subprocess.run([spl, "--dialect", "spl23", "compile", "app.s23"], cwd=work, capture_output=True, text=True)
        if b.returncode != 0: return False, "The program does not compile:\n" + b.stderr[-2000:]
        cmd = [os.path.join(work, "build", "app.exe"), "--input", "in.txt"]
    else:
        open(os.path.join(work, "app.py"), "w").write(program)
        cmd = [sys.executable, "app.py", "in.txt"]
    try:
        r = subprocess.run(cmd, cwd=work, capture_output=True, text=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return False, f"The program took longer than {TIMEOUT} s."
    if r.returncode != 0: return False, f"The program failed with exit code {r.returncode}:\n{r.stderr[-2000:]}"
    if r.stdout == want: return True, ""
    got, exp = r.stdout.split("\n"), want.split("\n")
    i = next((i for i in range(max(len(got), len(exp))) if (got[i:i+1] or [None]) != (exp[i:i+1] or [None])), 0)
    return False, (f"The output is wrong. First different line {i+1}: expected {exp[i] if i < len(exp) else '(no line)'!r}, "
                   f"got {got[i] if i < len(got) else '(no line)'!r}.")

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model"); ap.add_argument("--tasks", default="*"); ap.add_argument("--langs", default="spl,python")
    ap.add_argument("--tries", type=int, default=3); ap.add_argument("--out"); ap.add_argument("--replay"); ap.add_argument("--spl")
    a = ap.parse_args()
    if not a.replay and not a.model: sys.exit("give --model, or --replay DIR")
    spl = spl_binary(a.spl)
    out = a.replay or a.out or os.path.join(HERE, "results", time.strftime("%Y-%m-%d"))
    os.makedirs(out, exist_ok=True)
    log = open(os.path.join(out, "replay.jsonl" if a.replay else "attempts.jsonl"), "w")
    meta = {"model": a.model, "replay": bool(a.replay), "date": time.strftime("%Y-%m-%d"), "size": SIZE, "seed": SEED}
    log.write(json.dumps({"meta": meta}) + "\n")
    for task in task_dirs(a.tasks):
        name = os.path.basename(task)
        for lang in a.langs.split(","):
            ext = "s23" if lang == "spl" else "py"
            saved = os.path.join(out, "solutions", lang, f"{name}.{ext}")
            with tempfile.TemporaryDirectory() as work:
                inp, want = hidden(task, work)
                if a.replay:
                    if not os.path.exists(saved): continue
                    program = open(saved).read()
                    ok, why = check(lang, program, inp, want, spl, work)
                    n, exact = tokens(program)
                    log.write(json.dumps({"task": name, "lang": lang, "attempt": 1, "passed": ok, "program_tokens": n, "exact_tokens": exact, "why": why}) + "\n")
                    continue
                messages = [{"role": "user", "content": prompt(task, lang)}]
                for attempt in range(1, a.tries + 1):
                    start = time.time()
                    answer, tin, tout = ask_model(a.model, messages)
                    program = code_of(answer)
                    ok, why = check(lang, program, inp, want, spl, work)
                    n, exact = tokens(program)
                    log.write(json.dumps({"task": name, "lang": lang, "attempt": attempt, "passed": ok, "input_tokens": tin,
                        "output_tokens": tout, "program_tokens": n, "exact_tokens": exact, "seconds": round(time.time() - start, 1), "why": why[:300]}) + "\n")
                    log.flush()
                    os.makedirs(os.path.dirname(saved), exist_ok=True)
                    open(saved, "w").write(program)
                    if ok: break
                    messages += [{"role": "assistant", "content": answer}, {"role": "user", "content": why + "\nReply with the whole fixed program in one fenced code block."}]
            print(f"{name} {lang} done", file=sys.stderr)
    log.close()
    print(out)

if __name__ == "__main__":
    main()
