//! Laporan HTML untuk konsumen.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::scan::human;

pub struct Report {
    pub technician: String,
    pub customer: String,
    /// Nama lokasi, jumlah file, ukuran, jumlah dilewati.
    pub rows: Vec<(String, u64, u64, u64)>,
    pub free_before: Option<u64>,
    pub free_after: Option<u64>,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Folder laporan: sebelah .exe, lalu Documents.
pub fn folders() -> Vec<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("Laporan")));
    let documents =
        std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents/Massbit/Laporan"));
    [beside, documents].into_iter().flatten().collect()
}

impl Report {
    pub fn html(&self, time: &str) -> String {
        let total: u64 = self.rows.iter().map(|r| r.2).sum();
        let free = |v: Option<u64>| v.map_or("-".to_string(), human);
        let mut people = String::new();
        for (label, value) in [("Teknisi", &self.technician), ("Konsumen", &self.customer)] {
            if !value.is_empty() {
                people += &format!("<p>{label}: {}</p>", escape(value));
            }
        }
        let rows: String = self
            .rows
            .iter()
            .map(|(name, files, bytes, skipped)| {
                format!(
                    "<tr><td>{}</td><td>{files}</td><td>{}</td><td>{skipped}</td></tr>",
                    escape(name),
                    human(*bytes)
                )
            })
            .collect();
        format!(
            "<!doctype html><html lang=\"id\"><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Laporan Massbit</title><style>\
body{{font:16px system-ui,sans-serif;max-width:720px;margin:32px auto;padding:0 16px;color:#1c1e26}}\
h1{{color:#d6277a}}.big{{font-size:40px;font-weight:700;color:#d6277a}}\
table{{width:100%;border-collapse:collapse}}td,th{{border-bottom:1px solid #ddd;padding:8px;text-align:left}}\
</style><h1>Massbit: Laporan Bersih-Bersih</h1><p>{time}</p>{people}\
<p>Ruang yang dibersihkan</p><p class=\"big\">{}</p>\
<p>Sisa ruang C: sebelum {} dan sesudah {}</p>\
<details open><summary>Rincian</summary><table>\
<tr><th>Lokasi</th><th>File dihapus</th><th>Ukuran</th><th>Dilewati</th></tr>{rows}</table></details>\
<p>File dilewati biasanya sedang dipakai, masih baru, atau butuh hak Administrator.</p></html>",
            human(total),
            free(self.free_before),
            free(self.free_after)
        )
    }

    /// Simpan di folder Laporan sebelah .exe, atau di Documents.
    pub fn save(&self) -> io::Result<PathBuf> {
        let (time, stamp) = now();
        let name = format!("massbit_{stamp}.html");
        for dir in folders() {
            let path = dir.join(&name);
            if fs::create_dir_all(&dir).is_ok() && fs::write(&path, self.html(&time)).is_ok() {
                return Ok(path);
            }
        }
        Err(io::Error::other("laporan tidak bisa disimpan"))
    }
}

/// Waktu lokal untuk dibaca, dan cap untuk nama file.
#[cfg(windows)]
pub fn now() -> (String, String) {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut t = SystemTime::default();
    // SAFETY: pointer valid ke struktur dengan tata letak SYSTEMTIME.
    unsafe { GetLocalTime(&mut t) };
    (
        format!(
            "{:02}-{:02}-{} {:02}:{:02}",
            t.day, t.month, t.year, t.hour, t.minute
        ),
        format!(
            "{}{:02}{:02}-{:02}{:02}{:02}",
            t.year, t.month, t.day, t.hour, t.minute, t.second
        ),
    )
}

#[cfg(not(windows))]
pub fn now() -> (String, String) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (seconds.to_string(), seconds.to_string())
}

#[cfg(windows)]
pub fn free_space() -> Option<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let dir: Vec<u16> = "C:\\\0".encode_utf16().collect();
    let (mut available, mut total, mut free) = (0, 0, 0);
    // SAFETY: string diakhiri nol dan ketiga pointer valid.
    let ok = unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), &mut available, &mut total, &mut free) };
    (ok != 0).then_some(available)
}

#[cfg(not(windows))]
pub fn free_space() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nama_di_laporan_diamankan() {
        let report = Report {
            technician: String::new(),
            customer: "<b>".into(),
            rows: Vec::new(),
            free_before: None,
            free_after: None,
        };
        let html = report.html("x");
        assert!(html.contains("&lt;b&gt;"));
        assert!(!html.contains("Teknisi"));
    }
}
