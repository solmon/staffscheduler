fn main() {
    #[cfg(target_os = "linux")]
    ortools_rpath();
    tauri_build::build()
}

/// With the `cpsat` feature on Linux, embed the OR-Tools library directory as an RPATH so the
/// binary finds `libortools.so` at run time. The `cp_sat` crate tries to do this itself, but Cargo
/// ignores `rustc-link-arg` from a dependency's build script, so it has to happen here.
/// Same prefix discovery as `cp_sat`: `$ORTOOLS_PREFIX`, then the usual install locations.
#[cfg(target_os = "linux")]
fn ortools_rpath() {
    use std::path::PathBuf;

    println!("cargo:rerun-if-env-changed=ORTOOLS_PREFIX");
    if std::env::var_os("CARGO_FEATURE_CPSAT").is_none() {
        return;
    }
    let prefix = std::env::var_os("ORTOOLS_PREFIX")
        .map(PathBuf::from)
        .or_else(|| {
            [
                "/usr/local",
                "/usr",
                "/home/linuxbrew/.linuxbrew",
                "/opt/ortools",
            ]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.join("include/ortools/sat/cp_model.h").exists())
        });
    if let Some(prefix) = prefix {
        for dir in [prefix.join("lib"), prefix.join("lib64")] {
            if dir.exists() {
                println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
            }
        }
    }
}
