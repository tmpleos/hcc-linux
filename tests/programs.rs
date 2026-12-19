//! Compiles every tests/programs/*.HC, runs it, and compares stdout to *.expected.
use std::fs;
use std::process::Command;

#[test]
fn programs_produce_expected_output() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/programs");
    let mut n = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("HC") {
            continue;
        }
        let expected = fs::read(path.with_extension("expected")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_hcc")).arg("run").arg(&path).output().unwrap();
        assert!(out.status.success(), "{}: {}", path.display(), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, expected, "{}", path.display());
        n += 1;
    }
    assert!(n >= 2, "no test programs found");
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
