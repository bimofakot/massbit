//! Pemindai lokasi sampah yang sudah dikenal. Hanya membaca, tidak menghapus.

use std::fs;
use std::path::{Path, PathBuf};

/// Hasil hitung satu lokasi.
#[derive(Debug, Default, PartialEq)]
pub struct Total {
    pub bytes: u64,
    pub files: u64,
    /// Folder atau file yang gagal dibaca.
    pub failed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Aman,
    HatiHati,
    RisikoTinggi,
    Terkunci,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Aman => "Aman",
            Level::HatiHati => "Hati-hati",
            Level::RisikoTinggi => "Risiko tinggi",
            Level::Terkunci => "Terkunci",
        }
    }
}

#[derive(Clone)]
pub struct Target {
    pub level: Level,
    pub name: String,
    pub path: PathBuf,
    /// Jika diisi, hanya file berawalan ini (tanpa masuk ke subfolder).
    pub prefix: Option<&'static str>,
}

fn target(name: impl Into<String>, path: PathBuf) -> Target {
    Target {
        level: Level::Aman,
        name: name.into(),
        path,
        prefix: None,
    }
}

fn subdirs(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

/// Daftar lokasi berdasarkan folder AppData\Local dan folder Windows.
pub fn known_targets(local: &Path, windows: &Path, drives: &[PathBuf]) -> Vec<Target> {
    let mut list = vec![
        target("File sementara pengguna", local.join("Temp")),
        target("File sementara Windows", windows.join("Temp")),
        target(
            "Sisa unduhan Windows Update",
            windows.join("SoftwareDistribution/Download"),
        ),
        Target {
            level: Level::Aman,
            name: "Cache gambar mini".into(),
            path: local.join("Microsoft/Windows/Explorer"),
            prefix: Some("thumbcache_"),
        },
    ];
    for (browser, dir) in [
        ("Chrome", "Google/Chrome/User Data"),
        ("Edge", "Microsoft/Edge/User Data"),
    ] {
        for profile in subdirs(&local.join(dir)) {
            let label = profile.file_name().unwrap_or_default().to_string_lossy();
            for cache in ["Cache", "Code Cache"] {
                let name = format!("{browser} {cache} ({label})");
                list.push(target(name, profile.join(cache)));
            }
        }
    }
    for profile in subdirs(&local.join("Mozilla/Firefox/Profiles")) {
        list.push(target("Cache Firefox", profile.join("cache2")));
    }
    for drive in drives {
        let name = format!("Recycle Bin {}", drive.display());
        list.push(Target {
            level: Level::HatiHati,
            ..target(name, drive.join("$Recycle.Bin"))
        });
    }
    list.retain(|t| t.path.exists());
    list
}

/// Cache alat developer. Bisa diunduh ulang, tetapi butuh internet.
pub fn dev_targets(local: &Path, home: &Path) -> Vec<Target> {
    [
        ("Cache npm", local.join("npm-cache")),
        ("Cache pip", local.join("pip/Cache")),
        ("Cache Cargo", home.join(".cargo/registry/cache")),
        ("Sumber paket Cargo", home.join(".cargo/registry/src")),
        ("Cache Gradle", home.join(".gradle/caches")),
    ]
    .into_iter()
    .filter(|(_, path)| path.exists())
    .map(|(name, path)| Target {
        level: Level::HatiHati,
        ..target(name, path)
    })
    .collect()
}

/// Lokasi tambahan untuk mode Full: laporan error, log, dan cache shader.
pub fn full_targets(local: &Path, windows: &Path, program_data: &Path) -> Vec<Target> {
    [
        ("Crash dump aplikasi Windows", local.join("CrashDumps")),
        ("Crash dump Windows", windows.join("Minidump")),
        (
            "Laporan error Windows (pengguna)",
            local.join("Microsoft/Windows/WER"),
        ),
        (
            "Laporan error Windows (sistem)",
            program_data.join("Microsoft/Windows/WER"),
        ),
        ("Log pemasangan Windows", windows.join("Logs/CBS")),
        ("Log perbaikan Windows", windows.join("Logs/DISM")),
        ("Cache shader Windows", local.join("D3DSCache")),
        (
            "Cache shader Windows (NVIDIA)",
            local.join("NVIDIA/DXCache"),
        ),
        ("Cache shader Windows (AMD)", local.join("AMD/DxCache")),
    ]
    .into_iter()
    .filter(|(_, path)| path.exists())
    .map(|(name, path)| target(name, path))
    .collect()
}

/// Menghitung isi lokasi. Symlink dan junction tidak diikuti.
pub fn measure(t: &Target) -> Total {
    let mut total = Total::default();
    match fs::symlink_metadata(&t.path) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return total,
        Err(_) => {
            total.failed += 1;
            return total;
        }
    }
    let mut stack = vec![t.path.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            total.failed += 1;
            continue;
        };
        for entry in entries {
            let Ok((entry, meta)) = entry.and_then(|e| e.metadata().map(|m| (e, m))) else {
                total.failed += 1;
                continue;
            };
            let wanted = t
                .prefix
                .is_none_or_prefix(&entry.file_name().to_string_lossy());
            if meta.is_dir() && t.prefix.is_none() {
                stack.push(entry.path());
            } else if meta.is_file() && wanted {
                total.bytes += meta.len();
                total.files += 1;
            }
        }
    }
    total
}

trait PrefixFilter {
    fn is_none_or_prefix(&self, name: &str) -> bool;
}

impl PrefixFilter for Option<&str> {
    fn is_none_or_prefix(&self, name: &str) -> bool {
        match self {
            Some(p) => name.starts_with(p),
            None => true,
        }
    }
}

pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menghitung_subfolder_dan_awalan() {
        let root = std::env::temp_dir().join(format!("massbit-test-{}", std::process::id()));
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("thumbcache_1.db"), [0u8; 10]).unwrap();
        fs::write(root.join("sub/lain.txt"), [0u8; 5]).unwrap();

        let mut t = target("uji", root.clone());
        assert_eq!(measure(&t).bytes, 15);
        t.prefix = Some("thumbcache_");
        assert_eq!(measure(&t).bytes, 10);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recycle_bin_ditandai_hati_hati() {
        let root = std::env::temp_dir().join(format!("massbit-bin-{}", std::process::id()));
        fs::create_dir_all(root.join("$Recycle.Bin")).unwrap();
        let none = root.join("tidak-ada");

        let list = known_targets(&none, &none, std::slice::from_ref(&root));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].level, Level::HatiHati);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ukuran_mudah_dibaca() {
        assert_eq!(human(512), "512 B");
        assert_eq!(human(1536), "1.5 KB");
    }
}
