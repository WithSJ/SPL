1 | spl --refine project check | result: check error | empty list literal [] in record constructor: element type ambiguous
2 | spl --refine project check | result: check error | same error at 50:78 (not the [] literal)
3 | spl --refine project check | result: check error | list of tuples not allowed (map toks -> {i64 i64})
4 | spl --refine project check | result: ok | 
5 | spl --refine project build | result: ok | 
6 | ./build/calc.exe --input sample.txt | result: wrong output | extra blank line at end (host adds a newline after text result?)
7 | spl --refine project build | result: ok | 
8 | ./build/calc.exe --input sample.txt | result: ok | matches sample.expected
9 | ./build/calc.exe --input big1.txt / big2.txt | result: ok | big1 0.3s; big2 (25k vars) 15s, too slow
10 | spl --dialect spl23 expand src/main.s23 (inspect Rust) | result: ok | found dict cloned per line in addline (no in-place variant)
11 | spl --refine project check | result: ok | flattened token lists, fold addname directly
12 | spl --refine project build | result: ok |
13 | ./build/calc.exe --input big2.txt | result: ok | 0.2s now
14 | ./build/calc.exe --input sample.txt | result: ok | matches
15 | ./build/calc.exe on 300 random fuzz files vs my Python reference (one batch) | result: ok | all 300 identical
16 | ./build/calc.exe --input empty.txt | result: ok | lines 0 errors 0 vars 0 matches reference
17 | ./build/calc.exe --input long.txt (one 800 KB line) | result: wrong output | timed out >120s: tokenizer state record cloned per char (quadratic)
18 | spl --dialect spl23 expand (inspect Rust) | result: ok | flush helper takes record by reference and clones token list
19 | spl --refine project check | result: ok | tokenizer rewritten: one record update per char, empty tokens filtered with keep
20 | spl --refine project build | result: ok |
21 | ./build/calc.exe --input sample.txt | result: ok | matches sample.expected
22 | ./build/calc.exe --input long.txt | result: ok | 0.33s
23 | ./build/calc.exe on 300 more fuzz files + big1/big2/big3 vs reference (one batch) | result: ok | all identical, each 1 MiB file ~0.1s
