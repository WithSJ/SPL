// Round 3 token counts (o200k_base and cl100k_base via gpt-tokenizer) for the
// AI-written SPL and Rust programs, the SPL docs each SPL author opened, and a
// breakdown of where the SPL source tokens go.
// Setup once:  npm install --prefix /tmp/tok gpt-tokenizer@3
// Run from the repo root:
//   TOKENIZER_DIR=/tmp/tok node bench/tokens_v3.mjs bench/results/round3
import fs from 'fs';
import path from 'path';
const dir = process.env.TOKENIZER_DIR || '/tmp/tok';
const o200 = (await import(path.join(dir, 'node_modules/gpt-tokenizer/esm/encoding/o200k_base.js'))).encode;
const cl100 = (await import(path.join(dir, 'node_modules/gpt-tokenizer/esm/encoding/cl100k_base.js'))).encode;
const out = process.argv[2] || 'bench/results/round3';
const read = (f) => fs.readFileSync(f, 'utf8');
const lines = (f, a, b) => read(f).split('\n').slice(a - 1, b).join('\n');
const S = 'skills/spl-authoring/SKILL.md', SPL = 'SPL.md', SPEC = 'SPEC_SPL23.md';
// docs each SPL author opened (from bench/v3/TASK/ai/spl/context.md)
const DOCS = {
  ledger: [read(S), read(SPL), read(SPEC)],
  calc: [read(S), read(SPL), read(SPEC)],
  graph: [read(S), read(SPL), lines(SPEC, 1, 48), lines(SPEC, 146, 254)],
  life: [read(S), read(SPL), lines(SPEC, 1, 48), lines(SPEC, 185, 240)],
};
const rows = ['task,lang,lines,bytes,o200k,cl100k,docs_o200k'];
const kinds = {};
for (const t of Object.keys(DOCS)) {
  const spl = read(`bench/v3/${t}/ai/spl/src/main.s23`), rs = read(`bench/v3/${t}/ai/rust/solution.rs`);
  const docs = o200(DOCS[t].join('\n')).length;
  const nl = (x) => x.split('\n').filter(l => l.trim()).length;
  rows.push([t, 'SPL', nl(spl), Buffer.byteLength(spl), o200(spl).length, cl100(spl).length, docs].join(','));
  rows.push([t, 'Rust', nl(rs), Buffer.byteLength(rs), o200(rs).length, cl100(rs).length, 0].join(','));
  // where SPL tokens go: classify each whitespace-separated word, count its tokens
  for (const line of spl.split('\n')) {
    if (line.trimStart().startsWith('#')) { kinds.comment = (kinds.comment || 0) + o200(line).length; continue; }
    for (const w of line.split(/\s+/).filter(Boolean)) {
      let k;
      if (/^(text|vec|dict|float|bit|opt|res|try|error|loop)\./.test(w)) k = 'built-in ' + w.split('.')[0] + '.*';
      else if (/^[A-Z]\w*\.\w+/.test(w)) k = 'record access/new (R.f)';
      else if (/^(let|if|and|or|not|fold|map|keep|at|put|len|sum|get|min|max|any|all)$/.test(w)) k = 'core word ' + w;
      else if (/^(it|acc)$/.test(w)) k = 'it/acc';
      else if (/^[-+*\/%<>=!.]+$/.test(w)) k = 'operator';
      else if (/^-?\d/.test(w)) k = 'number';
      else if (/^"/.test(w) || /"$/.test(w)) k = 'text literal';
      else if (/^[\[\]{}]+$/.test(w) || /^[\[{]/.test(w) || /[\]}]$/.test(w)) k = 'brackets and names in them';
      else k = 'user names (functions, params, lets)';
      kinds[k] = (kinds[k] || 0) + o200(' ' + w).length;
    }
  }
}
fs.writeFileSync(path.join(out, 'tokens.csv'), rows.join('\n') + '\n');
const total = Object.values(kinds).reduce((a, b) => a + b, 0);
const br = ['kind,o200k,share'].concat(Object.entries(kinds).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k},${v},${(100 * v / total).toFixed(1)}%`));
fs.writeFileSync(path.join(out, 'spl_token_breakdown.csv'), br.join('\n') + '\n');
console.log(rows.join('\n')); console.log(br.slice(0, 18).join('\n'));
