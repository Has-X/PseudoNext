//! Positioned output is independent of the scrolling input/output stream.
use super::{Pos, Result, Value, character};
use std::borrow::Cow;

pub const ROWS: usize = 40;
pub const COLS: usize = 80;
pub const NORMAL_COLOR: u8 = 0;
pub const INVERSE_COLOR: u8 = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub color: u8,
    pub inverse: bool,
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            color: NORMAL_COLOR,
            inverse: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub column: usize,
    pub message: &'static str,
}

#[derive(Debug, Clone)]
pub struct Screen {
    /// Cells are indexed by zero-based row, then column.
    pub cells: Box<[[Cell; COLS]]>,
    pub color: u8,
    pub inverse: bool,
    /// One-based (column, row), like the arguments to PRINTXY.
    pub cursor: (usize, usize),
    pub warnings: Vec<Warning>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            cells: vec![[Cell::default(); COLS]; ROWS].into_boxed_slice(),
            color: NORMAL_COLOR,
            inverse: false,
            cursor: (1, 1),
            warnings: Vec::new(),
        }
    }
}

impl Screen {
    /// Fixed-width text without style codes. Includes a newline after every row.
    pub fn snapshot(&self) -> String {
        let mut output = String::with_capacity((COLS + 1) * ROWS);
        for row in &self.cells {
            output.extend(row.iter().map(|cell| cell.ch));
            output.push('\n');
        }
        output
    }

    pub(crate) fn apply(&mut self, name: &str, args: &[Value], pos: Pos) -> Result<()> {
        use Value::Int;
        match (name, args) {
            ("CLRSCR" | "KEPTORLES", []) => {
                self.cells.fill([Cell::default(); COLS]);
                self.cursor = (1, 1);
            }
            ("NORMAL" | "NORMALIR", []) => {
                self.color = NORMAL_COLOR;
                self.inverse = false;
            }
            ("INVERSE" | "INVERZIR", []) => {
                self.color = INVERSE_COLOR;
                self.inverse = true;
            }
            ("COLOR" | "KARSZIN", [Int(color)]) => {
                if !(0..=14).contains(color) {
                    return Err(pos.err("Invalid screen color").with(color.to_string()));
                }
                self.color = *color as u8;
                self.inverse = false;
            }
            ("PRINTXY" | "IR" | "KIIRAS", [text, Int(x), Int(y)]) => {
                self.write(text, *x, *y, None, pos)?;
            }
            ("PRINTXYMC" | "KIIRAS", [text, Int(x), Int(y), Int(offset)]) => {
                self.write(text, *x, *y, Some(*offset), pos)?;
            }
            ("COLOR" | "KARSZIN", [_])
            | ("PRINTXY" | "IR" | "KIIRAS", [_, _, _])
            | ("PRINTXYMC" | "KIIRAS", [_, _, _, _]) => {
                return Err(pos.err("Type mismatch").with(name));
            }
            _ => return Err(pos.err("Wrong argument count").with(name)),
        }
        Ok(())
    }

    fn write(&mut self, text: &Value, x: i32, y: i32, offset: Option<i32>, pos: Pos) -> Result<()> {
        let text: Cow<'_, str> = match text {
            Value::Text(s) => Cow::Borrowed(s),
            Value::Char(c) => Cow::Owned(character::decode(*c)),
            _ => return Err(pos.err("Expected string")),
        };
        if !(1..=COLS as i32).contains(&x) || !(1..=ROWS as i32).contains(&y) {
            return Err(pos
                .err("Invalid screen position")
                .with(format!("x={x}, y={y}")));
        }
        let length = text.chars().count();
        let advance = match offset {
            Some(h) if h < 0 || h as usize > length => {
                return Err(pos
                    .err("Invalid screen cursor offset")
                    .with(format!("{h}, 0..{length}")));
            }
            Some(h) => h as usize,
            None => length,
        };
        let (x, y) = (x as usize, y as usize);
        let target = &mut self.cells[y - 1][x - 1..];
        if length > target.len() {
            self.warnings.push(Warning {
                line: pos.0,
                column: pos.1,
                message: "Screen text truncated",
            });
        }
        for (cell, ch) in target.iter_mut().zip(text.chars()) {
            // A control byte occupies one cell and must not break a fixed-width snapshot.
            *cell = Cell {
                ch: if ch.is_control() { '#' } else { ch },
                color: self.color,
                inverse: self.inverse,
            };
        }
        self.cursor = ((x + advance).min(COLS), y);
        Ok(())
    }
}
