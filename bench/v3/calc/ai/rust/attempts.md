1 | rustc -O --edition 2024 -o solution solution.rs | result: ok | first compile succeeded
2 | ./solution sample.txt | result: ok | output matches sample.expected (diff empty)
3 | ./solution /tmp/deep.txt (500000 nested parens) | result: ok | stress test, no stack overflow, 0.06s
4 | ./solution /tmp/big.txt (40000 let lines) | result: ok | stress test for speed, 0.02s
5 | ./solution /tmp/deep.txt | head -3 | result: ok | checked deep-nesting output prints 1
