//! Hapus kategori aman, karantina, dan pemulihan.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::full::{self, Walk};
use crate::scan::{Level, Target};

pub const FOLDER: &str = "MassbitKarantina";
const MANIFEST: &str = "manifest.tsv";

#[derive(Debug, Default)]
pub struct Outcome {
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn is_recent(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age < Duration::from_secs(24 * 60 * 60))
}

/// Hapus permanen isi lokasi berlevel Aman. Folder dibiarkan.
/// `keep_recent` melewati file yang berubah dalam 24 jam terakhir.
pub fn delete_safe(target: &Target, keep_recent: bool) -> Outcome {
    delete_safe_except(target, keep_recent, &HashSet::new())
}

/// Sama seperti `delete_safe`, tetapi file di `keep` tidak disentuh.
pub fn delete_safe_except(target: &Target, keep_recent: bool, keep: &HashSet<PathBuf>) -> Outcome {
    let mut out = Outcome::default();
    if target.level != Level::Aman || !is_real_dir(&target.path) {
        return out;
    }
    let mut walk = Walk::default();
    full::walk(&target.path, &mut walk);
    out.skipped = walk.failed;
    for (size, path) in walk.files {
        if keep.contains(&path) {
            continue;
        }
        if let Some(prefix) = target.prefix {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.parent() != Some(target.path.as_path()) || !name.starts_with(prefix) {
                continue;
            }
        }
        if (keep_recent && is_recent(&path)) || fs::remove_file(&path).is_err() {
            out.skipped += 1;
        } else {
            out.files += 1;
            out.bytes += size;
        }
    }
    out
}

fn refuse(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, reason.to_string())
}

/// Memastikan file boleh dikarantina dan mengembalikan path lengkapnya.
pub fn check(path: &Path) -> io::Result<PathBuf> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(refuse("hanya file biasa yang bisa dikarantina"));
    }
    let full_path = fs::canonicalize(path)?;
    if full::level_of(&full_path) == Level::Terkunci {
        return Err(refuse("file sistem terkunci"));
    }
    if full_path.components().any(|c| c.as_os_str() == FOLDER) {
        return Err(refuse("file sudah ada di karantina"));
    }
    Ok(full_path)
}

/// Akar drive tempat file berada, agar pemindahan tidak menyalin antar drive.
pub fn drive_root(path: &Path) -> PathBuf {
    path.components()
        .take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        .collect()
}

const GUIDE: &str = "Karantina Massbit.\r\nUntuk memulihkan manual: buka manifest.tsv.\r\nKolom 1 adalah nama file di folder ini, kolom 2 lokasi asalnya.\r\nPindahkan file ke lokasi asal dan ubah namanya kembali.\r\n";

/// Memindahkan satu file (sudah lolos `check`) ke folder sesi.
pub fn quarantine(path: &Path, session: &Path) -> io::Result<u64> {
    let size = fs::metadata(path)?.len();
    let (Some(original), Some(name)) = (path.to_str(), path.file_name().and_then(|n| n.to_str()))
    else {
        return Err(refuse("nama file tidak didukung"));
    };
    fs::create_dir_all(session)?;
    fs::write(session.join("BACA-SAYA.txt"), GUIDE)?;
    let mut manifest = OpenOptions::new()
        .create(true)
        .append(true)
        .open(session.join(MANIFEST))?;
    let mut number = 1;
    while session.join(format!("{number}_{name}")).exists() {
        number += 1;
    }
    let stored = format!("{number}_{name}");
    // Catat dulu, baru pindahkan, supaya asal file tidak pernah hilang.
    writeln!(manifest, "{stored}\t{original}\t{size}")?;
    manifest.sync_all()?;
    fs::rename(path, session.join(stored))?;
    Ok(size)
}

