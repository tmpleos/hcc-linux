use std::fmt;

/// A compile error with a source position (1-based line and column).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub col: usize,
    pub msg: String,
}

impl Error {
    pub fn new(line: usize, col: usize, msg: impl Into<String>) -> Self {
        Error { line, col, msg: msg.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: error: {}", self.line, self.col, self.msg)
    }
}

impl std::error::Error for Error {}

/// Every source file (main files, `#include`d files, the prelude) gets its own range of line
/// numbers, so a token's `line` identifies the file too. `SourceMap` turns it back into
/// `file:line` for messages.
#[derive(Default, Debug)]
pub struct SourceMap {
    /// (offset added to the file's own line numbers, number of lines, file name)
    files: Vec<(usize, usize, String)>,
    /// What the lexer has to say that is not an error.
    pub notes: Vec<Error>,
    /// `Program::asm_lines`.
    pub asm_lines: Vec<(usize, String)>,
}

/// Prelude tokens (runtime library code compiled in on demand) live at this line and above.
pub const PRELUDE_LINE: usize = 1 << 40;

impl SourceMap {
    /// Reserve lines for a file of `lines` lines; returns the offset to add to its line numbers.
    pub fn add(&mut self, name: &str, lines: usize) -> usize {
        let off = self.files.last().map_or(0, |(o, n, _)| o + n + 1);
        self.files.push((off, lines, name.to_string()));
        off
    }

    /// What the built-in assembler said about `asm`, as an error at the line of the `asm { }` block
    /// it is about. A mistake anywhere else is hcc's.
    pub fn asm_error(&self, asm: &str, msg: &str) -> Error {
        let place = msg.strip_prefix("asm line ").and_then(|m| m.split_once(": ")).and_then(|(n, what)| {
            let raw = asm.lines().nth(n.parse::<usize>().ok()?.checked_sub(1)?)?.trim();
            let (line, _) = self.asm_lines.iter().find(|(_, l)| l == raw)?;
            // The label of `&Name` in assembly.
            Some(Error::new(*line, 1, format!("asm: {}", what.replace("symbol 'hcf_", "symbol '"))))
        });
        place.unwrap_or_else(|| Error::new(0, 0, format!("internal assembler error: {msg}")))
    }

    /// The file and file-relative line of a global line number.
    pub fn locate(&self, line: usize) -> Option<(&str, usize)> {
        if line >= PRELUDE_LINE {
            return Some(("<prelude>", line - PRELUDE_LINE));
        }
        let (off, _, name) = self.files.iter().rev().find(|(o, _, _)| *o < line)?;
        Some((name, line - off))
    }

    /// `file:line:col: error: msg`, or `fallback: error: msg` when the position is unknown.
    pub fn render(&self, e: &Error, fallback: &str) -> String {
        self.render_as(e, fallback, "error")
    }

    /// Like `render`, with another label than `error` (`note`).
    pub fn render_as(&self, e: &Error, fallback: &str, kind: &str) -> String {
        match self.locate(e.line) {
            Some((name, line)) => format!("{name}:{line}:{}: {kind}: {}", e.col, e.msg),
            None => format!("{fallback}: {kind}: {}", e.msg),
        }
    }
}
