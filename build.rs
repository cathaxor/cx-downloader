//! Embeds the Windows icon + version info into the executable.
//!
//! `winresource` cannot be used here: it runs `windres`, which hands the `.rc`
//! path to the C preprocessor unquoted, so any project path containing a space
//! ("My Project") fails with `cc1.exe: fatal error: Project\Engineer: No such
//! file or directory` and the executable silently ships with no icon at all.
//!
//! Instead the resource is compiled from a scratch directory whose path has no
//! spaces, using relative file names, and the resulting object file is handed
//! to the linker.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=VERSION");
    println!("cargo:rerun-if-env-changed=CX_EMBED_EXE");
    println!("cargo:rerun-if-env-changed=CX_EMBED_EXT");
    println!("cargo:rerun-if-env-changed=CX_EMBED_CRX");
    println!("cargo:rerun-if-env-changed=CX_EMBED_XPI");
    println!("cargo:rerun-if-env-changed=CX_EMBED_YTDLP");

    if let Err(e) = stage_installer_payload() {
        println!("cargo:warning=installer payload not embedded: {e}");
    }

    // zig (the Linux release packages) lacks libgcc's CPU feature table,
    // which UnRAR's feature checks read: link an empty one.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") && built_with_zig() {
        println!("cargo:rerun-if-changed=build/cpu_model.c");
        cc::Build::new().file("build/cpu_model.c").compile("dc_cpu_model");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if let Err(e) = windows_resources() { println!("cargo:warning=windows resources not embedded: {e}"); }
        // MinGW: the RAR reader is C++ and asks for `-lstdc++ -lpthread`,
        // which would pick the DLL import libraries: the exe would then need
        // libstdc++-6.dll, and the DLL pthread collides with the static one
        // Rust's std links. A folder holding only the static archives is
        // searched first, so both are linked into the executable.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            if let Err(e) = static_cxx_runtime() {
                println!("cargo:warning=static C++ runtime not set up: {e}");
            }
        }
    }
}

/// Cargo's per-target output directory holds the generated .rc/.ico/object.
fn scratch_dir() -> Result<PathBuf, String> {
    let dir = PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "OUT_DIR is unset")?);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Stages `cx-downloader.exe`, `browser-extension`, and `yt-dlp.exe` into `$OUT_DIR`
