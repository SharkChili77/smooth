use std::path::PathBuf;

pub fn config_path() -> Option<PathBuf> {
    let dir = std::env::var_os("SMOOTH_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Smooth")))?;
    Some(dir.join("peripherals.json"))
}
