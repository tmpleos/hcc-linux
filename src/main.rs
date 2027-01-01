use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const USAGE: &str = "usage:
  hcc build <file.HC> [-o out]   compile to a native Linux executable
  hcc run <file.HC>...           compile and run
  hcc build --shared <file.HC>... [-o out.so]
                                 compile to a shared library, with a C header beside it
  hcc asm <file.HC>...           print the generated assembly
  hcc vm <file.HC>... [-o out.hcb]
                                 compile to text bytecode
  hcc vmrun <file.HC>...         run in a sandbox: no files, processes, network or assembly
                                 (or one .hcb file made by `hcc vm`)
several files form one program (later files see earlier ones)
-i <header.HH> (repeatable) includes a header first, as if the file began with #include
-l<name> (repeatable) links the C library lib<name>.so, for extern \"C\" functions; -L<dir> adds a
directory to look in. libc is always searched
add --as to build/run to use binutils (`as` + `ld`) instead of the built-in assembler and ELF writer";

fn main() -> ExitCode {
    // The parser and the code generators call themselves for nested code. The system only provides
    // the part of the stack that is used.
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(real_main);
    let result = run.map_err(|e| e.to_string()).and_then(|t| t.join().unwrap_or_else(|_| Err("hcc: internal error".into())));
    match result {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::from(1)
        }
    }
}

fn real_main() -> Result<ExitCode, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (cmd, rest) = args.split_first().ok_or(USAGE)?;
    let mut files: Vec<&str> = Vec::new();
    let mut out: Option<&str> = None;
    let mut use_as = false;
    let mut shared = false;
    let mut pre: Vec<&str> = Vec::new();
    let mut search = hcc::dynlib::Search::default();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if a == "--as" {
            use_as = true;
        } else if a == "--shared" {
            shared = true;
        } else if a == "-i" {
            pre.push(it.next().ok_or("-i needs an argument")?);
        } else if a == "-o" {
            out = Some(it.next().ok_or("-o needs an argument")?);
        } else if let Some(v) = a.strip_prefix("-L") {
            let dir = if v.is_empty() { it.next().ok_or("-L needs an argument")? } else { v };
            search.dirs.push(PathBuf::from(dir));
        } else if let Some(v) = a.strip_prefix("-l") {
            let name = if v.is_empty() { it.next().ok_or("-l needs an argument")? } else { v };
            search.libs.push(name.to_string());
        } else {
            files.push(a);
        }
    }
    let file = *files.first().ok_or(USAGE)?;
    if files.len() > 1 && cmd == "build" && out.is_none() {
        return Err("several input files need -o".into());
    }
    // `-i` headers become `#include` lines of a first pseudo-file; then the files in order, as one
    // translation unit. Each keeps its own line numbers in error messages.
    let mut header = Vec::new();
    for h in &pre {
        let p = Path::new(h).canonicalize().map_err(|e| format!("{h}: {e}"))?;
        header.extend(format!("#include \"{}\"\n", p.display()).bytes());
    }
    let mut srcs: Vec<(&str, Vec<u8>)> = vec![("<-i>", header)];
    for f in &files {
        srcs.push((f, fs::read(f).map_err(|e| format!("{f}: {e}"))?));
    }
    let srcs: Vec<(&str, &[u8])> = srcs.iter().map(|(n, b)| (*n, &b[..])).collect();
    let base = Path::new(file).parent().map(|p| p.to_path_buf());
    let mut map = hcc::error::SourceMap::default();
    if shared {
        if cmd != "build" || use_as {
            return Err("--shared goes with `build`, without --as".into());
        }
        let out = out.map(PathBuf::from).unwrap_or_else(|| Path::new(file).with_extension("so"));
        let soname = out.file_name().and_then(|n| n.to_str()).ok_or("bad output name")?;
        let lib = hcc::compile_files_to_so(&srcs, base.as_deref(), soname, &search, &mut map).map_err(|e| map.render(&e, file))?;
        for n in &lib.notes {
            eprintln!("{}", map.render_as(n, file, "note"));
        }
        // Never replace a header someone wrote.
        let h = out.with_extension("h");
        if h == out || fs::read(&h).is_ok_and(|old| !old.starts_with(hcc::HEADER_MARK.as_bytes())) {
            return Err(format!("{}: exists and was not written by hcc; choose another -o", h.display()));
        }
        fs::write(&h, lib.header).map_err(|e| format!("{}: {e}", h.display()))?;
        fs::write(&out, lib.so).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok(ExitCode::SUCCESS);
    }
    if cmd == "vm" || cmd == "vmrun" {
        if use_as {
            return Err(format!("`{cmd}` does not go with --as"));
        }
        let code = match srcs[..] {
            [_, (_, src)] if cmd == "vmrun" && src.starts_with(b"hcb ") => String::from_utf8_lossy(src).into_owned(),
            _ => hcc::compile_files_to_bytecode(&srcs, base.as_deref(), &mut map).map_err(|e| map.render(&e, file))?,
        };
        for n in &map.notes {
            eprintln!("{}", map.render_as(n, file, "note"));
        }
        if cmd == "vmrun" {
            return hcc::vm::run(&code, &mut std::io::stdout().lock()).map(ExitCode::from);
        }
        let out = out.map(PathBuf::from).unwrap_or_else(|| Path::new(file).with_extension("hcb"));
        fs::write(&out, code).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok(ExitCode::SUCCESS);
    }
    let (asm, notes) = hcc::compile_files_to_asm(&srcs, base.as_deref(), &mut map).map_err(|e| map.render(&e, file))?;
    for n in &notes {
        eprintln!("{}", map.render_as(n, file, "note"));
    }

    match cmd.as_str() {
        "asm" => {
            print!("{asm}");
            Ok(ExitCode::SUCCESS)
        }
        "build" => {
            let default = Path::new(file).with_extension("");
            let out = out.map(PathBuf::from).unwrap_or(default);
            emit(&asm, use_as, &search, &out, &map, file)?;
            Ok(ExitCode::SUCCESS)
        }
        "run" => {
            let dir = env::temp_dir().join(format!("hcc-{}", std::process::id()));
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let exe = dir.join("a.out");
            let started = emit(&asm, use_as, &search, &exe, &map, file).and_then(|_| {
                let mut cmd = command(&exe)?;
                if !search.dirs.is_empty() {
                    // Libraries found through -L are found there again when the program starts.
                    let old = env::var_os("LD_LIBRARY_PATH").filter(|v| !v.is_empty());
                    let dirs = search.dirs.iter().map(|d| d.canonicalize().unwrap_or_else(|_| d.clone()));
                    let all = dirs.chain(old.iter().flat_map(env::split_paths));
                    cmd.env("LD_LIBRARY_PATH", env::join_paths(all).map_err(|e| e.to_string())?);
                }
                Ok(cmd)
            });
            let _ = fs::remove_dir_all(&dir);
            // The program takes this process's place, so signals reach it and its status is ours.
            use std::os::unix::process::CommandExt;
            Err(format!("running program: {}", started?.exec()))
        }
        _ => Err(USAGE.into()),
    }
}

