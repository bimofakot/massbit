//! Massbit: pembersih sampah penyimpanan untuk Windows.

mod scan;

use std::env;
use std::path::PathBuf;

fn main() {
    println!("Massbit v{} oleh massbimdev", env!("CARGO_PKG_VERSION"));
    println!("Memindai saja, tidak ada yang dihapus.\n");

    let (Some(local), Some(windows)) = (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot"))
    else {
        println!("Folder Windows tidak ditemukan. Jalankan di Windows 10 atau 11.");
        return;
    };

    let drives = [PathBuf::from("C:\\"), PathBuf::from("D:\\")];
    let mut safe = 0;
    let mut careful = 0;
    let mut failed = 0;
    let targets = scan::known_targets(&PathBuf::from(local), &PathBuf::from(windows), &drives);
    for t in targets {
        let result = scan::measure(&t);
        match t.level {
            scan::Level::Aman => safe += result.bytes,
            scan::Level::HatiHati => careful += result.bytes,
        }
        failed += result.failed;
        println!(
            "{:>10}  [{}] {} ({} file)\n            {}",
            scan::human(result.bytes),
            t.level.label(),
            t.name,
            result.files,
            t.path.display()
        );
    }
    println!("\nAman dibersihkan : {}", scan::human(safe));
    println!("Perlu dicek dulu : {}", scan::human(careful));
    if failed > 0 {
        println!("{failed} item tidak bisa dibaca. Sebagian butuh hak Administrator.");
    }
}
