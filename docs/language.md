# PseudoNext language guide

Start with [a complete Hungarian program](../examples/osszeg.txt) or [an English project with a procedure](../examples/debug_en.txt). Download the raw file to preserve its encoding. The editor normally shows the current routine. **View → Show full file** reveals the declarations and other routines.

## A complete program

This program adds the integers from 1 through the input value. Save the block as Windows-1250 text, keeping the columns aligned with spaces.

```text
Funkció         Azonosító       Típus           Jelleg
________________________________________________________
Határ           N               Egész           I
Számláló        I               Egész           M
Összeg          S               Egész           O

Be: N
S <- 0
for I <- 1, N
  S <- S + I
Ki: S
```

Run the checked-in copy from the repository root.

```sh
cargo run --release --locked -p pszkod -- examples/osszeg.txt 5
```

The result is `15`. The loop includes both endpoints. Try moving `S <- 0` into the loop and predict the result before running it.

## Reading a project

Optional constants and named types precede the variable table. Each routine has its own declarations. The first algorithm is the main program. A file containing only helpers needs a caller to produce output.

| English | Hungarian | Purpose |
| --- | --- | --- |
| Description | Funkció | Human-readable label |
| Identifier | Azonosító | Name used in expressions |
| Type | Típus | Built-in or declared type |
| Nature | Jelleg | Input `I`, output `O`, input/output `I,O` or local workspace `M` |

Use the structure pane to add declarations without counting spaces. In the full file, the header sets the column positions. Longer types need wider columns. The [file example](../examples/files_en.txt) illustrates this.

## Expressions and control flow

- Assign with `<-` and compare with `=`. Use double quotes for strings and single quotes for characters. Comments use `/* ... */`.
- `Integer` / `Egész` is signed 32-bit. `Float` / `Valós` is double precision. Other scalar types include `Logical` / `Logikai`, `Character` / `Karakter` and `String` / `Sztring`.
- Indent the body of a loop or branch. Align `else` with its `if`. A `while` loop checks before each iteration. A `do` block runs once before its trailing `while` test.
- Both operands of logical expressions are evaluated. Put a division or an array access inside a separate guarded block when the operation might be invalid.
- Use `Read:` and `Write:` in English or `Be:` and `Ki:` in Hungarian. The [English](../examples/structures_en.txt) and [Hungarian](../examples/structures_hu.txt) scoreboards use the same loop and branch keywords.

## Arrays and records

The [inventory](../examples/stock_en.txt) defines a record, then uses it as the element type of an array.

```text
Constant
COUNT = 2

Type
ITEM Record
  NAME String
  QTY Integer
  PRICE Integer
INVENTORY One dimensional ITEM array[COUNT]
```

The variable table declares `LIST` as `INVENTORY`. Its elements are `LIST[1]` and `LIST[2]`. Access a field with `LIST[1].PRICE`. A two-dimensional array uses a comma between indices, as in `P[2,3]`.

## Procedures and functions

In [debug_en.txt](../examples/debug_en.txt), the caller passes `SCORE` to `BONUS`. The parameter `N` is marked `I,O`, so the procedure can change the caller’s variable. The local `DELTA` belongs to that invocation.

```text
BONUS(N)
DELTA <- 5
N <- N + DELTA
```

An input parameter marked `I` receives a value. In [target practice](../examples/parameters_en.txt), assigning zero to the local parameter leaves the original point value unchanged. An output parameter marked `O` returns a value to the caller. Functions use `return`, as in `return P.QTY * P.PRICE`.

## Sets

```text
ZONES <- ['A'..'C']
VALUES <- [1..5, 10]
if (Z IN ZONES) AND (P IN VALUES)
  T <- T + P
  M <- '+'
else
  M <- '-'
```

Run [parameters_en.txt](../examples/parameters_en.txt) with `5` and then `6`. The first shot lands in zone B. Five belongs to the allowed set and brings the total to 15. Six is outside it, leaving the total at 10. The next shot lands in zone X and scores nothing in either run.

## Files, the screen and input

[Files](../examples/files_en.txt) computes `ROUND(SQRT(A*A + B*B))` for sides 3 and 4, then writes and reads both text and typed data. `OPEN` selects input (`"I"`) or output (`"O"`). `CLOSE` finishes the operation. CLI files live in memory by default. Pass `--data-dir DIR` to use a dedicated directory.

[Keyboard practice](../examples/screen_en.txt) draws on the 40 × 80 display. It uses `PRINTXY` for positioned text, `READCHAR` for a character and `READKEY` for a key plus a flag indicating a special key.

For more examples, press **F1** in the editor. See [compatibility notes](compatibility.md) for known limits.
