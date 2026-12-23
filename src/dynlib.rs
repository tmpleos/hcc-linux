//! Shared libraries that `extern "C"` functions come from: finding them the way `ld` does, and
//! reading which functions (and symbol versions) they define.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// `-L` directories and `-l` names, in command-line order.
#[derive(Default)]
pub struct Search {
    pub dirs: Vec<PathBuf>,
    pub libs: Vec<String>,
}

struct Lib {
    path: PathBuf,
    soname: String,
    /// Each defined function and its default version (`None` in a library without versions).
    funcs: HashMap<String, Option<String>>,
}

/// An imported function: its name, its library (an index into `Imports::needed`) and version.
pub struct Import {
    pub symbol: String,
    pub lib: usize,
    pub version: Option<String>,
}

pub struct Imports {
    /// The `DT_NEEDED` names and the files they were read from.
    pub needed: Vec<String>,
    pub paths: Vec<PathBuf>,
    pub symbols: Vec<Import>,
}

const DIRS: [&str; 6] =
    ["/usr/local/lib", "/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu", "/lib64", "/usr/lib64", "/usr/lib"];

/// The functions generated assembly imports (its `.extern` lines).
pub fn externs(asm: &str) -> Vec<&str> {
    asm.lines().filter_map(|l| l.strip_prefix(".extern ")).collect()
}

/// Find every function in the libraries of `search`, then in libc.
pub fn resolve(symbols: &[&str], search: &Search) -> Result<Imports, String> {
    let mut libs = Vec::new();
    for name in search.libs.iter().map(String::as_str).chain(["c"]) {
        find(name, &search.dirs, &mut libs, 0)?;
    }
    let mut out = Imports { needed: Vec::new(), paths: Vec::new(), symbols: Vec::new() };
    for &symbol in symbols {
        let Some((lib, version)) = libs.iter().enumerate().find_map(|(i, l)| l.funcs.get(symbol).map(|v| (i, v.clone()))) else {
            let names: Vec<&str> = libs.iter().map(|l| l.soname.as_str()).collect();
            return Err(format!("C function '{symbol}' is not in {}; name its library with -l", names.join(", ")));
        };
        out.symbols.push(Import { symbol: symbol.to_string(), lib, version });
    }
    for l in libs {
        out.needed.push(l.soname);
        out.paths.push(l.path);
    }
    Ok(out)
}

/// Add library `name` (`foo` for libfoo.so, `:file` for exactly that file) to `libs`.
fn find(name: &str, dirs: &[PathBuf], libs: &mut Vec<Lib>, depth: usize) -> Result<(), String> {
    let mut files = match name.strip_prefix(':') {
        Some(file) => vec![file.to_string()],
        None => vec![format!("lib{name}.so")],
    };
    if matches!(name, "c" | "m") {
        // Without the C development files only the versioned name exists.
        files.push(format!("lib{name}.so.6"));
    }
    for file in &files {
        for dir in dirs.iter().map(PathBuf::as_path).chain(DIRS.iter().map(Path::new)) {
            let path = dir.join(file);
            if path.is_file() && load(&path, dirs, libs, depth)? {
                return Ok(());
            }
        }
    }
    Err(format!("-l{name}: no x86-64 shared library {}", files[0]))
}

/// Read the library at `path`, or the libraries a linker script there names. False if the file is
/// for another machine.
fn load(path: &Path, dirs: &[PathBuf], libs: &mut Vec<Lib>, depth: usize) -> Result<bool, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if data.starts_with(b"\x7FELF") {
        if data.get(4) != Some(&2) || data.get(16..20) != Some(&[3, 0, 62, 0]) {
            return Ok(false);
        }
        let (soname, funcs) = read_elf(&data).ok_or(format!("{}: malformed shared library", path.display()))?;
        let soname = soname.unwrap_or_else(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned());
        if !libs.iter().any(|l| l.soname == soname) {
            libs.push(Lib { path: path.to_path_buf(), soname, funcs });
        }
        return Ok(true);
    }
    // `GROUP ( /usr/lib/libm.so.6 AS_NEEDED ( ... ) )` or `INPUT(libncursesw.so.6 -ltinfo)`.
    let mut text = String::from_utf8_lossy(&data).into_owned();
    while let Some(a) = text.find("/*") {
        let b = text[a..].find("*/").map_or(text.len(), |b| a + b + 2);
        text.replace_range(a..b, " ");
    }
    if depth > 4 || !(text.contains("GROUP") || text.contains("INPUT")) {
        return Err(format!("{}: neither a shared library nor a linker script", path.display()));
    }
    let mut found = false;
    let mut optional = false;
    for w in text.replace('(', " ( ").replace(')', " ) ").replace(',', " ").split_whitespace() {
        match w {
            "AS_NEEDED" => optional = true,
            ")" => optional = false,
            // A library only needed in some cases adds nothing that must be there.
            _ if optional => {}
            _ if w.starts_with('/') && w.contains(".so") => found |= load(Path::new(w), dirs, libs, depth + 1)?,
            _ if w.starts_with("-l") => {
                find(&w[2..], dirs, libs, depth + 1)?;
                found = true;
            }
            _ if w.contains(".so") => {
                find(&format!(":{w}"), dirs, libs, depth + 1)?;
                found = true;
            }
            _ => {}
        }
    }
    Ok(found)
}

