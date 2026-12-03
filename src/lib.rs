pub mod asm;
pub mod ast;
pub mod codegen;
pub mod error;
pub mod lexer;
pub mod parser;
pub mod prelude;
pub mod tasm;

/// HolyC source -> x86-64 assembly text.
pub fn compile_to_asm<S: AsRef<[u8]> + ?Sized>(src: &S) -> Result<String, error::Error> {
    compile_to_asm_in(src, None)
}

/// Like `compile_to_asm`, resolving `#include "file"` relative to `base`.
pub fn compile_to_asm_in<S: AsRef<[u8]> + ?Sized>(
    src: &S,
    base: Option<&std::path::Path>,
) -> Result<String, error::Error> {
    let (asm, notes) = compile_files_to_asm(&[("", src.as_ref())], base, &mut error::SourceMap::default())?;
    for n in notes {
        eprintln!("note: {}:{}: {}", n.line, n.col, n.msg);
    }
    Ok(asm)
}

/// Several files compiled as one program, in order; `map` receives every file's line range so
/// an error's line can be turned back into `file:line` (`SourceMap::render`). Returns the
/// assembly and the compiler's notes.
pub fn compile_files_to_asm(
    files: &[(&str, &[u8])],
    base: Option<&std::path::Path>,
    map: &mut error::SourceMap,
) -> Result<(String, Vec<error::Error>), error::Error> {
    let mut tokens = lexer::lex_files(files, base, map)?;
    let mut all = prelude::needed(&tokens)?;
    all.append(&mut tokens);
    let mut prog = parser::parse(&all)?;
    let notes = std::mem::take(&mut prog.notes);
    Ok((codegen::generate(&prog), notes))
}

/// HolyC source -> a Linux x86-64 ELF executable, with no external assembler or linker.
pub fn compile_to_elf(src: &str) -> Result<Vec<u8>, error::Error> {
    let asm = compile_to_asm(src)?;
    asm::assemble_elf(&asm).map_err(|m| error::Error::new(0, 0, format!("internal assembler error: {m}")))
}
