//! Prepare the obfuscating toolchain and embed the bundled UPX executable.

#[path = "src/support.rs"]
mod support;
#[path = "src/toolchain.rs"]
mod toolchain;

use std::{
    env,
    ffi::OsStr,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
fn source_revision(source: &Path, output: &mut impl Write) -> Result<()> {
    if source.join(".git").exists() {
        if let Some(directory) = git(source, &["rev-parse", "--absolute-git-dir"]) {
            let directory = PathBuf::from(directory);
            for path in [directory.join("HEAD"), directory.join("refs")] {
                writeln!(output, "cargo:rerun-if-changed={}", path.display())?;
            }
        }
        if let Some(revision) = git(source, &["rev-parse", "HEAD"]) {
            writeln!(output, "cargo:rustc-env=RREA_UPX_REVISION={revision}")?;
        }
    }
    Ok(())
}

fn git(source: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn checked(command: &mut Command) -> Result<()> {
    ensure!(
        command.status()?.success(),
        "UPX build command failed: {command:?}"
    );
    Ok(())
}

fn prepare_toolchain(out_dir: &Path, output: &mut impl Write) -> Result<()> {
    let host = toolchain::host()?;
    let mut target_directory = out_dir
        .ancestors()
        .find(|path| path.file_name() == Some(OsStr::new("build")))
        .and_then(Path::parent)
        .and_then(Path::parent)
        .context("unexpected Cargo OUT_DIR layout")?;
    if target_directory.file_name() == Some(OsStr::new(host)) {
        target_directory = target_directory
            .parent()
            .context("target directory has no parent")?;
    }
    let downloads = target_directory.join("downloads").join(host);
    writeln!(
        output,
        "cargo:rerun-if-changed={}",
        downloads.join("compiler.json").display()
    )?;
    let offline = env::var("CARGO_NET_OFFLINE").as_deref() == Ok("true");
    let (compiler, objcopy, _) = toolchain::acquire(&downloads, host, offline)?;
    support::checked_output(Command::new(objcopy).arg("--version"))?;
    let version = support::checked_output(Command::new(compiler).arg("-vV"))?;
    ensure!(
        String::from_utf8(version.stdout)?
            .lines()
            .any(|line| line == format!("host: {host}")),
        "downloaded compiler host does not match {host}"
    );
    writeln!(
        output,
        "cargo:rustc-env=RREA_DOWNLOADS={}",
        downloads.display()
    )?;
    Ok(())
}

fn main() -> Result<()> {
    let source = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("thirdparty/upx");
    ensure!(
        source.join("CMakeLists.txt").is_file(),
        "UPX sources are missing; initialize recursive submodules when building from a Git checkout"
    );
    ensure!(
        env::var("HOST")? == env::var("TARGET")?,
        "cross-compilation is not supported"
    );
    let mut output = io::stdout().lock();
    source_revision(&source, &mut output)?;
    writeln!(output, "cargo:rerun-if-changed={}", source.display())?;

    for variable in ["CC", "CXX", "CFLAGS", "CXXFLAGS", "CARGO_NET_OFFLINE"] {
        writeln!(output, "cargo:rerun-if-env-changed={variable}")?;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    // Cargo can reuse OUT_DIR when switching between a checkout and its extracted crate.
    let source_key = toolchain::digest(
        source
            .to_str()
            .context("UPX source path must be UTF-8")?
            .as_bytes(),
    )?;
    let build = out_dir.join("upx").join(source_key);
    let configuration = if env::var("PROFILE")? == "release" {
        "Release"
    } else {
        "Debug"
    };
    let mut configure = Command::new("cmake");
    configure
        .arg("-S")
        .arg(&source)
        .arg("-B")
        .arg(&build)
        .args(["-G", "Ninja"])
        .arg(format!("-DCMAKE_BUILD_TYPE={configuration}"));
    if cfg!(target_os = "linux") {
        for (language, variable) in [("C", "CFLAGS"), ("CXX", "CXXFLAGS")] {
            let flags = env::var(variable).unwrap_or_default();
            configure.arg(format!(
                "-DCMAKE_{language}_FLAGS={flags} -ffile-prefix-map=\"{}=/upx\" -ffile-prefix-map=\"{}=/upx-build\"",
                source.display(), build.display()
            ));
        }
    }
    checked(&mut configure).context(
        "UPX configuration requires CMake, Ninja, and working C and C++ compilers; install these prerequisites and check CC/CXX and CFLAGS/CXXFLAGS",
    )?;
    prepare_toolchain(&out_dir, &mut output)?;
    checked(
        Command::new("cmake")
            .arg("--build")
            .arg(&build)
            .args(["--target", "upx", "--parallel"])
            .arg(env::var("NUM_JOBS")?),
    )?;
    let executable = build.join(format!("upx{}", env::consts::EXE_SUFFIX));
    ensure!(
        executable.is_file(),
        "UPX build produced no expected executable"
    );
    writeln!(
        output,
        "cargo:rustc-env=RREA_UPX_PATH={}",
        executable.display()
    )?;
    Ok(())
}
