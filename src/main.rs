//! Massbit: pembersih sampah penyimpanan untuk Windows.

mod clean;
mod commands;
mod full;
mod lang;
mod report;
mod scan;
mod tui;
mod ui;

use std::env;
use std::path::PathBuf;

fn main() {
    lang::detect();
    let args: Vec<String> = env::args().skip(1).collect();
    let terminal = args.first().is_some_and(|a| a == "--terminal");
    if args.is_empty() || terminal {
        // Jika jendela gagal dibuka (misalnya driver grafis), pakai terminal.
        if !terminal {
            match ui::run() {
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
}
