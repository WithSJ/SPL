# SPLBench-3 task "calc": a tiny calculator language

This file is the complete task description given to every AI author.

## Input

A UTF-8 text file. Lines are separated by `\n` and numbered from 1 (every line
counts for numbering, including empty ones). A line that is empty, contains only
spaces, or whose first non-space character is `#` is **ignored**. Every other
line is a **statement** and must be one of:

- `let NAME = EXPR` - evaluate EXPR and store it in variable NAME;
- `print EXPR` - evaluate EXPR and print it.

Tokens may be separated by any number of spaces (only the space character) and
spaces between tokens are optional (`print(1+2)*3` is valid). Tokens are:

- integers: one or more ASCII digits (`007` is 7);
- names: a lowercase ASCII letter followed by lowercase letters, digits or `_`;
  `let`, `print`, `min`, `max` and `abs` are keywords and are not variable names;
- symbols: `+ - * / % ( ) , =`.

Any other character makes the statement a syntax error.

Grammar (usual precedence, left associative):

```
expr    := term (("+" | "-") term)*
term    := unary (("*" | "/" | "%") unary)*
unary   := "-" unary | primary
primary := INT | NAME | "min" "(" expr "," expr ")" | "max" "(" expr "," expr ")"
         | "abs" "(" expr ")" | "(" expr ")"
```

A statement that does not match its form exactly (including leftover tokens,
a missing `=`, a keyword used as a name, a wrong number of function arguments)
is a **syntax** error.

## Evaluation

All values are signed 64-bit integers. Operands are evaluated left to right and
both operands are evaluated before an operator is applied; the first error stops
the statement.

- An integer literal that does not fit in i64 is an **overflow** error.
- A name that has no value yet is an **undefined** error.
- `+ - *`, unary `-` and `abs` give an **overflow** error when the result does not fit.
- `/` and `%` with a zero divisor give a **divzero** error; `/` truncates toward
  zero, `%` has the sign of the left operand (so `-7 / 2 = -3`, `-7 % 2 = -1`);
  `/` or `%` overflowing (`MIN / -1`) is an **overflow** error.
- A statement is parsed completely before it is evaluated, so a syntax error is
  reported even if evaluation would also fail.
- On any error a `let` leaves its variable unchanged.

## Output

For each statement, in order: `print` writes the value on its own line; a
statement with an error writes `error L KIND` where L is its line number and
KIND is `syntax`, `undefined`, `overflow` or `divzero`. A successful `let`
writes nothing.

Then two final lines:

- `lines S errors E vars V` - number of statements, statements with an error,
  and number of distinct variables that have a value at the end;
- `checksum H` - 32-bit FNV-1a over the UTF-8 bytes of everything printed
  before this line (including the `\n`s): `h = 2166136261`, then for each byte
  `b`: `h = ((h xor b) * 16777619) mod 2^32`.

Every printed line ends with `\n`.

## Running

The program takes the input file path. The input is at most 1 MiB. The
expected output for `sample.txt` is in `sample.expected`.
