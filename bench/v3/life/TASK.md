# SPLBench-3 task "life": Game of Life on a torus

This file is the complete task description given to every AI author.

## Input

A UTF-8 text file of lines separated by `\n` (the last line ends with `\n`).

- Line 1: `W H STEPS` - grid width and height (`1 <= W, H <= 512`) and number of
  generations to run (`0 <= STEPS <= 1000`).
- The next H lines: exactly W characters each, `#` for a live cell and `.` for
  a dead one. Row 0 is the first of these lines, column 0 the first character.

The input is well formed.

## Rules

The grid wraps around on both axes (a torus): the neighbours of cell (x, y) are
the 8 cells (x+dx mod W, y+dy mod H) for dx, dy in {-1, 0, 1}, not both 0 (on a
small grid the same cell can be counted more than once, as it appears in
several directions). Each generation is computed from the previous one at once:
a live cell with 2 or 3 live neighbours stays alive, a dead cell with exactly 3
live neighbours becomes alive, every other cell is dead.

## Output

Every line ends with `\n`:

1. For every generation G that is a multiple of 10 from 0 to STEPS (G = 0 is
   the input grid): `gen G pop P` with P the number of live cells.
2. `bbox X0 Y0 X1 Y1` - smallest and largest column and row that contain a live
   cell in the final grid (after STEPS generations), or `bbox none` if no cell is alive.
3. `grid G` - 32-bit FNV-1a (see below) over the final grid written as text:
   H lines of W characters (`#`/`.`), each followed by `\n`.
4. `checksum H` - 32-bit FNV-1a over the UTF-8 bytes of everything printed
   before this line (including the `\n`s).

32-bit FNV-1a over bytes: `h = 2166136261`, then for each byte `b`:
`h = ((h xor b) * 16777619) mod 2^32`.

## Running

The program takes the input file path. The input is at most 1 MiB. The
expected output for `sample.txt` is in `sample.expected`.
