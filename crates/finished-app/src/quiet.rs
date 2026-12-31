//! Input for a test copy on someone's own Mac, through `quiet.m`: it moves
//! neither the real pointer nor the keyboard focus. CI uses real input.

use std::{
    fs::{File, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

use xa11y::{Error, InputProvider, Key, MouseButton, Point, Result, ScrollDelta};

/// AppKit's event types.
const MOVED: u8 = 5;
const SHIFT: u64 = 1 << 17;
const CONTROL: u64 = 1 << 18;
const OPTION: u64 = 1 << 19;
const COMMAND: u64 = 1 << 20;

pub struct Quiet {
    pipe: Mutex<File>,
    /// The pointer's place and the modifiers held.
    state: Mutex<(Point, u64)>,
}

/// Compile `quiet.m` and make its pipe in `folder`. Returns both paths.
pub fn prepare(folder: &Path) -> std::result::Result<(PathBuf, PathBuf), String> {
    let (source, library, pipe) = (
        folder.join("quiet.m"),
        folder.join("quiet.dylib"),
        folder.join("quiet.pipe"),
    );
    let said = |error: std::io::Error| error.to_string();
    std::fs::write(&source, include_str!("quiet.m")).map_err(said)?;
    let _ = std::fs::remove_file(&pipe);
    for (program, arguments) in [
        (
            "clang",
            vec![
                "-O1",
                "-fobjc-arc",
                "-dynamiclib",
                "-framework",
                "AppKit",
                "-o",
            ],
        ),
        ("mkfifo", vec![]),
    ] {
        let mut command = Command::new(program);
        command.args(arguments);
        if program == "clang" {
            command.arg(&library).arg(&source);
        } else {
            command.arg(&pipe);
        }
        if !command.status().map_err(said)?.success() {
            return Err(format!("{program} failed"));
        }
    }
    Ok((library, pipe))
}

impl Quiet {
    pub fn new(pipe: &Path) -> Result<Self> {
        let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe)
            .map_err(failed)?;
        Ok(Self {
            pipe: Mutex::new(pipe),
            state: Mutex::new((Point::new(0, 0), 0)),
        })
    }

    pub fn quit(&self) -> Result<()> {
        self.send("q")
    }

    fn send(&self, line: &str) -> Result<()> {
        let mut pipe = self.pipe.lock().unwrap();
        writeln!(pipe, "{line}").map_err(failed)?;
        // A frame between two events, as between a person's. The copy has
        // read this one by then.
        std::thread::sleep(std::time::Duration::from_millis(16));
        Ok(())
    }

    fn mouse(&self, kind: u8, at: Point, clicks: u32) -> Result<()> {
        self.state.lock().unwrap().0 = at;
        self.send(&format!("m {kind} {} {} {clicks}", at.x, at.y))
    }

    fn key(&self, key: &Key, down: bool) -> Result<()> {
        let (code, text) = match key {
            Key::Shift => return self.hold(56, SHIFT, down),
            Key::Ctrl => return self.hold(59, CONTROL, down),
            Key::Alt => return self.hold(58, OPTION, down),
            Key::Meta => return self.hold(55, COMMAND, down),
            Key::Char(letter) => (code_of(*letter), *letter),
            Key::Enter => (36, '\r'),
            Key::Escape => (53, '\u{1b}'),
            Key::Backspace => (51, '\u{7f}'),
            Key::Tab => (48, '\t'),
            Key::Space => (49, ' '),
            Key::ArrowUp => (126, '\u{f700}'),
            Key::ArrowDown => (125, '\u{f701}'),
            Key::ArrowLeft => (123, '\u{f702}'),
            Key::ArrowRight => (124, '\u{f703}'),
            other => {
                return Err(Error::Unsupported {
                    feature: format!("{other:?} in a quiet copy"),
                });
            }
        };
        self.type_key(code, text, down)
    }

    fn type_key(&self, code: u16, text: char, down: bool) -> Result<()> {
        let flags = self.state.lock().unwrap().1;
        let hex: String = text
            .to_string()
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.send(&format!("k {} {code} {flags} {hex}", u8::from(down)))
    }

    fn hold(&self, code: u16, flag: u64, down: bool) -> Result<()> {
        let flags = {
            let mut state = self.state.lock().unwrap();
            state.1 = if down {
                state.1 | flag
            } else {
                state.1 & !flag
            };
            state.1
        };
        self.send(&format!("f {code} {flags}"))
    }
}

fn failed(error: std::io::Error) -> Error {
    Error::Unsupported {
        feature: format!("the quiet copy's pipe: {error}"),
    }
}

/// The key code of a character on a US keyboard, or `a`'s.
fn code_of(letter: char) -> u16 {
    const KEYS: &str = "asdfhgzxcv\0bqweryt123465=97-80]ou[ip\0lj'k;\\,/nm.\0 `";
    KEYS.chars()
        .position(|key| key == letter.to_ascii_lowercase())
        .unwrap_or(0) as u16
}

/// AppKit's event types for pressing and releasing `button`.
fn kinds(button: MouseButton) -> Result<(u8, u8)> {
    match button {
        MouseButton::Left => Ok((1, 2)),
        MouseButton::Right => Ok((3, 4)),
        MouseButton::Middle => Err(Error::Unsupported {
            feature: "the middle button in a quiet copy".to_owned(),
        }),
    }
}

impl InputProvider for Quiet {
    fn pointer_move(&self, to: Point) -> Result<()> {
        self.mouse(MOVED, to, 0)
    }

    fn pointer_down(&self, button: MouseButton) -> Result<()> {
        let at = self.state.lock().unwrap().0;
        self.mouse(kinds(button)?.0, at, 1)
    }

    fn pointer_up(&self, button: MouseButton) -> Result<()> {
        let at = self.state.lock().unwrap().0;
        self.mouse(kinds(button)?.1, at, 1)
    }

    fn pointer_click(&self, at: Point, button: MouseButton, count: u32) -> Result<()> {
        let (down, up) = kinds(button)?;
        self.pointer_move(at)?;
        for click in 1..=count {
            self.mouse(down, at, click)?;
            self.mouse(up, at, click)?;
        }
        Ok(())
    }

    fn pointer_scroll(&self, at: Point, delta: ScrollDelta) -> Result<()> {
        self.send(&format!("s {} {} {}", at.x, at.y, -40 * delta.dy))
    }

    fn key_down(&self, key: &Key) -> Result<()> {
        self.key(key, true)
    }

    fn key_up(&self, key: &Key) -> Result<()> {
        self.key(key, false)
    }

    fn type_text(&self, text: &str) -> Result<()> {
        for letter in text.chars() {
            let (code, letter) = match letter {
                '\n' => (36, '\r'),
                letter => (code_of(letter), letter),
            };
            self.type_key(code, letter, true)?;
            self.type_key(code, letter, false)?;
        }
        Ok(())
    }
}