/// Mengarantina banyak file sekaligus. Semua asal file dicatat dulu, baru dipindahkan.
pub fn quarantine_many(paths: &[PathBuf], session: &Path) -> io::Result<Outcome> {
    let mut out = Outcome::default();
    fs::create_dir_all(session)?;
    fs::write(session.join("BACA-SAYA.txt"), GUIDE)?;
    let mut manifest = OpenOptions::new()
        .create(true)
        .append(true)
        .open(session.join(MANIFEST))?;
    let mut moves = Vec::new();
    let mut number = 0;
    for path in paths {
        let Ok(full_path) = check(path) else {
            out.skipped += 1;
            continue;
        };
        let size = fs::metadata(&full_path)?.len();
        let (Some(original), Some(name)) = (
            full_path.to_str(),
            full_path.file_name().and_then(|n| n.to_str()),
        ) else {
            out.skipped += 1;
            continue;
        };
        let stored = loop {
            number += 1;
            let stored = format!("{number}_{name}");
            if !session.join(&stored).exists() {
                break stored;
            }
        };
        writeln!(manifest, "{stored}\t{original}\t{size}")?;
        moves.push((full_path, session.join(stored), size));
    }
    manifest.sync_all()?;
    for (from, to, size) in moves {
        if fs::rename(from, to).is_ok() {
            out.files += 1;
            out.bytes += size;
        } else {
            out.skipped += 1;
        }
    }
    Ok(out)
}

/// Mengembalikan isi sesi. File yang sudah ada di lokasi asal tidak ditimpa.
pub fn restore(session: &Path) -> io::Result<Outcome> {
    let mut out = Outcome::default();
    for line in fs::read_to_string(session.join(MANIFEST))?.lines() {
        let mut parts = line.split('\t');
        let (Some(stored), Some(original)) = (parts.next(), parts.next()) else {
            continue;
        };
        let from = session.join(stored);
        let to = Path::new(original);
        let plain_name = Path::new(stored).file_name() == Some(stored.as_ref());
        if !plain_name || !from.is_file() || to.exists() || full::level_of(to) == Level::Terkunci {
            out.skipped += 1;
            continue;
        }
        let moved = to
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::rename(&from, to));
        match moved {
            Ok(()) => out.files += 1,
            Err(_) => out.skipped += 1,
        }
    }
    Ok(out)
}

/// Hapus permanen satu sesi karantina.
pub fn purge(session: &Path) -> io::Result<()> {
    let full_path = fs::canonicalize(session)?;
    let inside = full_path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == FOLDER);
    if !inside || !is_real_dir(session) || !full_path.join(MANIFEST).is_file() {
        return Err(refuse("bukan folder sesi karantina Massbit"));
    }
    fs::remove_dir_all(full_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("massbit-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn karantina_lalu_pulih_tanpa_menimpa() {
        let root = temp("karantina");
        let file = root.join("data.txt");
        fs::write(&file, "asli").unwrap();
        let session = root.join(FOLDER).join("sesi");
        let path = check(&file).unwrap();

        quarantine(&path, &session).unwrap();
        assert!(!file.exists());

        fs::write(&file, "baru").unwrap();
        assert_eq!(restore(&session).unwrap().skipped, 1);
        assert_eq!(fs::read_to_string(&file).unwrap(), "baru");

        fs::remove_file(&file).unwrap();
        assert_eq!(restore(&session).unwrap().files, 1);
        assert_eq!(fs::read_to_string(&file).unwrap(), "asli");

        assert!(purge(&root).is_err());
        purge(&session).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn karantina_banyak_file_bisa_dipulihkan() {
        let root = temp("banyak");
        let files = [root.join("a.txt"), root.join("b.txt")];
        for file in &files {
            fs::write(file, "isi").unwrap();
        }
        let session = root.join(FOLDER).join("sesi");
        assert_eq!(quarantine_many(&files, &session).unwrap().files, 2);
        assert!(files.iter().all(|f| !f.exists()));
        assert_eq!(restore(&session).unwrap().files, 2);
        assert!(files.iter().all(|f| f.exists()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hanya_level_aman_yang_dihapus() {
        let root = temp("aman");
        fs::write(root.join("a.tmp"), "x").unwrap();
        let mut target = Target {
            level: Level::HatiHati,
            name: "uji".into(),
            path: root.clone(),
            prefix: None,
        };
        assert_eq!(delete_safe(&target, false).files, 0);
        target.level = Level::Aman;
        assert_eq!(delete_safe(&target, true).files, 0);
        assert_eq!(delete_safe(&target, false).files, 1);
        fs::remove_dir_all(root).unwrap();
    }
}
