//! Compiles every tests/programs/*.HC, runs it, and compares stdout to *.expected.
use std::fs;
use std::process::{Command, Stdio};

#[test]
fn programs_produce_expected_output() {
    check_programs(false);
}

#[test]
#[ignore = "requires GNU as and ld"]
fn programs_with_binutils() {
    check_programs(true);
}

fn check_programs(binutils: bool) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs");
    let mut n = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("HC") {
            continue;
        }
        let expected = fs::read(path.with_extension("expected")).unwrap();
        for stack_backend in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
            cmd.arg("run").arg(&path);
            if binutils {
                cmd.arg("--as");
            }
            if stack_backend {
                cmd.env("HCC_NOIR", "1");
            } else {
                cmd.env_remove("HCC_NOIR");
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{} ({stack_backend}): {}", path.display(), String::from_utf8_lossy(&out.stderr));
            assert_eq!(out.stdout, expected, "{} ({stack_backend})", path.display());
        }
        n += 1;
    }
    assert!(n >= 2, "no test programs found");
}

/// The VM runs the IR before `opt.rs` and the HolyC versions of the library, so this also checks
/// that the optimizer and the native bodies do not change what a program does.
#[test]
fn programs_run_the_same_in_the_vm() {
    // What the sandbox does not have: assembly, exported symbols, the kernel's exception
    // functions, and other system calls than printing, reading, the time and exiting.
    const NOT_IN_VM: &[&str] = &[
        "asmblock", "asmdef", "asmextern", "asmextvar", "asmloop", "ir_asm", "ir_asm_branch_push", "ir_asm_call",
        "ir_asm_implicit_clobber", "ir_asm_memory_store", "ir_asm_x87_store", "ir_exports", "ir_kernel_throw",
        "ir_syscall", "ir_variadic_addr", "linuxproc", "linuxsys", "regasm", "regkeep", "regparam", "strscan", "vector_scan",
    ];
    let mut n = 0;
    for entry in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        if path.extension().is_none_or(|e| e != "HC") || NOT_IN_VM.contains(&name) {
            continue;
        }
        let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("vmrun").arg(&path).stdin(Stdio::null()).output().unwrap();
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        let expected = fs::read(path.with_extension("expected")).unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&expected), "{name}");
        n += 1;
    }
    assert!(n >= 130, "only {n} programs ran");
}

#[test]
fn pointer_writes_preserve_earlier_call_arguments_in_both_backends() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_arg_alias.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_arg_alias.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path);
        if stack_backend {
            cmd.env("HCC_NOIR", "1");
        } else {
            cmd.env_remove("HCC_NOIR");
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
    }
}

#[test]
fn integer_power_uses_ir_and_agrees_with_stack_backend() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_pow.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_pow.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend {
            cmd.env("HCC_NOIR", "1");
        } else {
            cmd.env_remove("HCC_NOIR");
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            assert!(String::from_utf8_lossy(&out.stderr).contains("; Power (params"));
        }
    }
}

#[test]
fn try_gotos_use_ir_when_frames_can_be_unwound() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_try_goto.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_try_goto.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend {
            cmd.env("HCC_NOIR", "1");
        } else {
            cmd.env_remove("HCC_NOIR");
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            for name in ["LoopInTry", "LoopInCatch", "SkipTry", "CrossTry", "CheckCrossTry"] {
                assert!(ir.contains(&format!("; {name} (params")), "{name} did not use IR: {ir}");
            }
            assert!(!ir.contains("; EnterTry (params"), "jump into a try frame used IR: {ir}");
            assert!(!ir.contains("; SiblingTry (params"), "jump between try frames used IR: {ir}");
        }
    }
}

