use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen},
};
use pszkod_core::{
    Terminal,
    screen::{COLS, Cell, ROWS, Screen},
};
use std::{
    cell::RefCell,
    io::{self, IsTerminal, Write},
};

struct Raw;
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}
type Frame = Box<[[Cell; COLS]]>;
#[derive(Default)]
pub struct Native {
    frame: RefCell<Option<Frame>>,
    cursor: std::cell::Cell<(usize, usize)>,
    raw: RefCell<Option<Raw>>,
}
impl Native {
    pub fn open(hu: bool) -> Result<Self, String> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(if hu {
                "Interaktív használathoz terminál szükséges"
            } else {
                "Interactive mode requires a terminal"
            }
            .into());
        }
        Ok(Self::default())
    }
    fn raw(&self) -> io::Result<()> {
        if self.raw.borrow().is_none() && !terminal::is_raw_mode_enabled()? {
            terminal::enable_raw_mode()?;
            self.raw.replace(Some(Raw));
        }
        Ok(())
    }
    fn console(&self) -> io::Result<()> {
        self.raw.take();
        if self.frame.borrow_mut().take().is_some() {
            execute!(
                io::stdout(),
                ResetColor,
                EnableLineWrap,
                LeaveAlternateScreen
            )?;
        }
        Ok(())
    }
    fn paint(&self, rows: &[[Cell; COLS]], cursor: (usize, usize), force: bool) -> io::Result<()> {
        self.raw()?;
        self.cursor.set(cursor);
        let mut frame = self.frame.borrow_mut();
        let mut out = io::stdout().lock();
        let first = frame.is_none();
        let prev =
            frame.get_or_insert_with(|| vec![[Cell::default(); COLS]; ROWS].into_boxed_slice());
        if first {
            queue!(out, EnterAlternateScreen, DisableLineWrap)?;
        }
        let (w, h) = terminal::size()?;
        let mut pen = None;
        queue!(out, SetBackgroundColor(Color::White))?;
        for (i, row) in rows.iter().take(h as usize).enumerate() {
            if !first && !force && prev[i] == *row {
                continue;
            }
            queue!(out, MoveTo(0, i as u16))?;
            for cell in row.iter().take(w as usize) {
                if pen != Some(cell.color) {
                    let color = [
                        Color::Black,
                        Color::DarkBlue,
                        Color::DarkGreen,
                        Color::Rgb {
                            r: 135,
                            g: 206,
                            b: 235,
                        },
                        Color::DarkRed,
                        Color::DarkMagenta,
                        Color::DarkYellow,
                        Color::Grey,
                        Color::DarkGrey,
                        Color::Blue,
                        Color::Green,
                        Color::Cyan,
                        Color::Red,
                        Color::Magenta,
                        Color::Yellow,
                    ][cell.color as usize];
                    queue!(out, SetForegroundColor(color))?;
                    pen = Some(cell.color);
                }
                queue!(out, Print(cell.ch))?;
            }
            prev[i] = *row;
        }
        execute!(
            out,
            MoveTo(
                (cursor.0 as u16 - 1).min(w.saturating_sub(1)),
                (cursor.1 as u16 - 1).min(h.saturating_sub(1))
            )
        )
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        let _ = self.console();
    }
}
impl Terminal for Native {
    fn draw(&self, screen: &Screen) -> io::Result<()> {
        self.paint(&screen.cells, screen.cursor, false)
    }
    fn read_key(&self) -> io::Result<String> {
        self.raw()?;
        loop {
            let evt = event::read()?;
            if let Event::Resize(..) = evt {
                let frame = self.frame.borrow().clone();
                if let Some(frame) = frame {
                    self.paint(&frame, self.cursor.get(), true)?;
                }
                continue;
            }
            let Event::Key(k) = evt else { continue };
            if k.kind == KeyEventKind::Release {
                continue;
            }
            use KeyCode::*;
            let name = match k.code {
                Char('c' | 'C') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                Char(c)
                    if c.is_ascii_alphabetic()
                        && k.modifiers.contains(KeyModifiers::CONTROL)
                        && !k.modifiers.contains(KeyModifiers::ALT) =>
                {
                    return Ok(format!("#{}", c.to_ascii_uppercase() as u8 - 64));
                }
                Char(c) => return Ok(c.to_string()),
                F(n @ 1..=12) => return Ok(format!("F{n}")),
                Esc => "ESC",
                Enter => "ENTER",
                Backspace => "BACKSPACE",
                Tab => "TAB",
                Home => "HOME",
                End => "END",
                Insert => "INSERT",
                Delete => "DELETE",
                Left => "LEFT",
                Right => "RIGHT",
                Up => "UP",
                Down => "DOWN",
                PageUp => "PGUP",
                PageDown => "PGDN",
                _ => continue,
            };
            return Ok(name.into());
        }
    }
    fn read_line(&self) -> io::Result<String> {
        self.console()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }
    fn write(&self, text: &str) -> io::Result<()> {
        self.console()?;
        let mut out = io::stdout().lock();
        out.write_all(text.as_bytes())?;
        out.flush()
    }
}
