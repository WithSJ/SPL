# SPLBench-1 task: sales ledger report + grid path

This file is the complete task description. The same text was given to an AI
author for each language (SPL23, Python, Rust).

## Input

A UTF-8 text file. Lines are separated by `\n`. Empty lines are ignored
completely (not counted anywhere). Every other line is a *record*.

A record is **valid** when all of these hold, otherwise it is **invalid**:

- splitting the line on `,` gives exactly 5 fields: `DAY,USER,ITEM,QTY,PRICE`;
- `DAY`, `QTY` and `PRICE` are strict decimal integers (optional leading `-`,
  then one or more ASCII digits, nothing else);
- `1 <= DAY <= 90`, `1 <= QTY <= 50`, `1 <= PRICE <= 100000` (price is in cents);
- `USER` and `ITEM` are not empty.

The value of a valid record is `QTY * PRICE` (cents).

## Output

Print exactly these lines (each ends with `\n`), all numbers in plain decimal:

1. `lines L valid V invalid I` - number of records, valid ones, invalid ones.
2. `revenue R` - sum of the values of all valid records.
3. `users U items K` - number of distinct USER and distinct ITEM strings in valid records.
4. `top users` then 5 lines `NAME REVENUE`: the 5 users with the highest total
   value, highest first; ties broken by name in ascending byte order.
5. `top items` then 5 lines `NAME QTY`: the 5 items with the highest total QTY,
   highest first; ties by name ascending.
6. `best day D REV` - the day with the highest total value (ties: smallest day).
7. `streak S` - the longest run of consecutive days, among days 1 to 90, where
   each day's total value is strictly greater than the previous day's (a day with
   no valid records has total 0). A single day is a run of length 1.
8. `mean M stddev S` - over the values of the valid records as 64-bit floats:
   `mean = sum / V`, `stddev = sqrt(sum((x - mean)^2) / V)` (population),
   both sums taken in input order. Print each as the integer
   `floor(x * 100 + 0.5)`.
9. `path P` - build an N x N grid of costs (N is the program argument, default
   250, at least 1): start with `s = R % 2147483646 + 1` (R from line 2); for
   each cell in row-major order first set `s = s * 48271 % 2147483647`, then the
   cell cost is `s % 9 + 1`. P is the minimum total cost of a path from the
   top-left to the bottom-right cell moving only right or down, counting both
   end cells.
10. `checksum H` - 32-bit FNV-1a over the UTF-8 bytes of everything printed in
    lines 1 to 9 (including their `\n`): `h = 2166136261`, then for each byte
    `b`: `h = ((h xor b) * 16777619) mod 2^32`.

## Running

The program reads the input file path and the optional N. The input file is at
most 1 MiB. Expected output for `sample.txt` with N = 5 is in `sample.expected`.
