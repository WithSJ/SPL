# attempts
1 | spl --refine project check | result: ok | -
2 | spl --refine project build | result: ok | -
3 | ./build/ledger.exe --input sample.txt -- 5 | result: wrong output | host print appends a newline after the text result, giving an extra trailing blank line (all values were correct)
4 | spl --refine project build | result: ok | -
5 | ./build/ledger.exe --input sample.txt -- 5 | result: ok | output matches sample.expected byte for byte
