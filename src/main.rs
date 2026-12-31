//! Massbit: pembersih sampah penyimpanan untuk Windows.

/// Teks yang tampil saat aplikasi dijalankan.
fn banner() -> String {
    format!(
        "Massbit v{} oleh massbimdev\nMasih tahap awal: belum memindai atau menghapus apa pun.",
        env!("CARGO_PKG_VERSION")
    )
}

fn main() {
    println!("{}", banner());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_memuat_versi() {
        assert!(banner().contains(env!("CARGO_PKG_VERSION")));
    }
}
