1 | rustc -O --edition 2024 -o solution solution.rs | result: ok | compiled cleanly first try
2 | ./solution sample.txt | result: ok | output matches sample.expected byte for byte
