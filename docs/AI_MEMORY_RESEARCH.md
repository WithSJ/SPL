# AI memory for SPL: research, design and verdict (Dec 27, 2026)

Question from the project owner: today's data structures (lists, tuples,
queues, stacks) were shaped by human knowledge. Can SPL get a second memory
system, beside the current one, that an AI can use to write programs and can
read directly, so that the loop "AI writes program, program runs, memory is
extracted, extracted data goes back to the AI" has fewer layers?

This document is research and design only. Nothing in the compiler or the
existing value and memory model changes. Section 7 proposes a first prototype
that would need the owner's go-ahead.

## 1. Short answer

- **The core goal is sound and worth building:** an AI that writes a program
  should be able to see that program's state in a form made for it, without
  writing print statements, parsing logs or driving a human debugger.
- **One part of the premise is not right:** lists, stacks, queues and maps
  are not mainly human conveniences. They exist because of machine costs
  (contiguous memory, O(1) push and pop, hashing). The machine still runs the
  program, so an AI gains nothing from different *storage* structures. What it
  lacks is a different *view* of the same memory: schema, meaning, size,
  origin and a token budget. So the design keeps every data structure and adds
  a self-describing view layer.
- **"Direct read" has a hard floor:** a language model cannot read RAM. Every
  byte it sees becomes tokens in its context, and long contexts make models
  less reliable (section 2.4). The layers that can be removed are the human
  ones (print debugging, GUIs, ad-hoc dump scripts). The token step stays, so
  the real design problem is choosing *which* state to show and *how compactly*.
- **What is new for SPL:** SPL programs are pure, immutable and deterministic
  (same input, same output, same trap). That makes "time travel" free: the AI
  can ask for the value of any expression at any call, and the runtime answers
  by replaying the run, without keeping memory around or attaching a debugger.
  Python, JavaScript and C need tools like rr for this; SPL gets it from its
  own rules.

## 2. Prior work (what exists and what it teaches)

### 2.1 Giving coding agents runtime state

