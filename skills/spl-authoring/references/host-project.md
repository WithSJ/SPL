# Host / project
HOST main = EXPR; main args = EXPR ([text]); main args input = EXPR ([text],text). App [--input PATH] [--output PATH] [-- PAYLOAD...] input required only arity2; output only text, new file exact bytes/no LF; stdout text raw or other Debug/display, append LF. Args<=64, each4096B,total65536B; UTF8 input/output<=1MiB; BOM/NUL data. Exit0, usage/path2, IO/size/existing output3, trap[K] at FILE:LINE:COL exit101.
PATH: plain ASCII [A-Za-z0-9_.-] components, <=512 UTF8B; no empty/dot-leading/trailing, spaces, traversal, absolute/drive/UNC, colon/ADS/device/reparse/symlink/junction. Existing parents; regular input; output create_new, never overwrite; failed write may leave new partial file. Trusted cwd/toolchain/PATH; not hostile concurrent sandbox, hardlinks not universally prevented. Windows serialized command line <=32767 UTF16 units incl NUL (exe+quotes/escape); distinct logical byte bounds.
PROJECT spl --refine project check|deps|build|test [MANIFEST.project], default spl.project. CWD root even if manifest nested. <=64KiB UTF8 optional BOM, blank/full-line # comments. Plain slash paths, fixtures outside build/, output build/NAME.exe (Linux ELF). Copyable example from project root:
# src/main.s20
module app
import h src/helper.s20
main = h.double 21

# src/helper.s20
module helper
export double i64 -> i64
double n = * n 2

# spl.project (fixtures/expected.txt contains 42 LF)
spl-project 1
dialect spl20
entry src/main.s20
output build/app.exe
test rooted
stdout fixtures/expected.txt
end
Case directives input fixtures/data.txt optional; arg PAYLOAD repeat literal remainder (arg alone empty); stderr fixtures/err.txt optional empty; exit 0 optional. <=32 cases; exact bytes+exit, stdout<=1MiB+LF, stderr<=1MiB, expected fixtures total16MiB, timeout30s per child. Build refuses existing EXE; test temp EXE runs/cleans, no shell/network. deps graph only, check/expand library without main; compile root main. Import paths root-relative include src/helper.s20.
Run from root: spl --refine --dialect spl20 check src/main.s20; spl --refine project check/deps/test/build; ./build/app.exe prints 42. A nested manifest under manifests/ still uses root-relative paths; do not invoke from src unless intentionally separate standalone root.
