1 | rustc -O --edition 2024 -o solution solution.rs | result: ok | compiled first try, no warnings
2 | ./solution sample.txt 5 (diff vs sample.expected) | result: ok | output matches byte for byte
