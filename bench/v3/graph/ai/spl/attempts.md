1 | spl --dialect spl23 expand scratch/t.s23 (micro test of put) | result: check error | "missing expression" at main line (unknown cause yet)
2 | spl check scratch/t2.s23 | result: check error | fold argument order wrong (forgot SEED before EXPR)
3 | spl --refine project check | result: ok | -
4 | spl expand src/main.s23 + tmp/a.s23 (inspect generated Rust) | result: ok | found list copies: put as seed of nested loop.while copies whole list per step -> rewrite dij as flat state machine
5 | spl --refine project check | result: ok | -
6 | spl expand (inspect) | result: ok | no per-step list copies left
7 | spl --refine project build | result: ok | -
8 | ./build/graph.exe --input sample.txt | result: wrong output | host appends a newline after the text result, so an extra empty line at end
9 | spl --refine project build | result: ok | -
10 | ./build/graph.exe --input sample.txt | result: ok | matches sample.expected
11 | ./build/graph.exe --input big1.txt (random 50k/60k/100) | result: ok | matches python reference, 0.28s
12 | ./build/graph.exe --input big2.txt (long path) | result: ok | matches reference, 0.10s
13 | ./build/graph.exe --input big3.txt | result: ok | matches reference, 0.24s
14 | ./build/graph.exe --input e1.txt (N=1, M=0, Q=0) | result: ok | matches reference
15 | ./build/graph.exe --input e2.txt (self-loop only, unreachable) | result: ok | matches reference
note | attempt 1 cause, found later: same mistake as 2 (fold missing SEED). Also unlogged before 4: one expand refused output path "../scratch/main.rs" (not a plain relative path) -> usage error; attempts 4 and 6 each bundled several expand+grep inspections