- **Debuggers for agents help.** Microsoft's debug-gym gives agents `pdb`,
  breakpoints and variable printing; agents with debugging tools did better on
  SWE-bench Lite than without, though still rarely above half of issues
  ([Microsoft Research blog](https://www.microsoft.com/en-us/research/blog/debug-gym-an-environment-for-ai-coding-tools-to-learn-how-to-debug-code-like-programmers/),
  [paper](https://arxiv.org/pdf/2503.21557)).
- **Interactive inspection beats simulation.** InspectCoder lets the model set
  breakpoints, read values and test changes in a live session. Resolve rate
  rose from 64.6% to 67.9% on BigCodeBench-R and from 8.0% to 12.6% on
  LiveCodeBench-R, at 1.7x to 2.1x more fixes per hour. Removing breakpoint
  inspection hurt most; a middleware layer that filters verbose output was
  essential ([arXiv 2510.18327](https://arxiv.org/pdf/2510.18327)).
- **Dumping full traces does not reliably help.** Adding execution traces to
  repair prompts helped in only 2 of 6 model and dataset pairs; long traces
  went with failed fixes; LLM-condensed traces were the most consistent form
  ([arXiv 2505.04441](https://arxiv.org/html/2505.04441v1)).
- **One focused trace beats all traces.** Annotating a failing program with
  runtime values at the failure helped on BigCodeBench (22.4% to about 27%)
  but not on algorithmic tasks; showing one failing test's values was at least
  as good as showing all, and cheaper in tokens
  ([arXiv 2611.09212](https://arxiv.org/pdf/2611.09212)).
- **Agent debugger bridges exist.** DebugMCP exposes breakpoints, stepping,
  variable listing and expression evaluation to agents through MCP over the
  Debug Adapter Protocol, for about ten languages including Rust
  ([DebugMCP](https://github.com/microsoft/DebugMCP)).

Lesson: state at the right point, small and targeted, helps. Raw volume
hurts. A query interface beats a dump.

### 2.2 Self-describing and live runtimes

- **Smalltalk and Pharo images:** the whole object memory is live and
  inspectable; every object can describe itself
  ([Pharo](https://en.wikipedia.org/wiki/Pharo)).
- **Common Lisp conditions and restarts:** an error pauses the program with
  its stack intact so a person (or tool) can inspect and choose how to go on
  ([CL Cookbook](https://lispcookbook.github.io/cl-cookbook/error_handling.html)).
- **Erlang observer and `sys:get_state`:** read any process's state in a
  running system ([observer](https://www.erlang.org/doc/apps/observer/observer_ug),
  [sys](https://www.erlang.org/doc/apps/stdlib/sys.md)).
- **Clojure `datafy` and `nav`:** any value turns into plain data for tools,
  and `nav` expands one part lazily on request, so a browser walks large or
  linked data step by step ([datafy and nav](https://corfield.org/blog/2018/12/03/datafy-nav/)).
- **Record and replay:** rr records a run once and replays it exactly for
  debugging ([rr](https://en.wikipedia.org/wiki/Rr_(debugging)),
  [paper](https://arxiv.org/pdf/1705.05937.pdf)).
- **Content addressing:** Unison names every definition by a hash of its
  content ([Unison hashes](https://unison-lang.org/docs/language-reference/hashes)).

Lesson: all the pieces exist, but each is built for a human at a screen, and
none sets a token budget or a schema-first text form for a model.

### 2.3 Token-cheap data for models

- TOON and TRON compared with JSON on tool-calling benchmarks: TOON saved 2%
  to 18% of tokens but lost up to about 9 points of accuracy; TRON saved up to
  27% with smaller losses. The model and format pairing matters as much as the
  format ([arXiv 2605.29676](https://arxiv.org/html/2605.29676)).

Lesson: do not invent a clever dense syntax. Use a plain, regular form a model
already reads well, and save tokens by showing less (summaries, samples,
drill-down handles), not by encoding more tightly.

### 2.4 Why "show everything" fails

- Chroma tested 18 models: reliability falls as input grows, even on simple
  tasks; distractors hurt more at length; focused prompts of about 300 tokens
  beat full prompts of about 113k tokens on LongMemEval
  ([Context Rot](https://www.trychroma.com/research/context-rot)).
- Agent memory systems such as MemGPT/Letta keep a small always-loaded core
  and page the rest in on demand ([Letta](https://docs.letta.com/guides/agents/architectures/memgpt)).

### 2.5 AI-native languages

- Jac adds typed model calls and graph-shaped workflows to a Python superset;
  coding agents used about half the tokens to build agentic apps
  ([arXiv 2611.21298](https://arxiv.org/html/2611.21298)). Its focus is
  calling models from programs, not letting a model read program state.
- No language found treats "a model reads this program's runtime state" as a
  first-class, budgeted feature. That is the gap SPL can fill.

## 3. How SPL works today (what the design builds on)

- SPL compiles to safe Rust. Values are immutable; updates make new values
  (with copy elision when the old value is dead). No garbage collector, no
  `unsafe`.
- A program is a batch: confined input file or arguments in, one output out.
  The `rand` package is a seeded generator, so runs are deterministic.
- A runtime failure prints only `trap[kind] at line:col`
  (`src/runtime.rs`, `start`). The AI gets a position but no values.
- Records are named and typed (`record V x f64 y f64 z f64`), lists know their
  length, dictionaries are typed. So every value already has a schema the
  compiler knows; it is just not emitted.
- Project manifests already carry exact-output tests, and SPM already uses
  hierarchical, token-cheap docs (index, library, module). The AI memory
  design follows the same rule.

These facts make the design cheap: the compiler has all type information, and
determinism means state can be recomputed instead of stored.

## 4. Design: SPL AI memory

Name: **AI memory** (`spl mem` commands). Five parts, each usable alone, all
off by default. The normal build, output and speed do not change.

### 4.1 Schema map (`spl map`)

The compiler writes a compact map of the program: functions with parameter
names and types, records with fields, `#:` doc lines, source positions. Same
idea as the SPM index and aider's repo map. An AI reads this once instead of
the source to know what state exists.

```text
map raytracer23 7fns 1rec
rec V x:f64 y:f64 z:f64
fn dot a:V b:V -> f64 @3
fn unit a:V -> V @4
fn main w:i64 h:i64 -> text @21
```

### 4.2 Trap card

With the AI view enabled, a trap prints the call chain with argument values,
cut to a token budget (default about 300 tokens), instead of only a position.

```text
trap[index] at 14:9 in px
chain main w=320 h=240 > row y=17 > px img=[i64 n=76800: 0 0 0 .. 255 255] i=76800
```

This is the "one focused trace at the failure" that section 2.1 found useful,
produced by the runtime instead of by the model.

### 4.3 Budgeted views (one format for all state)

Every value prints by one rule set, shape first:

| Value | View |
|---|---|
| scalar | `17`, `0.25`, `true` |
| text | quoted, escaped, long text cut: `"GET /a.." n=4120` |
| list | `[T n=N: first 3 .. last 2]`, plus `min max` for numbers |
| record | `V{x=1.0 y=0.0 z=2.5}` |
| dict | `{text->i64 n=N: "a"=1 "b"=2 ..}` |
| nested | depth cut with a handle: `[[i64] n=240: <@1> ..]` |

Handles are paths (`@px.img[1200..1210]`, `@row.y`). Asking for a handle
expands only that part, like Clojure's `nav`. Texts are always quoted, so a
value can never read as an instruction (section 6).

### 4.4 Named memory (probes)

A new form, for example `mem NAME VALUE BODY`, works exactly like `let` but
also names the value for the view. Nothing is recorded unless a run asks for
that name. This is the "named, typed, queryable memory region" the AI can
plan around while writing code: it decides up front which values it will want
to see.

### 4.5 Query by replay (`spl mem ask`)

Because runs are deterministic, the runtime never needs to keep history. A
question re-runs the program with the same input and stops at the point asked:

```text
spl mem ask build/app.exe --arg 320 --arg 240 --at px#76801 --show img,i
spl mem ask build/app.exe input.txt --probe total --every 1000
```

Cost is one extra run per question, and zero memory or speed cost on normal
runs. Later an MCP server can wrap `spl map` and `spl mem ask` so an agent
calls them as tools, the way DebugMCP wraps debuggers, but without a debugger.

### 4.6 What is deliberately left out

- **No new storage data structures.** They would split the language, double
  the docs and give the machine nothing.
- **No full memory dumps.** Section 2.4 shows they hurt.
- **No live socket or always-on server in programs.** SPL programs are short
  batch runs; replay covers them. A live protocol is only worth it if SPL gets
  long-running programs, and then it needs its own security design.
- **No model calls inside the runtime.** The program stays an ordinary
  program; the AI stays outside and asks.

## 5. Verdict

| Part of the idea | Verdict |
|---|---|
| AI reads program state without human layers | Sound, build it |
| New data structures made for AI | Not useful; keep current ones, add views |
| Memory readable by compiler and AI alike | Sound; the compiler already knows all types |
| AI reads memory "directly" | Only through tokens; budgets are the real work |
| Programs fully integrated with AI | Partly: a query interface yes, built-in model calls no |
| Something nobody has done | Budgeted, schema-first views plus free replay in the language itself is rare; each piece alone exists |

Worth building: yes, in small steps, measured. The evidence says targeted
state helps repair and wasted tokens hurt, so every step must be measured on
real AI tasks, not assumed to help.

## 6. Risks

- **Private data:** views show real program data (files, user input). Views
  stay local, off by default, and never sent anywhere by the runtime. Record
  fields can be marked `secret` to print as `<secret>`.
- **Prompt injection through data:** an input file can contain text that looks
  like instructions. Views always quote and escape text and label it as data.
- **Token cost of big state:** solved only by budgets, summaries and handles.
  The default budget must be small; the AI asks for more.
- **Speed:** zero cost unless enabled. The trap card touches only the error
  path; probes are compiled away when not requested.
- **Complexity:** a separate emit path behind a flag; the current build and
  its exact outputs stay byte-identical. CI checks both.
- **Determinism must stay true:** if SPL later adds clocks, system randomness,
  threads or network input, replay breaks. Such inputs would need to be
  recorded at the boundary, the way rr records system calls.
- **May not help every task:** research shows little gain on algorithmic bugs
  where the logic, not the state, is wrong. Measure before claiming.

## 7. Suggested first prototype (needs go-ahead)

1. **Trap card** behind `spl build --ai-view`: call chain plus budgeted
   argument views on trap. Normal builds unchanged.
2. **`spl map`**: the schema map from 4.1.
3. **Measure:** 20 to 30 SPL programs with seeded bugs (index, overflow,
   wrong branch, wrong field). An AI fixes each with only `trap[kind] at L:C`,
   then with the trap card. Record fix rate, attempts and total tokens.

If the trap card wins clearly, step 2 is `spl mem ask` (replay) and the `mem`
probe form, then an MCP wrapper. If it does not win, stop and keep the cheap
parts (`spl map`).
