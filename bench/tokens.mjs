// Token counts for SPLBench-1 (o200k_base and cl100k_base BPE, via gpt-tokenizer).
// Claude's own tokenizer is not public; these two OpenAI encodings are a proxy.
// Setup once:  npm install --prefix /tmp/tok gpt-tokenizer@3
// Run from the repo root:  TOKENIZER_DIR=/tmp/tok node bench/tokens.mjs ROUND > bench/results/ROUND/tokens.csv
// round1 lists the docs as they were at commit 231f1e9 (the skill has changed since).
import fs from 'fs';
import path from 'path';
const dir = process.env.TOKENIZER_DIR || '/tmp/tok';
const o200 = (await import(path.join(dir, 'node_modules/gpt-tokenizer/esm/encoding/o200k_base.js'))).encode;
const cl100 = (await import(path.join(dir, 'node_modules/gpt-tokenizer/esm/encoding/cl100k_base.js'))).encode;

const strip = (t, mark) => t.split('\n').filter(l => l.trim() && !l.trimStart().startsWith(mark)).join('\n');
const read = (f) => fs.readFileSync(f, 'utf8');
const ROUND = process.argv[2] || 'round1';
const L = 'bench/ledger/', S = 'skills/spl-authoring/';
const AI = ROUND === 'round1' ? L + 'ai_authored/' : L + ROUND + '/ai_authored/';
// kind: source = the program an AI must write; context = docs an AI must load first.
const SETS = [
  ['task', 'TASK.md (same for all)', 'context', [L + 'TASK.md']],
  ['SPL', 'reference solution', 'source', [L + 'spl/src/main.s23']],
  ['SPL tuned', 'reference solution with tuned grid loop', 'source', [L + 'spl_tuned/src/main.s23']],
  ['SPL (AI)', 'fresh AI author from TASK.md and docs', 'source', [AI + 'spl/src/main.s23']],
  ['Python', 'reference solution', 'source', [L + 'ledger.py']],
  ['Python (AI)', 'fresh AI author from TASK.md', 'source', [AI + 'python/solution.py']],
  ['Rust', 'reference solution', 'source', [L + 'ledger.rs']],
  ['Rust (AI)', 'fresh AI author from TASK.md', 'source', [AI + 'rust/solution.rs']],
  ...(ROUND === 'round1' ? [
  ['SPL docs read by the AI author', 'SKILL.md and 8 references and SPEC_SPL23.md', 'context',
    [S + 'SKILL.md', S + 'references/spl23.md', S + 'references/host-project.md', S + 'references/sequence-control.md',
     S + 'references/text.md', S + 'references/errors.md', S + 'references/float.md', S + 'references/stdlib.md',
     S + 'references/dict22.md', 'SPEC_SPL23.md']],
  ['SPL minimal docs', 'SKILL.md and spl23 dict22 host-project refs', 'context',
    [S + 'SKILL.md', S + 'references/spl23.md', S + 'references/dict22.md', S + 'references/host-project.md']],
  ] : [
  ['SPL docs read by the AI author', 'SKILL.md and SPL.md', 'context', [S + 'SKILL.md', 'SPL.md']],
  ['SPL minimal docs', 'SPL.md alone', 'context', ['SPL.md']],
  ]),
  ['SPL full AI reference', 'docs/SPL_AI_REFERENCE.md', 'context', ['docs/SPL_AI_REFERENCE.md']],
];
console.log('name,note,kind,files,lines,bytes,o200k,cl100k,o200k_no_comments');
for (const [name, note, kind, files] of SETS) {
  const text = files.map(read).join('\n');
  const mark = files[0].endsWith('.rs') ? '//' : '#';
  const lines = text.split('\n').filter(l => l.trim()).length;
  const nc = kind === 'source' ? o200(strip(text, mark)).length : '';
  console.log([name, note, kind, files.length, lines, Buffer.byteLength(text), o200(text).length, cl100(text).length, nc].join(','));
}