fn num(d: &[u8], at: usize, width: usize) -> Option<usize> {
    let mut b = [0; 8];
    b[..width].copy_from_slice(d.get(at..at.checked_add(width)?)?);
    usize::try_from(u64::from_le_bytes(b)).ok()
}

fn text(d: &[u8], at: usize) -> Option<String> {
    let s = d.get(at..)?;
    Some(String::from_utf8_lossy(&s[..s.iter().position(|&c| c == 0)?]).into_owned())
}

type Funcs = HashMap<String, Option<String>>;

/// `DT_SONAME` and the defined functions, from the section headers.
fn read_elf(d: &[u8]) -> Option<(Option<String>, Funcs)> {
    let (sh, size, count) = (num(d, 40, 8)?, num(d, 58, 2)?, num(d, 60, 2)?);
    // (type, offset, size, link)
    let mut secs = Vec::new();
    for i in 0..count {
        let s = sh.checked_add(i * size)?;
        secs.push((num(d, s + 4, 4)?, num(d, s + 24, 8)?, num(d, s + 32, 8)?, num(d, s + 40, 4)?));
    }
    let section = |kind: usize| secs.iter().find(|s| s.0 == kind).copied();
    let strings = |s: (usize, usize, usize, usize)| secs.get(s.3).map(|t| t.1);

    let mut soname = None;
    if let Some(s) = section(6) {
        let strs = strings(s)?;
        for at in (s.1..s.1.checked_add(s.2)?).step_by(16) {
            match num(d, at, 8)? {
                0 => break,
                14 => soname = Some(text(d, strs.checked_add(num(d, at + 8, 8)?)?)?),
                _ => {}
            }
        }
    }
    // Version definitions: index -> name. The base definition names the library itself.
    let mut versions = HashMap::new();
    if let Some(s) = section(0x6FFF_FFFD) {
        let (strs, mut at) = (strings(s)?, s.1);
        loop {
            if num(d, at + 2, 2)? & 1 == 0 {
                let aux = at.checked_add(num(d, at + 12, 4)?)?;
                versions.insert(num(d, at + 4, 2)?, text(d, strs.checked_add(num(d, aux, 4)?)?)?);
            }
            match num(d, at + 16, 4)? {
                0 => break,
                next => at = at.checked_add(next)?,
            }
        }
    }
    let versym = section(0x6FFF_FFFF).map(|s| s.1);
    let syms = section(11)?;
    let strs = strings(syms)?;
    let mut funcs = HashMap::new();
    for i in 1..syms.2 / 24 {
        let at = syms.1.checked_add(24 * i)?;
        let info = num(d, at + 4, 1)?;
        // Global or weak; a function, an indirect function or untyped; defined here.
        if !matches!(info >> 4, 1 | 2) || !matches!(info & 15, 0 | 2 | 10) || num(d, at + 6, 2)? == 0 {
            continue;
        }
        let v = versym.map_or(Some(1), |s| num(d, s + 2 * i, 2))?;
        // The high bit marks an old version, which only programs linked long ago use.
        if v & 0x8000 != 0 || v == 0 {
            continue;
        }
        funcs.insert(text(d, strs.checked_add(num(d, at, 4)?)?)?, versions.get(&v).cloned());
    }
    Some((soname, funcs))
}
