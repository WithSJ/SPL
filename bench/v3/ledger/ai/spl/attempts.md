1 | spl --refine project check | result: ok | type check passed first try
2 | spl --refine project build | result: ok | built
3 | ./build/ledger.exe --input sample.txt -- 5 | result: wrong output | host adds a newline after printed text, so final \n doubled
4 | spl --refine project build | result: ok | rebuilt
5 | ./build/ledger.exe --input sample.txt -- 5 | result: ok | matches sample.expected
6 | ./build/ledger.exe --input big.txt (1 MiB generated, N=250) | result: ok | 0.04 s; matched a quick Python cross-check
7 | ./build/ledger.exe --input big.txt -- 1 | result: ok | N=1 edge case, 0.04 s
