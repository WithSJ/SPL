# SPLBench-3 task "graph": components, shortest paths, spanning forest

This file is the complete task description given to every AI author.

## Input

A UTF-8 text file of lines separated by `\n` (the last line ends with `\n`).
All numbers are non-negative decimal integers separated by single spaces.

- Line 1: `N M Q` - number of nodes (numbered 0 to N-1), edges and queries.
- The next M lines: `U V W` - an undirected edge between U and V with weight W
  (`1 <= W <= 1000`). Several edges may join the same pair, and `U = V` is allowed.
- The next Q lines: `S T` - a query.

The input is well formed; no validation is needed. `1 <= N <= 50000`,
`M <= 60000`, `Q <= 100`.

## Output

Every line ends with `\n`:

1. `components C largest L` - the number of connected components (a node with
   no edges is a component of its own) and the number of nodes in the largest one.
2. For each query, in input order: `S T D` where D is the length (sum of
   weights) of a shortest path from S to T, `0` if `S = T`, or `-1` if T is
   unreachable from S.
3. `degree X K` - the node X with the most edge ends (an edge adds 1 to the
   degree of U and 1 to the degree of V, so `U = V` adds 2), ties broken by the
   smallest node number; K is its degree.
4. `forest F` - the total weight of a minimum spanning forest (a minimum
   spanning tree of every component).
5. `checksum H` - 32-bit FNV-1a over the UTF-8 bytes of everything printed
   before this line (including the `\n`s): `h = 2166136261`, then for each byte
   `b`: `h = ((h xor b) * 16777619) mod 2^32`.

## Running

The program takes the input file path. The input is at most 1 MiB. The
expected output for `sample.txt` is in `sample.expected`.