/// A command that runs `exe` even once the file is deleted.
fn command(exe: &Path) -> Result<Command, String> {
    use std::os::{fd::AsRawFd, unix::process::CommandExt};
    let file = fs::File::open(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let mut cmd = Command::new(format!("/proc/self/fd/{}", file.as_raw_fd()));
    cmd.arg0(exe);
    // Open until `exec` closes it.
    std::mem::forget(file);
    Ok(cmd)
}

/// Produce the executable `out`, with the built-in assembler or (`use_as`) binutils.
fn emit(asm: &str, use_as: bool, search: &hcc::dynlib::Search, out: &Path, map: &hcc::error::SourceMap, file: &str) -> Result<(), String> {
    let externs = hcc::dynlib::externs(asm);
    let imports = if externs.is_empty() { None } else { Some(hcc::dynlib::resolve(&externs, search)?) };
    if use_as {
        return assemble_and_link(asm, imports.as_ref(), out);
    }
    let elf = hcc::asm::assemble_elf(asm, imports.as_ref()).map_err(|e| map.render(&map.asm_error(asm, &e), file))?;
    fs::write(out, elf).map_err(|e| format!("{}: {e}", out.display()))?;
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(out, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

fn assemble_and_link(asm: &str, imports: Option<&hcc::dynlib::Imports>, out: &Path) -> Result<(), String> {
    let dir = env::temp_dir().join(format!("hcc-obj-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let s = dir.join("out.s");
    let o = dir.join("out.o");
    fs::write(&s, asm).map_err(|e| e.to_string())?;
    let result = (|| {
        run(Command::new("as").arg("-o").arg(&o).arg(&s), "as")?;
        let mut ld = Command::new("ld");
        ld.arg("-o").arg(out).arg(&o);
        if let Some(i) = imports {
            ld.args(["-dynamic-linker", hcc::asm::INTERP]).args(&i.paths);
        }
        run(&mut ld, "ld")
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn run(cmd: &mut Command, name: &str) -> Result<(), String> {
    let o = cmd.output().map_err(|e| format!("could not run `{name}`: {e}"))?;
    if o.status.success() {
        Ok(())
    } else {
        Err(format!("`{name}` failed:\n{}", String::from_utf8_lossy(&o.stderr)))
    }
}
