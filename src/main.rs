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

    let mut total = 0;
    let mut failed = 0;
    for t in scan::known_targets(&PathBuf::from(local), &PathBuf::from(windows)) {
        let result = scan::measure(&t);
        total += result.bytes;
        failed += result.failed;
        println!(
            "{:>10}  {} ({} file)\n            {}",
            scan::human(result.bytes),
            t.name,
            result.files,
            t.path.display()
        );
    }
    println!("\nTotal ditemukan: {}", scan::human(total));
    if failed > 0 {
        println!("{failed} item tidak bisa dibaca. Sebagian butuh hak Administrator.");
    }
}
