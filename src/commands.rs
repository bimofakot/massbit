//! Perintah yang mengubah file. Semuanya minta konfirmasi.

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::clean;
use crate::report::{self, Report};
use crate::scan::{self, Level};

fn confirm(question: &str, word: &str) -> bool {
    print!("{question} Ketik {word} untuk lanjut: ");
    let mut answer = String::new();
    io::stdout().flush().is_ok()
        && io::stdin().read_line(&mut answer).is_ok()
        && answer.trim() == word
}

fn option(args: &[String], name: &str) -> String {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_default()
}

/// Mengembalikan false jika tidak ada perintah, agar pemindaian biasa jalan.
pub fn run(args: &[String]) -> bool {
    let Some(command) = args.first() else {
        return false;
    };
    let value = option(args, command);
    let result = match command.as_str() {
        "--bersihkan" => clean_safe(args),
        "--karantina" => quarantine(Path::new(&value)),
        "--pulihkan" => clean::restore(Path::new(&value)).map(|o| {
            println!("Dipulihkan: {}. Dilewati: {}.", o.files, o.skipped);
        }),
        "--kosongkan" => {
            if confirm("Isi sesi ini akan hilang permanen.", "HAPUS") {
                clean::purge(Path::new(&value))
            } else {
                Ok(())
            }
        }
        _ => return false,
    };
    if let Err(error) = result {
        println!("Gagal: {error}");
    }
    true
}

fn clean_safe(args: &[String]) -> io::Result<()> {
    let (Some(local), Some(windows)) = (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot"))
    else {
        return Err(io::Error::other("hanya berjalan di Windows"));
    };
    let mut targets = scan::known_targets(&PathBuf::from(local), &PathBuf::from(windows), &[]);
    targets.retain(|t| t.level == Level::Aman);
    for t in &targets {
        println!("{:>10}  {}", scan::human(scan::measure(t).bytes), t.name);
    }
    println!("File sementara yang berumur kurang dari 24 jam dilewati.");
    if !confirm("Lokasi di atas akan dihapus permanen.", "YA") {
        println!("Dibatalkan.");
        return Ok(());
    }
    let free_before = report::free_space();
    let rows = targets
        .iter()
        .map(|t| {
            let out = clean::delete_safe(t, t.name.starts_with("File sementara"));
            (t.name.clone(), out.files, out.bytes, out.skipped)
        })
        .collect();
    let report = Report {
        technician: option(args, "--teknisi"),
        customer: option(args, "--konsumen"),
        rows,
        free_before,
        free_after: report::free_space(),
    };
    println!("Selesai. Laporan: {}", report.save()?.display());
    Ok(())
}

fn quarantine(path: &Path) -> io::Result<()> {
    let path = clean::check(path)?;
    println!("[{}] {}", Level::RisikoTinggi.label(), path.display());
    if !confirm("File akan dipindah ke karantina.", "HAPUS") {
        println!("Dibatalkan.");
        return Ok(());
    }
    let session = clean::drive_root(&path)
        .join(clean::FOLDER)
        .join(report::now().1);
    let size = clean::quarantine(&path, &session)?;
    println!(
        "Dikarantina {}. Untuk memulihkan:\n  massbit --pulihkan \"{}\"",
        scan::human(size),
        session.display()
    );
    println!("Ruang disk baru lega setelah karantina dikosongkan.");
    Ok(())
}
