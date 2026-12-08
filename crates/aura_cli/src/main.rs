use aura_analyzer::analyze;
use aura_codegen::generate_c;
use aura_parser::parse;
use clap::{App, Arg, SubCommand};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
struct CCompiler {
    path: PathBuf,
    kind: CompilerKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompilerKind {
    Zig,
    Clang,
    Gcc,
}

static COMPILER_CACHE: OnceLock<Option<CCompiler>> = OnceLock::new();

fn find_in_path(cmd: &str) -> Option<PathBuf> {
    let path_var = env::var("PATH").ok()?;
    let paths = env::split_paths(&path_var);
    for path in paths {
        let candidate = path.join(cmd);
        if candidate.is_file() {
            #[cfg(windows)]
            {
                if candidate.extension().map_or(false, |ext| {
                    ext == "exe" || ext == "bat" || ext == "cmd" || ext == "com"
                }) {
                    return Some(candidate);
                }
                let with_exe = candidate.with_extension("exe");
                if with_exe.is_file() {
                    return Some(with_exe);
                }
            }
            #[cfg(not(windows))]
            {
                use std::os::unix::fs::MetadataExt;
                if let Ok(metadata) = candidate.metadata() {
                    if metadata.mode() & 0o111 != 0 {
                        return Some(candidate);
                    }
                }
            }
        } else {
            #[cfg(windows)]
            {
                let with_exe = candidate.with_extension("exe");
                if with_exe.is_file() {
                    return Some(with_exe);
                }
            }
        }
    }
    None
}

fn detect_compiler() -> Option<CCompiler> {
    COMPILER_CACHE
        .get_or_init(|| {
            for (cmd, kind) in [
                ("zig", CompilerKind::Zig),
                ("clang", CompilerKind::Clang),
                ("gcc", CompilerKind::Gcc),
            ] {
                if let Some(path) = find_in_path(cmd) {
                    if test_compiler(&path, kind) {
                        return Some(CCompiler { path, kind });
                    }
                }
            }
            None
        })
        .clone()
}

fn test_compiler(path: &Path, kind: CompilerKind) -> bool {
    let mut cmd = Command::new(path);
    match kind {
        CompilerKind::Zig => {
            cmd.arg("cc").arg("--version");
        }
        CompilerKind::Clang | CompilerKind::Gcc => {
            cmd.arg("--version");
        }
    }
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn create_temp_dir() -> anyhow::Result<PathBuf> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let pid = std::process::id();
    let dir_name = format!("aura_{}_{}", pid, timestamp);
    let temp_dir = env::temp_dir().join(dir_name);
    fs::create_dir_all(&temp_dir)?;
    Ok(temp_dir)
}

fn compile_c_to_binary(c_code: &str, target: Option<&str>, output: &Path) -> anyhow::Result<()> {
    let compiler = detect_compiler().ok_or_else(|| {
        anyhow::anyhow!(
            "No valid C compiler detected on system PATH. Please install Clang, GCC, or Zig, and ensure it is added to your environment variables."
        )
    })?;

    let temp_dir = create_temp_dir()?;
    let c_file = temp_dir.join("output.c");
    fs::write(&c_file, c_code)?;

    let runtime_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let runtime_h = runtime_dir.join("aura_runtime.h");
    let runtime_c = runtime_dir.join("aura_runtime.c");
    let temp_runtime_h = temp_dir.join("aura_runtime.h");
    let temp_runtime_c = temp_dir.join("aura_runtime.c");
    fs::copy(&runtime_h, &temp_runtime_h)?;
    fs::copy(&runtime_c, &temp_runtime_c)?;

    let mut cmd = Command::new(&compiler.path);
    match compiler.kind {
        CompilerKind::Zig => {
            cmd.arg("cc");
            cmd.arg("-std=c23");
            if let Some(target) = target {
                cmd.arg("-target").arg(target);
            }
            cmd.arg("-o").arg(output);
            cmd.arg(&c_file);
            cmd.arg(&temp_runtime_c);
        }
        CompilerKind::Clang => {
            if let Some(target) = target {
                cmd.arg("--target").arg(target);
            }
            cmd.arg("-std=c23");
            cmd.arg("-o").arg(output);
            cmd.arg(&c_file);
            cmd.arg(&temp_runtime_c);
        }
        CompilerKind::Gcc => {
            if target.is_some() {
                eprintln!("Warning: GCC does not support cross-compilation via --target. Use zig cc or clang for cross-compilation.");
            }
            cmd.arg("-std=c23");
            cmd.arg("-o").arg(output);
            cmd.arg(&c_file);
            cmd.arg(&temp_runtime_c);
        }
    }

    let status = cmd.status()?;
    if !status.success() {
        if compiler.kind != CompilerKind::Gcc || target.is_none() {
            let mut fallback_cmd = Command::new(&compiler.path);
            match compiler.kind {
                CompilerKind::Zig => {
                    fallback_cmd.arg("cc");
                    if let Some(target) = target {
                        fallback_cmd.arg("-target").arg(target);
                    }
                    fallback_cmd.arg("-std=c2x");
                    fallback_cmd.arg("-o").arg(output);
                    fallback_cmd.arg(&c_file);
                    fallback_cmd.arg(&temp_runtime_c);
                }
                CompilerKind::Clang => {
                    if let Some(target) = target {
                        fallback_cmd.arg("--target").arg(target);
                    }
                    fallback_cmd.arg("-std=c2x");
                    fallback_cmd.arg("-o").arg(output);
                    fallback_cmd.arg(&c_file);
                    fallback_cmd.arg(&temp_runtime_c);
                }
                CompilerKind::Gcc => {
                    fallback_cmd.arg("-std=c17");
                    fallback_cmd.arg("-o").arg(output);
                    fallback_cmd.arg(&c_file);
                    fallback_cmd.arg(&temp_runtime_c);
                }
            }
            let fallback_status = fallback_cmd.status()?;
            if !fallback_status.success() {
                anyhow::bail!(
                    "C compilation failed with exit code: {:?}",
                    fallback_status.code()
                );
            }
            if compiler.kind == CompilerKind::Gcc {
                eprintln!("Warning: Falling back to C17 standard (C23 not supported by this compiler version)");
            }
        } else {
            anyhow::bail!("C compilation failed with exit code: {:?}", status.code());
        }
    }

    let _ = fs::remove_dir_all(&temp_dir);
    Ok(())
}

fn run_command(file: &Path) -> anyhow::Result<()> {
    let source = fs::read_to_string(file)?;
    let program = parse(&source).map_err(|e| anyhow::anyhow!("Parse error: {}", e))?;
    let analyzed = analyze(program).map_err(|e| anyhow::anyhow!("Analysis error: {}", e))?;
    let c_code = generate_c(&analyzed).map_err(|e| anyhow::anyhow!("Codegen error: {}", e))?;

    let temp_dir = create_temp_dir()?;
    let binary_path = temp_dir.join(if cfg!(windows) {
        "aura_temp.exe"
    } else {
        "aura_temp"
    });

    compile_c_to_binary(&c_code, None, &binary_path)?;

    let status = Command::new(&binary_path).status()?;
    if !status.success() {
        anyhow::bail!("Execution failed with exit code: {:?}", status.code());
    }

    let _ = fs::remove_dir_all(&temp_dir);
    Ok(())
}

fn build_command(file: &Path, target: Option<&str>, output: Option<PathBuf>) -> anyhow::Result<()> {
    let source = fs::read_to_string(file)?;
    let program = parse(&source).map_err(|e| anyhow::anyhow!("Parse error: {}", e))?;
    let analyzed = analyze(program).map_err(|e| anyhow::anyhow!("Analysis error: {}", e))?;
    let c_code = generate_c(&analyzed).map_err(|e| anyhow::anyhow!("Codegen error: {}", e))?;

    let output_path = output.unwrap_or_else(|| {
        let stem = file.file_stem().unwrap().to_string_lossy();
        PathBuf::from(if cfg!(windows) {
            format!("{}.exe", stem)
        } else {
            stem.to_string()
        })
    });

    compile_c_to_binary(&c_code, target, &output_path)?;

    println!("Built: {}", output_path.display());
    Ok(())
}

fn check_command(file: &Path) -> anyhow::Result<()> {
    let source = fs::read_to_string(file)?;
    let program = parse(&source).map_err(|e| anyhow::anyhow!("Parse error: {}", e))?;
    analyze(program).map_err(|e| anyhow::anyhow!("Analysis error: {}", e))?;
    println!("OK");
    Ok(())
}

fn emit_c_command(file: &Path) -> anyhow::Result<()> {
    let source = fs::read_to_string(file)?;
    let program = parse(&source).map_err(|e| anyhow::anyhow!("Parse error: {}", e))?;
    let analyzed = analyze(program).map_err(|e| anyhow::anyhow!("Analysis error: {}", e))?;
    let c_code = generate_c(&analyzed).map_err(|e| anyhow::anyhow!("Codegen error: {}", e))?;
    print!("{}", c_code);
    Ok(())
}

fn build_app() -> App<'static, 'static> {
    App::new("aura")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Aura compiler - Minimalist human syntax, raw native execution")
        .subcommand(
            SubCommand::with_name("run")
                .about("Compile and run an Aura file")
                .arg(
                    Arg::with_name("file")
                        .required(true)
                        .index(1)
                        .help("Aura source file"),
                ),
        )
        .subcommand(
            SubCommand::with_name("build")
                .about("Build an Aura file to an executable")
                .arg(
                    Arg::with_name("file")
                        .required(true)
                        .index(1)
                        .help("Aura source file"),
                )
                .arg(
                    Arg::with_name("target")
                        .long("target")
                        .takes_value(true)
                        .help("Target triple for cross-compilation"),
                )
                .arg(
                    Arg::with_name("output")
                        .short("o")
                        .long("output")
                        .takes_value(true)
                        .help("Output path"),
                ),
        )
        .subcommand(
            SubCommand::with_name("check")
                .about("Type-check an Aura file without code generation")
                .arg(
                    Arg::with_name("file")
                        .required(true)
                        .index(1)
                        .help("Aura source file"),
                ),
        )
        .subcommand(
            SubCommand::with_name("emit-c")
                .about("Emit generated C23 source to stdout")
                .arg(
                    Arg::with_name("file")
                        .required(true)
                        .index(1)
                        .help("Aura source file"),
                ),
        )
}

fn main() -> anyhow::Result<()> {
    let matches = build_app().get_matches();

    match matches.subcommand_name() {
        Some("run") => {
            let sub_m = matches.subcommand_matches("run").unwrap();
            run_command(Path::new(sub_m.value_of("file").unwrap()))?
        }
        Some("build") => {
            let sub_m = matches.subcommand_matches("build").unwrap();
            build_command(
                Path::new(sub_m.value_of("file").unwrap()),
                sub_m.value_of("target"),
                sub_m.value_of("output").map(PathBuf::from),
            )?
        }
        Some("check") => {
            let sub_m = matches.subcommand_matches("check").unwrap();
            check_command(Path::new(sub_m.value_of("file").unwrap()))?
        }
        Some("emit-c") => {
            let sub_m = matches.subcommand_matches("emit-c").unwrap();
            emit_c_command(Path::new(sub_m.value_of("file").unwrap()))?
        }
        _ => {
            build_app().print_help()?;
            println!();
        }
    }

    Ok(())
}
