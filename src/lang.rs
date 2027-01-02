//! Dua bahasa. Teks Indonesia menjadi kunci, Inggris dari tabel.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

const TABLE: &[(&str, &str)] = &[
    ("Komputer", "Computer"),
    ("Teknisi", "Technician"),
    ("Konsumen", "Customer"),
    (
        "Disk C: hampir penuh. Pertimbangkan SSD yang lebih besar.",
        "Drive C: is almost full. Consider a larger SSD.",
    ),
    (
        "RAM kecil. Menambah RAM bisa membuat komputer lebih lancar.",
        "Low RAM. Adding memory can make this computer smoother.",
    ),
    ("Laporan Bersih-Bersih", "Cleanup Report"),
    ("ruang dibersihkan", "space cleared"),
    ("Sisa ruang C: sebelum", "Free space on C: before"),
    ("Sisa ruang C: sesudah", "Free space on C: after"),
    ("File dihapus", "Files deleted"),
    ("Masih di karantina", "Still in quarantine"),
    ("Lihat rincian", "Show details"),
    ("File", "Files"),
    ("Dilewati", "Skipped"),
    (
        "File dilewati biasanya sedang dipakai, masih baru, atau butuh Administrator.",
        "Skipped files are usually in use, too new, or need Administrator.",
    ),
    ("[T] Teknisi", "[T] Technician"),
    ("[K] Konsumen", "[K] Customer"),
    ("Bersihkan", "Clean"),
    ("Karantina", "Quarantine"),
    ("Laporan", "Reports"),
    ("Semua", "All"),
    ("Sementara", "Temporary"),
    ("Kategori", "Categories"),
    ("Temuan", "Findings"),
    ("Lokasi", "Location"),
    ("Ukuran", "Size"),
    ("Tingkat", "Level"),
    ("Detail", "Details"),
    ("Konfirmasi", "Confirm"),
    ("Aman", "Safe"),
    ("Hati-hati", "Careful"),
    ("Risiko tinggi", "High risk"),
    ("Terkunci", "Locked"),
    ("File sementara pengguna", "User temporary files"),
    ("File sementara Windows", "Windows temporary files"),
    ("Sisa unduhan Windows Update", "Windows Update downloads"),
    ("Cache gambar mini", "Thumbnail cache"),
    ("Crash dump aplikasi Windows", "Windows app crash dumps"),
    ("Crash dump Windows", "Windows crash dumps"),
    (
        "Laporan error Windows (pengguna)",
        "Windows error reports (user)",
    ),
    (
        "Laporan error Windows (sistem)",
        "Windows error reports (system)",
    ),
    ("Log pemasangan Windows", "Windows setup logs"),
    ("Log perbaikan Windows", "Windows repair logs"),
    ("Cache shader Windows", "Windows shader cache"),
    (
        "Cache shader Windows (NVIDIA)",
        "Windows shader cache (NVIDIA)",
    ),
    ("Cache shader Windows (AMD)", "Windows shader cache (AMD)"),
    ("Sumber paket Cargo", "Cargo package sources"),
    ("Memindai...", "Scanning..."),
    ("Membersihkan...", "Cleaning..."),
    ("Pemindaian selesai.", "Scan finished."),
    (
        "Memindai seluruh drive... (Esc batal)",
        "Scanning all drives... (Esc cancels)",
    ),
    ("Berhasil.", "Done."),
    ("Gagal", "Failed"),
    ("Ditolak", "Refused"),
    ("Dipulihkan", "Restored"),
    ("dilewati", "skipped"),
    ("file ditampilkan", "files shown"),
    ("file", "files"),
    ("tidak terbaca", "unreadable"),
    ("Akan lega", "Will free"),
    ("Selesai. Laporan", "Done. Report"),
    ("Selesai, tetapi", "Done, but"),
    ("Laporan tidak bisa dibuka.", "Cannot open the report."),
    (
        "Hanya kategori Aman yang bisa dibersihkan dari sini.",
        "Only Safe items can be cleaned here.",
    ),
    ("[P] Pindai", "[P] Scan"),
    ("[B] Bersihkan", "[B] Clean"),
    ("[Enter] Pulihkan", "[Enter] Restore"),
    ("[H] Hapus", "[H] Delete"),
    ("[Enter] Buka", "[Enter] Open"),
    ("[R] Muat ulang", "[R] Reload"),
    ("cari", "search"),
    ("Keluar", "Quit"),
    ("Sesi karantina", "Quarantine sessions"),
    ("Laporan tersimpan", "Saved reports"),
    ("akan dihapus PERMANEN.", "will be PERMANENTLY deleted."),
    ("Tutup browser dulu.", "Close your browsers first."),
    ("Hapus PERMANEN sesi", "PERMANENTLY delete session"),
    ("Pindahkan ke karantina", "Move to quarantine"),
    ("Ketik", "Type"),
    ("lalu Enter (Esc batal)", "then Enter (Esc cancels)"),
];

fn english(text: &str) -> &str {
    TABLE
        .iter()
        .find(|(id, _)| *id == text)
        .map_or(text, |&(_, en)| en)
}

/// Terjemahan sesuai bahasa aktif. Teks yang tidak dikenal dikembalikan apa adanya.
pub fn tr(text: &str) -> &str {
    if ENGLISH.load(Ordering::Relaxed) {
        english(text)
    } else {
        text
    }
}

pub fn toggle() {
    ENGLISH.fetch_xor(true, Ordering::Relaxed);
}

/// Ikuti bahasa Windows: selain Indonesia memakai Inggris.
#[cfg(windows)]
pub fn detect() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: fungsi tanpa argumen yang hanya membaca pengaturan.
    let id = unsafe { GetUserDefaultUILanguage() };
    ENGLISH.store(id & 0x3ff != 0x21, Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn detect() {}

pub fn english_on() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Teks jendela: Indonesia santai atau Inggris.
pub fn t(id: &'static str, en: &'static str) -> &'static str {
    if english_on() {
        en
    } else {
        id
    }
}

/// `format!` dwibahasa.
macro_rules! tf {
    ($id:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english_on() {
            format!($en $(, $arg)*)
        } else {
            format!($id $(, $arg)*)
        }
    };
}
pub(crate) use tf;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terjemahan_dan_teks_asing() {
        assert_eq!(english("Aman"), "Safe");
        assert_eq!(english("Chrome Cache"), "Chrome Cache");
    }
}
