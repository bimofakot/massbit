//! Nama asli isi Recycle Bin. Windows menyimpan isi file sebagai `$R...`
//! dan keterangannya (termasuk nama asli) sebagai `$I...` di folder yang sama.

use std::fs;
use std::path::{Path, PathBuf};

/// Pasangan `$I` dari sebuah file di dalam `$R...`, beserta sisa path di dalamnya.
pub fn info_of(path: &Path) -> Option<(PathBuf, PathBuf)> {
    for entry in path.ancestors() {
        let name = entry.file_name()?.to_string_lossy();
        if let Some(rest) = name
            .strip_prefix("$R")
            .filter(|r| !r.eq_ignore_ascii_case("ecycle.Bin"))
        {
            let info = entry.with_file_name(format!("$I{rest}"));
            return Some((info, path.strip_prefix(entry).ok()?.to_path_buf()));
        }
    }
    None
}

/// Lokasi asal yang tercatat di file `$I` (versi 1: Windows lama, versi 2: Windows 10/11).
fn original(data: &[u8]) -> Option<String> {
    let start = match data.first()? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let units: Vec<u16> = data
        .get(start..)?
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
}

/// Nama yang mudah dikenali untuk sebuah file di daftar.
pub fn label(path: &Path) -> String {
    let plain = || {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    let Some((info, inside)) = info_of(path) else {
        return plain();
    };
    let Some(from) = fs::read(info).ok().and_then(|d| original(&d)) else {
        return plain();
    };
    let name = from.rsplit(['\\', '/']).next().unwrap_or(&from);
    if inside.as_os_str().is_empty() {
        name.to_string()
    } else {
        format!("{name} › {}", inside.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nama_asli_dibaca_dari_info() {
        let mut data = vec![0u8; 28];
        data[0] = 2;
        data.extend(
            "C:\\a\\foto.jpg\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        assert_eq!(original(&data).as_deref(), Some("C:\\a\\foto.jpg"));
        let (info, inside) = info_of(Path::new("x/$Recycle.Bin/s/$RAB/c.txt")).unwrap();
        assert_eq!(info, Path::new("x/$Recycle.Bin/s/$IAB"));
        assert_eq!(inside, Path::new("c.txt"));
        assert!(info_of(Path::new("x/$Recycle.Bin/s/$IAB")).is_none());
    }
}
