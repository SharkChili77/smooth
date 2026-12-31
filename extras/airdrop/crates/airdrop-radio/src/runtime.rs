// SPDX-License-Identifier: GPL-2.0-only
// Modified for Smooth AirDrop, 2027-01-01. See NOTICE.md for provenance.
//! Runtime asset discovery for `nekodrop-radio-rtl.exe`, `awdld.exe`, and `wintun.dll`.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RuntimeAssets {
    pub root: PathBuf,
    pub radio_rtl: PathBuf,
    pub awdld: PathBuf,
    pub wintun: PathBuf,
}

impl RuntimeAssets {
    pub fn discover(explicit_dir: Option<&Path>) -> Result<Self, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(p) = explicit_dir {
            candidates.push(p.to_path_buf());
        }
        if let Some(env_dir) = std::env::var_os("NEKODROP_RUNTIME_DIR") {
            candidates.push(PathBuf::from(env_dir));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.to_path_buf());
            }
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("nekodrop"));
        }

        for root in candidates {
            let radio_rtl = root.join("radio").join("nekodrop-radio-rtl.exe");
            let awdld = root.join("awdl").join("awdld.exe");
            let wintun = root.join("awdl").join("wintun.dll");
            if radio_rtl.is_file() && awdld.is_file() && wintun.is_file() {
                return Ok(Self {
                    root,
                    radio_rtl,
                    awdld,
                    wintun,
                });
            }
        }

        Err("Missing NekoDrop RTL radio, awdld or Wintun runtime".into())
    }
}