/// when `CX_EMBED_EXE` / `CX_EMBED_EXT` / `CX_EMBED_YTDLP` are set (used by
/// `scripts/package.ps1` so `CXDownloader-Setup-*.exe` works standalone);
/// otherwise writes empty markers so normal dev builds remain lightweight.
fn stage_installer_payload() -> Result<(), String> {
    let dest = scratch_dir()?.join("embedded_app.bin");
    match std::env::var("CX_EMBED_EXE") {
        Ok(src) if !src.trim().is_empty() => {
            let src_path = PathBuf::from(src.trim());
            if !src_path.is_file() {
                return Err(format!("CX_EMBED_EXE does not exist: {}", src_path.display()));
            }
            println!("cargo:rerun-if-changed={}", src_path.display());
            std::fs::copy(&src_path, &dest).map_err(|e| format!("copy payload: {e}"))?;
        }
        _ => {
            if !dest.is_file() || dest.metadata().map(|m| m.len()).unwrap_or(1) != 0 {
                std::fs::write(&dest, b"").map_err(|e| format!("write empty payload: {e}"))?;
            }
        }
    }

    let dest_ext = scratch_dir()?.join("embedded_ext.bin");
    match std::env::var("CX_EMBED_EXT") {
        Ok(src) if !src.trim().is_empty() => {
            let src_path = PathBuf::from(src.trim());
            if !src_path.is_file() {
                return Err(format!("CX_EMBED_EXT does not exist: {}", src_path.display()));
            }
            println!("cargo:rerun-if-changed={}", src_path.display());
            std::fs::copy(&src_path, &dest_ext).map_err(|e| format!("copy ext payload: {e}"))?;
        }
        _ => {
            if !dest_ext.is_file() || dest_ext.metadata().map(|m| m.len()).unwrap_or(1) != 0 {
                std::fs::write(&dest_ext, b"").map_err(|e| format!("write empty ext payload: {e}"))?;
            }
        }
    }

    let dest_ytdlp = scratch_dir()?.join("embedded_ytdlp.bin");
    match std::env::var("CX_EMBED_YTDLP") {
        Ok(src) if !src.trim().is_empty() => {
            let src_path = PathBuf::from(src.trim());
            if !src_path.is_file() {
                return Err(format!("CX_EMBED_YTDLP does not exist: {}", src_path.display()));
            }
            println!("cargo:rerun-if-changed={}", src_path.display());
            std::fs::copy(&src_path, &dest_ytdlp).map_err(|e| format!("copy ytdlp payload: {e}"))?;
        }
        _ => {
            if !dest_ytdlp.is_file() || dest_ytdlp.metadata().map(|m| m.len()).unwrap_or(1) != 0 {
                std::fs::write(&dest_ytdlp, b"").map_err(|e| format!("write empty ytdlp payload: {e}"))?;
            }
        }
    }

    for (env_key, bin_name) in [("CX_EMBED_CRX", "embedded_crx.bin"), ("CX_EMBED_XPI", "embedded_xpi.bin")] {
        let dest_bin = scratch_dir()?.join(bin_name);
        match std::env::var(env_key) {
            Ok(src) if !src.trim().is_empty() => {
                let src_path = PathBuf::from(src.trim());
                if !src_path.is_file() {
                    return Err(format!("{env_key} does not exist: {}", src_path.display()));
                }
                println!("cargo:rerun-if-changed={}", src_path.display());
                std::fs::copy(&src_path, &dest_bin).map_err(|e| format!("copy {bin_name}: {e}"))?;
            }
            _ => {
                if !dest_bin.is_file() || dest_bin.metadata().map(|m| m.len()).unwrap_or(1) != 0 {
                    std::fs::write(&dest_bin, b"").map_err(|e| format!("write empty {bin_name}: {e}"))?;
                }
            }
        }
    }
    Ok(())
}

