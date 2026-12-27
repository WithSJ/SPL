1 | spl --refine project check | result: check error | manifest: 'end' only allowed inside a test block
2 | spl --refine project check | result: ok | -
3 | spl --refine project build | result: ok | -
4 | ./build/ledger.exe --input sample.txt -- 5 | result: ok | output matches sample.expected byte for byte
