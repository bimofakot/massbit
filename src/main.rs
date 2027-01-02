//! Massbit: pembersih sampah penyimpanan untuk Windows.

mod clean;
mod commands;
mod full;
mod lang;
mod report;
mod scan;
mod tui;
mod ui;
mod window;

use std::env;
use std::path::PathBuf;

fn main() {
    lang::detect();
    let args: Vec<String> = env::args().skip(1).collect();
    let terminal = args.first().is_some_and(|a| a == "--terminal");
    // Jendela baru masih diuji; yang lama tetap jadi bawaan.
    if args.first().is_some_and(|a| a == "--baru") {
        if let Err(error) = ui::run() {
            println!("Jendela gagal dibuka: {error}");
        }
        return;
    }
    if args.is_empty() || terminal {
        // Jika jendela gagal dibuka (misalnya driver grafis), pakai terminal.
        if !terminal {
            match window::run() {
                Ok(()) => return,
                Err(error) => println!("Jendela gagal dibuka: {error}"),
            }
        }
        if let Err(error) = tui::run() {
            println!("Tampilan gagal dibuka: {error}");
        }
        return;
    }
    if commands::run(&args) {
        return;
    }

    println!("Massbit v{} oleh massbimdev", env!("CARGO_PKG_VERSION"));
    println!("Mode pindai, tidak ada yang dihapus.\n");

    let (Some(local), Some(windows)) = (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot"))
    else {
        println!("Folder Windows tidak ditemukan. Jalankan di Windows 10 atau 11.");
        return;
    };

    let drives = [PathBuf::from("C:\\"), PathBuf::from("D:\\")];
    let mut safe = 0;
    let mut careful = 0;
    let mut failed = 0;
    let local = PathBuf::from(local);
    let mut targets = scan::known_targets(&local, &PathBuf::from(windows), &drives);
    if let Some(home) = env::var_os("USERPROFILE") {
        targets.extend(scan::dev_targets(&local, &PathBuf::from(home)));
    }
    for t in targets {
        let result = scan::measure(&t);
        match t.level {
            scan::Level::Aman => safe += result.bytes,
            _ => careful += result.bytes,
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

    let find_duplicates = args.iter().any(|a| a == "--ganda");
    if find_duplicates || args.iter().any(|a| a == "--penuh") {
        scan_drives(&drives, find_duplicates);
    } else {
        println!("\nTambahkan --penuh (file besar) atau --ganda (file besar dan ganda).");
    }
}

fn scan_drives(drives: &[PathBuf], find_duplicates: bool) {
    println!("\nMemindai seluruh drive, bisa lama di HDD. Ctrl+C untuk batal.");
    let mut walk = full::Walk::default();
    for drive in drives.iter().filter(|d| d.exists()) {
        full::walk(drive, &mut walk);
    }

    println!("\n30 file terbesar (minimal {}):", scan::human(full::BIG));
    for (size, path) in full::biggest(&walk.files, 30) {
        println!(
            "{:>10}  [{}] {}",
            scan::human(*size),
            full::level_of(path).label(),
            path.display()
        );
    }

    if find_duplicates {
        println!("\nMencari file ganda...");
        for (size, group) in full::duplicates(&walk.files).into_iter().take(30) {
            println!("\n{} x {} file:", scan::human(size), group.len());
            for path in group {
                println!("    {}", path.display());
            }
        }
    }
    println!("\n{} item tidak bisa dibaca.", walk.failed);
}