fn windows_resources() -> Result<(), String> {
    let manifest = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "CARGO_MANIFEST_DIR is unset")?,
    );
    let ico = manifest.join("assets").join("icon.ico");
    if !ico.is_file() {
        return Err(format!("{} is missing", ico.display()));
    }

    let version = include_str!("VERSION").trim();
    let mut nums = [0u32; 4];
    for (i, part) in version.split('.').take(4).enumerate() {
        nums[i] = part
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
    }
    let (a, b, c, d) = (nums[0], nums[1], nums[2], nums[3]);
    let product = "CX Downloader";
    let description = format!("{product} - Fast, Modern Download Manager");

    let scratch = scratch_dir()?;
    std::fs::copy(&ico, scratch.join("icon.ico"))
        .map_err(|e| format!("copying the icon: {e}"))?;

    let make_rc = |desc: &str, orig_name: &str| {
        format!(
            r#"1 ICON "icon.ico"
1 VERSIONINFO
FILEVERSION {a},{b},{c},{d}
PRODUCTVERSION {a},{b},{c},{d}
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
{{
BLOCK "StringFileInfo"
{{
BLOCK "000004b0"
{{
VALUE "FileDescription", "{desc}"
VALUE "FileVersion", "{version}.0"
VALUE "ProductName", "{product}"
VALUE "ProductVersion", "{version}"
VALUE "CompanyName", "Abdulla Tech 49"
VALUE "LegalCopyright", "\xA9 2026 CX Downloader"
VALUE "OriginalFilename", "{orig_name}"
}}
}}
BLOCK "VarFileInfo" {{
VALUE "Translation", 0x0, 0x04b0
}}
}}
"#
        )
    };
    std::fs::write(scratch.join("main.rc"), make_rc(&description, "cx-downloader.exe"))
        .map_err(|e| format!("writing main.rc: {e}"))?;
    std::fs::write(
        scratch.join("installer.rc"),
        make_rc("CX Downloader Setup Wizard", "cx-installer.exe"),
    )
    .map_err(|e| format!("writing installer.rc: {e}"))?;

    if let Ok(rc_exe) = find_rc() {
        let mut ok_all = true;
        for (bin, rc_file, res_file) in [
            ("cx-downloader", "main.rc", "main.res"),
            ("cx-installer", "installer.rc", "installer.res"),
        ] {
            let output = Command::new(&rc_exe)
                .current_dir(&scratch)
                .args(["/fo", res_file, rc_file])
                .output()
                .map_err(|e| format!("running {}: {e}", rc_exe.display()))?;
            let res = scratch.join(res_file);
            if output.status.success() && res.is_file() {
                println!("cargo:rustc-link-arg-bin={bin}={}", res.display());
            } else {
                ok_all = false;
                break;
            }
        }
        if ok_all {
            return Ok(());
        }
    }

    let windres = find_windres()?;
    for (bin, rc_file, obj_file) in [
        ("cx-downloader", "main.rc", "main.o"),
        ("cx-installer", "installer.rc", "installer.o"),
    ] {
        let output = Command::new(&windres)
            .current_dir(&scratch)
            .args([rc_file, "-o", obj_file])
            .output()
            .map_err(|e| format!("running {}: {e}", windres.display()))?;
        if !output.status.success() {
            return Err(format!(
                "{} failed: {}",
                windres.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let object = scratch.join(obj_file);
        if !object.is_file() {
            return Err(format!("windres produced no {obj_file}"));
        }
        println!("cargo:rustc-link-arg-bin={bin}={}", object.display());
    }
    Ok(())
}

fn find_rc() -> Result<PathBuf, String> {
    if let Ok(explicit) = std::env::var("RC") {
        let path = Path::new(&explicit);
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    // Search Windows Kits
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits.is_dir() {
        if let Ok(entries) = std::fs::read_dir(kits) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("x64").join("rc.exe");
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }
    Err("rc.exe not found".into())
}

/// `windres` from the environment, then `PATH`, then a rustup GNU toolchain.
fn find_windres() -> Result<PathBuf, String> {
    if let Ok(explicit) = std::env::var("WINDRES") {
        let path = Path::new(&explicit);
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("windres.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let toolchains = PathBuf::from(home).join(".rustup").join("toolchains");
        if let Ok(entries) = std::fs::read_dir(toolchains) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("bin").join("windres.exe");
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }
    Err("windres.exe not found (set the WINDRES env var)".into())
}

/// Copy MinGW's static libstdc++ and winpthread archives into a folder of
/// their own and put it on the linker's search path.
fn static_cxx_runtime() -> Result<(), String> {
    let dir = scratch_dir()?.join("static-cxx");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let gcc = std::env::var("CC").unwrap_or_else(|_| "x86_64-w64-mingw32-gcc".into());
    for lib in ["libstdc++.a", "libpthread.a"] {
        let out = Command::new(&gcc)
            .arg(format!("-print-file-name={lib}"))
            .output()
            .or_else(|_| Command::new("gcc").arg(format!("-print-file-name={lib}")).output())
            .map_err(|e| format!("gcc: {e}"))?;
        let found = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        if !found.is_absolute() || !found.is_file() {
            return Err(format!("{lib} not found"));
        }
        std::fs::copy(&found, dir.join(lib)).map_err(|e| format!("{lib}: {e}"))?;
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    Ok(())
}

/// cargo-zigbuild points the C compiler variables at its zig wrappers.
fn built_with_zig() -> bool {
    std::env::vars().any(|(k, v)| (k == "CC" || k == "TARGET_CC" || k.starts_with("CC_")) && v.contains("zig"))
}
