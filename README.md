# cargo-rrea

Build Rust release applications with Arkari obfuscation, metadata stripping, and UPX packing.  

## Requirements

| Requirement | Details |
| --- | --- |
| Platform | Native x86_64 Linux GNU or Windows MSVC |
| Tools | Rust/Cargo, Git, and curl on PATH |
| Native build | CMake, Ninja, and a C/C++ toolchain with C++17 support |
| Linux runtime | `libstdc++.so.6` |

Linux application builds are runtime-tested.  
Windows UPX execution is CI-tested, but the complete Windows build pipeline remains unverified.  

## Install

Install from [crates.io](https://crates.io/crates/cargo-rrea):  

```sh
cargo install cargo-rrea --locked
```

Installation builds UPX from bundled sources.  
The obfuscating compiler is downloaded on demand, so an empty toolchain cache requires internet access.  

## Use

Run from the target Rust project:  

```sh
cargo rrea build --release
```

Release builds enable every implemented obfuscation feature, including library filename and ELF Rust symbol mangling.  
Online builds select the latest stable compiler release from GitHub; offline builds reuse the cached compiler. Use `--no-dummy` to disable dummy-code routes. Unsupported compilers fail preflight rather than silently omitting the pass.  

| Argument | Effect |
| --- | --- |
| `--release`, `-r` | Required. Development profiles are not supported. |
| `--no-<feature>` | Disable one feature, such as `--no-fla` or `--no-upx`. See the [feature contract](docs/architecture.md#obfuscation-policy). |
| `--no-mangle symbol` | Keep Rust dynamic symbol names. |
| `--no-mangle library` | Keep library filenames. |
| `--no-mangle` | Disable both mangling policies. |
| `--keep-symbol NAME` | Preserve an externally consumed or runtime-looked-up Rust name under the [closed-bundle contract](docs/rust-fingerprints.md#closed-bundle-symbol-map). |
| `--no-strip` | Retain the project's debug and strip settings. |
| `--dummy 2048` | Run embedded 2048 instead of the application on runtime analysis detection (Linux x86_64 only; requires UPX). |
| `--vm` | Enable nested UPX VM at the default depth 2 (Linux x86_64; requires UPX). |
| `--vm-depth N` | Set VM depth 1–4; `0` disables it. An explicit depth overrides `--vm`. |

Builds use `panic = "unwind"` to match the shared runtime, even when the project requests `abort`.  
Profile overrides apply to the build process rather than `Cargo.toml`.  

**Windows:** disable symbol mangling with `--no-mangle symbol` or bare `--no-mangle`.  

Package selection, offline builds, and the full argument reference:  

```sh
cargo rrea build --release --package my-app --bin my-app
cargo rrea build --release --offline --bins
cargo rrea build --help
```

## Output

| Output | Location or contents |
| --- | --- |
| Executable paths | stdout |
| Executables | `target/release/` beside the selected `Cargo.toml` |
| Shared libraries (`.so`, `.dll`) | `target/release/libs/` |
| Build reports and logs | `rrea/dist-<id>/` under Cargo's target directory |

Distribute the executables together with the complete `libs` directory, including `libs.manifest` on Windows.  
A virtual workspace manifest places these outputs beneath the workspace root.  
Custom Cargo target directories affect builds and reports, not this destination.  

Native-linking crates and their Rust consumers retain rlib linkage.  
Their Rust code still receives the selected obfuscation passes.  

## Packing

UPX is built from the bundled [ParkSnoopy/upx](https://github.com/ParkSnoopy/upx) fork sources.  

- Linux and Windows x86_64 executables and shared libraries use `--opaque` by default.  
- `--no-opaque` selects normal compression for all bundled artifacts.  
- `--no-upx` disables packing for both executables and libraries.
- `--vm` enables the nested startup VM; `--vm-depth=N` selects its depth. See the [VM design and limits](thirdparty/upx/src/extension/vm/README.md).

The Linux startup guard crashes on analysis detection by default. `--dummy 2048` replaces that response with the console game from `https://github.com/mevdschee/2048.c`; ordinary launches still run the application. The game is embedded, needs no sidecar or runtime download, and applies to both packing modes and shared libraries. A library detection replaces the entire host process. `--no-dummy` independently disables LLVM dummy-code routes, not this runtime response.  

Each packed executable and library also forks a watchdog child that keeps re-checking for an attached tracer every 2-6 seconds while the program runs, so a debugger attached after startup is killed with SIGKILL within one interval. Fully packed bundles therefore show two extra processes named like the program, and the first block header of every packed artifact is size-masked so flipping the stored VM or response bytes breaks startup instead of disabling the selection.  

Recovery requires the matching patched packer because stock UPX does not support the modified format.  

## Limits

- Cross-compilation is not supported.  
- Required native/system libraries are not automatically bundled.  
- Rust strings and recognizable code can remain. UPX packing is reversible, not encryption.  
- Changed packer identifiers do not prevent structural recognition or manual unpacking.  
- The fork's Linux startup guard can terminate a packed program when an analysis-tool process name is visible, even if that tool is unrelated.  
- A controller that finds and kills the watchdog children can still attach a debugger; the watchdogs are ordinary visible processes.  
- Clearing a bound configuration byte corrupts the packed block sizes on purpose: the binary dies instead of running without the selected VM, and only the matching packer can rebuild a valid variant.  
- Modified UPX requires GPL-compatible programs under the [upstream license](thirdparty/upx/LICENSE).  
- Only build projects you trust: their build scripts and procedural macros execute during compilation.  

## Documentation

- [Architecture and source development](docs/architecture.md)  
- [Rust fingerprint policy and symbol renaming](docs/rust-fingerprints.md)  
- [UPX fork maintenance](docs/upx-maintenance.md)  
- [Native evaluation](docs/evaluation.md) and [recorded measurements](docs/evaluation.json)  
- [Reverse-engineering comparison](docs/comparison.md)  
- [Evaluation and protection follow-ups](docs/todo.md)  
