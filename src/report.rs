//! Laporan HTML untuk konsumen.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::lang::tr;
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
        let files: u64 = self.rows.iter().map(|r| r.1).sum();
        let free = |v: Option<u64>| v.map_or("-".to_string(), human);
        let pc = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "-".into());
        let ram = memory();
        let held = quarantined();

        let mut info = vec![(tr("Komputer"), escape(&pc))];
        if let Some(ram) = ram {
            info.push(("RAM", human(ram)));
        }
        for (label, value) in [("Teknisi", &self.technician), ("Konsumen", &self.customer)] {
            if !value.is_empty() {
                info.push((tr(label), escape(value)));
            }
        }
        let info: String = info
            .iter()
            .map(|(label, value)| format!("<tr><th>{label}</th><td>{value}</td></tr>"))
            .collect();

        let mut tips = Vec::new();
        if disk_space().is_some_and(|(free, total)| free < total / 10) {
            tips.push(tr(
                "Disk C: hampir penuh. Pertimbangkan SSD yang lebih besar.",
            ));
        }
        if ram.is_some_and(|r| r < 7 * 1024 * 1024 * 1024) {
            tips.push(tr(
                "RAM kecil. Menambah RAM bisa membuat komputer lebih lancar.",
            ));
        }
        let tips: String = tips
            .iter()
            .map(|t| format!("<p class=\"tip\">{t}</p>"))
            .collect();

        let rows: String = self
            .rows
            .iter()
            .map(|(name, files, bytes, skipped)| {
                format!(
                    "<tr><td>{}</td><td>{files}</td><td>{}</td><td>{skipped}</td></tr>",
                    escape(tr(name)),
                    human(*bytes)
                )
            })
            .collect();

        format!(
            "<!doctype html><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Massbit</title><style>\
body{{font:16px system-ui,sans-serif;max-width:720px;margin:0 auto;padding:24px;color:#1c1e26}}\
header{{background:#ff4fa3;color:#fff;border-radius:16px;padding:24px;text-align:center}}\
.big{{font-size:48px;font-weight:700}}table{{width:100%;border-collapse:collapse;margin:16px 0}}\
td,th{{border-bottom:1px solid #eee;padding:8px;text-align:left}}\
.tip{{background:#fff4d6;border-radius:8px;padding:12px}}summary{{cursor:pointer;color:#d6277a}}\
</style><header><div>◆ MASSBIT · {title}</div><div class=\"big\">{freed}</div><div>{cleared}</div></header>\
<p>{time}</p><table>{info}\
<tr><th>{before}</th><td>{free_before}</td></tr><tr><th>{after}</th><td>{free_after}</td></tr>\
<tr><th>{removed}</th><td>{files}</td></tr><tr><th>{kept}</th><td>{held}</td></tr></table>{tips}\
<details><summary>{detail}</summary><table><tr><th>{place}</th><th>{count}</th><th>{size}</th>\
<th>{skip}</th></tr>{rows}</table><p>{note}</p></details>",
            title = tr("Laporan Bersih-Bersih"),
            freed = human(total),
            cleared = tr("ruang dibersihkan"),
            before = tr("Sisa ruang C: sebelum"),
            free_before = free(self.free_before),
            after = tr("Sisa ruang C: sesudah"),
            free_after = free(self.free_after),
            removed = tr("File dihapus"),
            kept = tr("Masih di karantina"),
            held = human(held),
            detail = tr("Lihat rincian"),
            place = tr("Lokasi"),
            count = tr("File"),
            size = tr("Ukuran"),
            skip = tr("Dilewati"),
            note = tr("File dilewati biasanya sedang dipakai, masih baru, atau butuh Administrator."),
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

/// Total ukuran file di folder karantina C: dan D:.
fn quarantined() -> u64 {
    ["C:\\", "D:\\"]
        .iter()
        .map(|d| PathBuf::from(d).join(crate::clean::FOLDER))
        .filter(|d| d.is_dir())
        .map(|d| {
            let mut walk = crate::full::Walk::default();
            crate::full::walk(&d, &mut walk);
            walk.files.iter().map(|f| f.0).sum::<u64>()
        })
        .sum()
}

/// Sisa dan total ruang drive C.
#[cfg(windows)]
fn disk_space() -> Option<(u64, u64)> {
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
    (ok != 0).then_some((available, total))
}

#[cfg(not(windows))]
fn disk_space() -> Option<(u64, u64)> {
    None
}

pub fn free_space() -> Option<u64> {
    disk_space().map(|(free, _)| free)
}

#[cfg(windows)]
fn memory() -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        length: u32,
        load: u32,
        total_physical: u64,
        rest: [u64; 6],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status {
        length: std::mem::size_of::<Status>() as u32,
        ..Status::default()
    };
    // SAFETY: tata letak sama dengan MEMORYSTATUSEX dan length sudah diisi.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.total_physical)
}

#[cfg(not(windows))]
fn memory() -> Option<u64> {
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
