1 | spl --refine project check | result: ok | first try
2 | spl --refine project build | result: ok | -
3 | life.exe --input sample.txt | result: wrong output | values right, but stdout print adds a trailing newline after my final \n
4 | spl --refine project build | result: ok | rebuild after dropping last \n
5 | life.exe --input sample.txt | result: ok | matches sample.expected byte for byte
6 | life.exe on 4 edge inputs (1x1, 2x3, 37x23x105, 0 steps) vs Python reference | result: ok | all match
7 | life.exe --input big.txt (512x512, 1000 steps) | result: ok | runs in 5.5 s, borderline for "a few seconds"
8 | spl --refine project check | result: ok | v2: precomputed neighbour index lists instead of / % per cell
9 | spl --refine project build | result: ok | v2
10 | life.exe on sample + 4 edge inputs + big.txt (v2) | result: ok | all match; big 512x512x1000 now 1.6 s, same output as v1
11 | life.exe --input t5.txt (512x300, 20 steps) vs Python reference | result: ok | match