#[test]
fn calls_in_inline_asm_use_ir_and_agree_with_stack_backend() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs");
    for (fixture, funcs) in [
        ("asmblock", &["Main"][..]),
        ("asmdef", &["Main"][..]),
        ("ir_asm_call", &["ClobberRdi", "CatchAsm", "IndirectAsm", "StackCallAsm", "MemoryCallAsm", "FrameMemoryCall", "OffsetMemoryCall", "SeparatedStackCall", "PreservedStackCall", "StackThrowAsm", "IndexedMemoryCall", "BranchAroundStackCall", "BranchInsideStackCall"][..]),
    ] {
        let path = format!("{dir}/{fixture}.HC");
        let expected = fs::read(format!("{dir}/{fixture}.expected")).unwrap();
        for stack_backend in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
            cmd.arg("run").arg(&path).env("HCC_IR", "1");
            if stack_backend { cmd.env("HCC_NOIR", "1"); }
            else { cmd.env_remove("HCC_NOIR"); }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{fixture}, stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(out.stdout, expected, "{fixture}, stack backend {stack_backend}");
            if !stack_backend {
                let ir = String::from_utf8_lossy(&out.stderr);
                for name in funcs {
                    assert!(ir.contains(&format!("; {name} (params")), "{fixture}: {name} did not use IR: {ir}");
                }
            }
        }
    }
}

#[test]
fn register_asm_memory_stores_preserve_frame_aliases() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_memory_store.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_memory_store.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            assert!(ir.contains("; StoreIntoFrame (params"), "caller did not use IR: {ir}");
            for name in ["StorePixels", "StoreOwnFrame", "ExchangeSecondOperand"] {
                assert!(ir.contains(&format!("; {name} (params")), "{name} did not use IR: {ir}");
            }
        }
    }
}

#[test]
fn x87_asm_memory_store_uses_ir_and_matches_stack_backend() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_x87_store.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_x87_store.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path);
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR").env("HCC_IR", "1"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            assert!(ir.contains("; RoundTrip (params"), "RoundTrip did not use IR: {ir}");
        }
    }
}

#[test]
fn syscall_wrapper_uses_ir_with_balanced_asm_stack() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_syscall.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_syscall.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            assert!(ir.contains("; Syscall (params"), "Syscall did not use IR: {ir}");
            for name in ["UnbalancedAsm", "BranchAroundPop"] {
                assert!(!ir.contains(&format!("; {name} (params")), "unsafe asm used IR: {ir}");
            }
        }
    }
}

#[test]
fn asm_branches_with_consistent_push_stacks_use_ir() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_branch_push.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_asm_branch_push.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            assert!(ir.contains("; PushAcrossBranch (params"), "PushAcrossBranch did not use IR: {ir}");
            assert!(!ir.contains("; MismatchedBranch (params"), "mismatched stacks used IR: {ir}");
        }
    }
}

#[test]
fn review_regressions_match_stack_backend() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs");
    // (fixture, functions that must use IR, functions that must stay on the stack path)
    for (fixture, on_ir, on_stack) in [
        ("ir_switch", &["SignedFromNarrow"][..], &[][..]),
        ("ir_variadic_addr", &["SumAddr", "SumAsm"][..], &[][..]),
        ("ir_asm_implicit_clobber", &[][..], &["KeepAcrossCpuid", "KeepAcrossXlat"][..]),
        ("ir_subswitch_live", &["SubLive"][..], &[][..]),
    ] {
        let path = format!("{dir}/{fixture}.HC");
        let expected = fs::read(format!("{dir}/{fixture}.expected")).unwrap();
        for stack_backend in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
            cmd.arg("run").arg(&path).env("HCC_IR", "1");
            if stack_backend { cmd.env("HCC_NOIR", "1"); }
            else { cmd.env_remove("HCC_NOIR"); }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{fixture}, stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(out.stdout, expected, "{fixture}, stack backend {stack_backend}");
            if !stack_backend {
                let ir = String::from_utf8_lossy(&out.stderr);
                for name in on_ir {
                    assert!(ir.contains(&format!("; {name} (params")), "{fixture}: {name} did not use IR: {ir}");
                }
                for name in on_stack {
                    assert!(!ir.contains(&format!("; {name} (params")), "{fixture}: {name} used IR: {ir}");
                }
            }
        }
    }
}

