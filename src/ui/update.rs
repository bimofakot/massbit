//! Pembersihan update lama memakai DISM bawaan Windows (butuh Administrator).

use std::process::Command;

use crate::lang::{t, tf};

const SCRIPT: &str = "$ErrorActionPreference='Stop'; \
    $p = Start-Process dism.exe -ArgumentList '/Online','/Cleanup-Image','/StartComponentCleanup' \
    -Verb RunAs -Wait -PassThru; exit $p.ExitCode";

/// Menunggu DISM selesai, lalu mengembalikan pesan untuk ditampilkan.
pub fn clean() -> String {
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command", SCRIPT])
        .status();
    match status {
        Ok(s) if s.success() => t("Update lama sudah dibersihkan.", "Old updates cleaned.").into(),
        Ok(_) => t(
            "Batal atau gagal. Izinkan akses Administrator lalu coba lagi.",
            "Cancelled or failed. Allow Administrator access and try again.",
        )
        .into(),
        Err(error) => tf!("Gagal: {}", "Failed: {}", error),
    }
}
