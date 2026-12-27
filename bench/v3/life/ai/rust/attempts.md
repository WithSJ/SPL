1 | rustc -O --edition 2024 -o solution solution.rs | result: ok | first build compiled cleanly
2 | ./solution sample.txt (diff vs sample.expected) | result: ok | output matches byte for byte
3 | ./solution /tmp/big_life.txt (512x512, 1000 steps) | result: ok | runs in 1.35 s, no panic
4 | ./solution /tmp/one.txt (1x1 grid, 5 steps) | result: ok | torus self-neighbour edge case handled (single cell dies)