#[test]
fn generated_exports_use_ir_and_match_stack_backend() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_exports.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_exports.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            assert!(String::from_utf8_lossy(&out.stderr).contains("; LinuxExportFuns (params"));
        }
    }
}

#[test]
fn kernel_exceptions_use_ir_and_match_stack_backend() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_kernel_throw.HC");
    let expected = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs/ir_kernel_throw.expected")).unwrap();
    for stack_backend in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hcc"));
        cmd.arg("run").arg(path).env("HCC_IR", "1");
        if stack_backend { cmd.env("HCC_NOIR", "1"); }
        else { cmd.env_remove("HCC_NOIR"); }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "stack backend {stack_backend}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "stack backend {stack_backend}");
        if !stack_backend {
            let ir = String::from_utf8_lossy(&out.stderr);
            for name in ["Raise", "RaiseBare", "NormalTry", "ReturnTry", "BreakTry", "GotoTry"] {
                assert!(ir.contains(&format!("; {name} (params")), "{name} did not use IR: {ir}");
            }
        }
    }
}

#[test]
fn compile_errors_are_reported() {
    let f = std::env::temp_dir().join(format!("hcc-bad-{}.HC", std::process::id()));
    fs::write(&f, "\"unterminated").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("asm").arg(&f).output().unwrap();
    let _ = fs::remove_file(&f);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unterminated string"));
}

#[test]
fn errors_name_the_line_they_are_on() {
    for (src, want) in [
        ("I64 F()\n{\n  asm {\n    MOV RAX,1\n    /* a\n       b */\n    BADOP RAX,RBX\n  }\n  return 1;\n}\nF;\n", ":7:1: error: asm: unsupported operands for `badop`"),
        ("asm {\nFOO::\n  CALL &Nope\n  RET\n}\n_extern FOO U0 Foo();\nFoo;\n", ":3:1: error: asm: undefined symbol 'Nope'"),
        ("\nU0 F() { goto x; }\nF;\n", ":2:15: error: no label 'x' here"),
        ("class C {\n  I64 a\n  I64 b;\n};\n", ":3:3: error: expected ';' after member"),
        ("class C {\n  I64 a b;\n};\n", ":2:9: error: expected ';' after member"),
        ("class C {\n  I64 a fmt \"x\"\n  I64 b;\n};\n", ":3:3: error: expected ';' after member"),
        ("asm {\n  MOV RAX,U64 ) 0x10[RBP]\n}\n", ":2:1: error: asm: "),
        ("U0 F() {\nx:\nx: ; }\nF;\n", ":3:1: error: label 'x' is there twice"),
    ] {
        let out = run_source("line", src, "");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains(want), "{src}{err}");
    }
}

