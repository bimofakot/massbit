//! Pemindaian penuh: file besar dan file ganda. Hanya membaca.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::hash::Hasher;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Diisi true untuk membatalkan pemindaian.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

use crate::scan::Level;

pub const BIG: u64 = 100 * 1024 * 1024;
const MIN_DUPLICATE: u64 = 1024 * 1024;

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

pub fn biggest(files: &[(u64, PathBuf)], limit: usize) -> Vec<&(u64, PathBuf)> {
    let mut big: Vec<_> = files.iter().filter(|f| f.0 >= BIG).collect();
    big.sort_by_key(|f| std::cmp::Reverse(f.0));
    big.truncate(limit);
    big
}

fn hash(path: &Path, limit: u64) -> io::Result<u64> {
    let mut file = File::open(path)?.take(limit);
    let mut buffer = vec![0u8; 64 * 1024];
    let mut hasher = DefaultHasher::new();
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(hasher.finish());
        }
        hasher.write(&buffer[..n]);
    }
}

fn split_by_hash(group: Vec<PathBuf>, limit: u64) -> Vec<Vec<PathBuf>> {
    let mut map: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for path in group {
        if let Ok(h) = hash(&path, limit) {
            map.entry(h).or_default().push(path);
        }
    }
    map.into_values().filter(|g| g.len() > 1).collect()
}

/// Kelompok file yang isinya sama, di luar folder terkunci.
/// Sebelum menghapus (tahap 2), isi wajib dicocokkan lagi byte demi byte.
pub fn duplicates(files: &[(u64, PathBuf)]) -> Vec<(u64, Vec<PathBuf>)> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (size, path) in files {
        if *size >= MIN_DUPLICATE && level_of(path) != Level::Terkunci {
            by_size.entry(*size).or_default().push(path.clone());
        }
    }
    let mut result = Vec::new();
    for (size, group) in by_size.into_iter().filter(|(_, g)| g.len() > 1) {
        for partial in split_by_hash(group, 64 * 1024) {
            for full in split_by_hash(partial, u64::MAX) {
                result.push((size, full));
            }
        }
    }
    result.sort_by_key(|(size, g)| std::cmp::Reverse(size * (g.len() as u64 - 1)));
    result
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

    #[test]
    fn menemukan_file_ganda() {
        let root = std::env::temp_dir().join(format!("massbit-ganda-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let size = MIN_DUPLICATE as usize;
        fs::write(root.join("a"), vec![1u8; size]).unwrap();
        fs::write(root.join("b"), vec![1u8; size]).unwrap();
        fs::write(root.join("c"), vec![2u8; size]).unwrap();

        let mut out = Walk::default();
        walk(&root, &mut out);
        // Folder sementara di Windows ada di bawah Users, jadi tidak terkunci.
        let groups = duplicates(&out.files);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].1.len(), 2);

        fs::remove_dir_all(root).unwrap();
    }
}
