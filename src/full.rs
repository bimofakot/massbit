//! Penelusuran isi folder. Hanya membaca.

use std::fs::{self, Metadata};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Diisi true untuk membatalkan pemindaian.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

use crate::scan::Level;

#[derive(Debug, Default)]
pub struct Walk {
    pub files: Vec<(u64, PathBuf)>,
    pub failed: u64,
}

/// File sistem dikunci, selain itu dianggap data pribadi (risiko tinggi).
pub fn level_of(path: &Path) -> Level {
    const FOLDERS: [&str; 8] = [
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "system volume information",
        "boot",
        "efi",
        "recovery",
    ];
    const FILES: [&str; 3] = ["pagefile.sys", "hiberfil.sys", "swapfile.sys"];

    let top = path
        .components()
        .find_map(|c| match c {
            Component::Normal(n) => Some(n.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .unwrap_or_default();
    if FOLDERS.contains(&top.as_str()) || FILES.contains(&top.as_str()) {
        Level::Terkunci
    } else {
        Level::RisikoTinggi
    }
}

/// File awan (OneDrive dan sejenisnya) akan terunduh jika dibaca.
#[cfg(windows)]
fn is_cloud(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE_OR_RECALL: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000;
    meta.file_attributes() & OFFLINE_OR_RECALL != 0
}

#[cfg(not(windows))]
fn is_cloud(_meta: &Metadata) -> bool {
    false
}

/// Menelusuri folder tanpa mengikuti symlink atau junction.
pub fn walk(root: &Path, out: &mut Walk) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if CANCEL.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            out.failed += 1;
            continue;
        };
        for entry in entries {
            let Ok((entry, meta)) = entry.and_then(|e| e.metadata().map(|m| (e, m))) else {
                out.failed += 1;
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() && !is_cloud(&meta) {
                out.files.push((meta.len(), entry.path()));
                if out.files.len().is_multiple_of(50_000) {
                    eprintln!("... {} file dibaca", out.files.len());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_sistem_terkunci() {
        assert_eq!(
            level_of(Path::new("/Windows/System32/a.dll")),
            Level::Terkunci
        );
        assert_eq!(level_of(Path::new("/pagefile.sys")), Level::Terkunci);
        assert_eq!(
            level_of(Path::new("/Users/a/windows/foto.jpg")),
            Level::RisikoTinggi
        );
    }
}