/// Nested code may be as deep as a program that writes HolyC makes it.
#[test]
fn deep_nesting_compiles() {
    let n = 3000;
    let src = format!("I64 x = {}7{};\n{}x++;{}\n\"%d\\n\", x;\n", "(".repeat(n), ")".repeat(n), "{".repeat(n), "}".repeat(n));
    let out = run_source("deep", &src, "");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "8\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// TempleOS leaves `.HC` off, and its files may say `.HC.Z` for one that is not compressed here.
#[test]
fn include_finds_files_as_templeos_names_them() {
    let d = std::env::temp_dir().join(format!("hcc-include-{}", std::process::id()));
    fs::create_dir_all(d.join("sub")).unwrap();
    fs::write(d.join("Lib.HC"), "U0 A() { \"lib\\n\"; }\n").unwrap();
    fs::write(d.join("sub/Mid.HC"), "#include \"../Lib\"\n").unwrap();
    fs::write(d.join("m.HC"), "#include \"sub/Mid.HC.Z\"\nA;\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("run").arg(d.join("m.HC")).output().unwrap();
    let _ = fs::remove_dir_all(&d);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "lib\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// Compiles and runs `src`, with `input` on its standard input.
fn run_source(name: &str, src: &str, input: &str) -> std::process::Output {
    use std::io::Write;
    let f = std::env::temp_dir().join(format!("hcc-{name}-{}.HC", std::process::id()));
    fs::write(&f, src).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_hcc"))
        .arg("run")
        .arg(&f)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // A program that does not compile never reads it.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().unwrap();
    let _ = fs::remove_file(&f);
    out
}

#[test]
fn input_functions_read_lines() {
    let src = "U8 *s=GetStr(\"name %s? \",\"dft\"); \"[%s]\\n\",s; \"%d\\n\",GetI64(\"n? \",5,1,9); \"%d\\n\",YorN;";
    let all = run_source("in1", src, "bob\n12\n0x7\ny\n");
    assert_eq!(String::from_utf8_lossy(&all.stdout), "name dft? [bob]\nn? n? 7\n(y or n)? 1\n");
    let none = run_source("in2", src, "");
    assert_eq!(String::from_utf8_lossy(&none.stdout), "name dft? [dft]\nn? 5\n(y or n)? 0\n");
}

#[test]
fn two_threads_can_print_at_once() {
    // Their pieces may mix, but none is lost, repeated or damaged.
    let src = r#"// Two threads (CLONE_VM|FS|FILES|SIGHAND|THREAD|SYSVSEM) printing at once.
#define N 4000
I64 done=0;
U8 stk[262144];
U0 Work(I64 id) { I64 i; for(i=0;i<N;i++) "%d:%d:%s:%05.1f\n",id,i,"abcdefghij",i(F64)*0+1.5; }
U0 Child() { Work(2); done=1; Syscall(60,0); }
U0 Start() {
  U8 *top=stk+262000;
  asm {
	PUSH RSI
	PUSH RDI
	PUSH R10
	MOV RAX,56
	MOV RDI,0x50F00
	MOV RSI,&top[RBP]
	XOR RDX,RDX
	XOR R10,R10
	XOR R8,R8
	SYSCALL
	TEST RAX,RAX
	JNZ @@1
	CALL &Child
@@1:	POP R10
	POP RDI
	POP RSI
  }
}
Start; Work(1); while(!done) Syscall(24); Syscall(35,"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
"#;
    let line = |id: u8| (0..4000).map(move |i| format!("{id}:{i}:abcdefghij:001.5\n")).collect::<String>();
    let sorted = |mut v: Vec<u8>| {
        v.sort();
        v
    };
    let out = run_source("threads", src, "");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(sorted(out.stdout) == sorted((line(1) + &line(2)).into_bytes()));
}

#[test]
fn formats_and_directives_that_mean_nothing_are_errors() {
    for (i, (src, msg)) in [
        ("\"%k\\n\",1;", "unknown conversion '%k'"),
        ("#if 1 ==\n#endif\n", "#if needs an integer constant expression"),
        ("#frob\n", "unknown preprocessor directive"),
        ("\"\\q\";", "unknown escape"),
    ]
    .iter()
    .enumerate()
    {
        let out = run_source(&format!("bad{i}"), src, "");
        assert!(!out.status.success(), "{src}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(msg), "{src}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn an_exe_block_makes_source() {
    let out = run_source("exe", "#exe { StreamPrint(\"I64 x=%d;\",6*7); \"to stderr\\n\"; }\n\"%d %s\\n\",x,\"y\";", "");
    assert_eq!(out.stdout, b"42 y\n");
    assert!(String::from_utf8_lossy(&out.stderr).contains("to stderr"));
}

#[test]
fn binutils_path_still_works() {
    // `--as` goes through `as` + `ld`; it must agree with the built-in assembler.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs");
    let path = format!("{dir}/float.HC");
    let out = Command::new(env!("CARGO_BIN_EXE_hcc")).args(["run", "--as", &path]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.stdout, fs::read(format!("{dir}/float.expected")).unwrap());
}

#[test]
fn errors_name_the_file_and_line_they_come_from() {
    // Second input file, and a header included from it: each error names its own file and line.
    let dir = std::env::temp_dir().join(format!("hcc-loc-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.HC"), "I64 x;\nx = 1;\n").unwrap();
    fs::write(dir.join("b.HC"), "\n\nx = ;\n").unwrap();
    fs::write(dir.join("h.HH"), "\n\n\nI64 F() { return zz; }\n").unwrap();
    fs::write(dir.join("c.HC"), "#include \"h.HH\"\n").unwrap();
    let run = |files: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("asm").args(files).current_dir(&dir).output().unwrap();
        assert!(!out.status.success());
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let b = run(&["a.HC", "b.HC"]);
    let h = run(&["a.HC", "c.HC"]);
    let _ = fs::remove_dir_all(&dir);
    assert!(b.starts_with("b.HC:3:5: error: expected an expression"), "{b}");
    assert!(h.contains("h.HH:4:18: error: undeclared variable 'zz'"), "{h}");
}

#[test]
fn shared_library_is_callable_from_c() {
    // Linked against and `dlopen`ed by a C program; needs a C compiler.
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/shared");
    let dir = std::env::temp_dir().join(format!("hcc-so-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let so = dir.join("libdemo.so");
    let exe = dir.join("main");
    let ok = |c: &mut Command| {
        let out = c.output().unwrap();
        assert!(out.status.success(), "{c:?}: {}", String::from_utf8_lossy(&out.stderr));
        out
    };
    let built = ok(Command::new(env!("CARGO_BIN_EXE_hcc")).args(["build", "--shared"]).arg(format!("{src}/lib.HC")).arg("-o").arg(&so));
    ok(Command::new("cc")
        .arg(format!("{src}/main.c"))
        .args(["-Wall", "-Werror", "-I"])
        .arg(&dir)
        .arg("-o")
        .arg(&exe)
        .arg(format!("-L{}", dir.display()))
        .args(["-ldemo", "-ldl", "-lpthread"])
        .arg(format!("-Wl,-rpath,{}", dir.display())));
    let out = ok(Command::new(&exe).arg(&so));
    let _ = fs::remove_dir_all(&dir);
    assert!(String::from_utf8_lossy(&built.stderr).contains("Sum is not exported"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "loaded\n1 41 one\n12345678\n1234.5\n-1 7 3\nhi C 42\n9\n101 101 one zero\nthreads 0\n0 0 0 1\n5 500 9 27 537\n0 1 9 5 0 0.0 1 1 2.5 7\n1\n102 1\n");
}

/// A fresh directory for one test's files.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("hcc-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn succeed(c: &mut Command) -> std::process::Output {
    let out = c.output().unwrap();
    assert!(out.status.success(), "{c:?}: {}", String::from_utf8_lossy(&out.stderr));
    out
}

#[test]
fn holyc_calls_c_functions() {
    // A C library and libc, through both backends and both linkers.
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cimport");
    let dir = temp_dir("cimport");
    succeed(Command::new("cc").args(["-O1", "-fno-omit-frame-pointer", "-shared", "-fPIC"]).arg(format!("{src}/clib.c")).arg("-o").arg(dir.join("libclib.so")));
    let want = fs::read(format!("{src}/main.expected")).unwrap();
    for (n, (noir, tool)) in [(false, false), (true, false), (false, true), (true, true)].into_iter().enumerate() {
        let exe = dir.join(format!("main{n}"));
        let mut hcc = Command::new(env!("CARGO_BIN_EXE_hcc"));
        hcc.arg("build").arg(format!("{src}/main.HC")).arg("-L").arg(&dir).args(["-lclib", "-l", "m", "-o"]).arg(&exe);
        if noir {
            hcc.env("HCC_NOIR", "1");
        }
        if tool {
            hcc.arg("--as");
        }
        succeed(&mut hcc);
        let out = succeed(Command::new(&exe).arg("arg").env("LD_LIBRARY_PATH", &dir).env("HCC_CIMPORT", "yes"));
        assert_eq!(String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&want), "HCC_NOIR: {noir}, --as: {tool}");
    }
    // `run` finds the library through -L alone.
    fs::write(dir.join("run.HC"), "extern \"C\" I32 neg32();\n\"%d\\n\",neg32;\n").unwrap();
    let out = succeed(Command::new(env!("CARGO_BIN_EXE_hcc")).arg("run").arg(dir.join("run.HC")).arg(format!("-L{}", dir.display())).arg("-lclib"));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "-70000\n");
}

#[test]
fn c_buffers_are_written_however_the_program_ends() {
    let dir = temp_dir("cexit");
    let run = |end: &str| {
        let f = dir.join("exit.HC");
        fs::write(&f, format!("extern \"C\" I32 printf(U8 *fmt,...);\nprintf(\"buffered\");\n{end}\n")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("run").arg(&f).output().unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let text = |s: &str| s.to_string();
    let results = [run(""), run("SysExit(3);"), run("throw('Bad');")];
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(results[0], (Some(0), text("buffered"), text("")));
    assert_eq!(results[1], (Some(3), text("buffered"), text("")));
    assert_eq!(results[2], (Some(1), text("buffered"), text("unhandled exception\n")));
}

#[test]
fn shared_library_calls_c_functions() {
    // C -> HolyC library -> C, with `try` handlers in thread-local storage.
    let dir = temp_dir("cimport-so");
    fs::write(
        dir.join("lib.HC"),
        "extern \"C\" F64 sqrt(F64 x);\nextern \"C\" I32 snprintf(U8 *buf,I64 size,U8 *fmt,...);\n\
         F64 Hyp(F64 a,F64 b) { return sqrt(a*a+b*b); }\n\
         I64 Fmt(U8 *buf,I64 n) { try { snprintf(buf,32,\"%ld %.2f\",n,Hyp(3,4)); throw('X'); } catch return n+1; return 0; }\n",
    )
    .unwrap();
    fs::write(
        dir.join("main.c"),
        "#include <stdio.h>\n#include \"libuse.h\"\nint main(void) {\n  char b[32];\n  long r = Fmt(b, 7);\n  \
         printf(\"%s %ld %.1f\\n\", b, r, Hyp(6, 8));\n  return 0;\n}\n",
    )
    .unwrap();
    succeed(Command::new(env!("CARGO_BIN_EXE_hcc")).current_dir(&dir).args(["build", "--shared", "lib.HC", "-lm", "-o", "libuse.so"]));
    succeed(Command::new("cc").current_dir(&dir).args(["main.c", "-L.", "-luse", "-Wl,-rpath,$ORIGIN", "-o", "main"]));
    let out = succeed(&mut Command::new(dir.join("main")));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "7 5.00 8 10.0\n");
}

#[test]
fn c_import_errors() {
    let dir = temp_dir("cimport-bad");
    let f = dir.join("bad.HC");
    for (src, args, want) in [
        ("extern \"C\" F64 no_such_fn(F64 x);\nno_such_fn(1.0);", &[][..], "C function 'no_such_fn' is not in libc.so.6"),
        ("extern \"C\" I64 strlen(U8 *s);\nstrlen(\"\");", &["-lno_such_lib"], "-lno_such_lib: no x86-64 shared library"),
        ("extern \"C\" I64 abs(I64 a);\nI64 abs(I64 a) { return a; }", &[], "already declared extern \"C\""),
        ("I64 abs(I64 a) { return a; }\nextern \"C\" I64 abs(I64 a);", &[], "is defined in HolyC"),
        ("extern \"C\" I64 abs(I64 a);\nextern \"C\" I64 abs(F64 a);", &[], "with another prototype"),
        ("class P { I64 a, b; };\nextern \"C\" U0 put(P p);", &[], "class by value"),
        ("extern \"C\" I32 printf(U8 *fmt,...);\nI64 p=&printf;", &[], "cannot take the address of 'printf'"),
        ("extern \"C\" I64 environ;", &[], "needs a function prototype"),
        ("extern \"C\" \"no-name\" I64 F();", &[], "'no-name' is not a C function name"),
    ] {
        fs::write(&f, src).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("build").arg(&f).args(args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains(want), "{src}\n{err}");
    }
    let _ = fs::remove_dir_all(&dir);
}
