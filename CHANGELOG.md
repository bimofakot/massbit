# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/), versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Unreleased]

### Added
- Mode Fast cleanup dan Full cleanup di jendela.
- Full: crash dump, laporan error, log Windows, cache shader, dan pembersihan update lama lewat DISM.

### Changed
- Pemindaian lebih ringan: tiap lokasi sampah cukup dibaca sekali.
- Huruf lebih besar (isi 16, judul 24), baris setinggi 32, jendela awal 1100x700, dan menu berubah jadi ikon di jendela sempit.
- Tampilan Bersih-bersih dibagi jadi kartu kategori dan tabel file (Nama, Folder, Diubah, Ukuran); di jendela sempit, kategori dibuka ke layar daftar file dengan tombol kembali. Tiap lokasi bisa dibuka atau ditutup daftar filenya. Hanya tabel yang digulir.

### Removed
- Halaman File gede, tab File besar di terminal, serta opsi `--penuh` dan `--ganda`. Massbit fokus membersihkan sampah, bukan menyisir seluruh disk.

## [0.0.2] - 2027-01-02

### Added
- Jendela baru yang lebih halus: sakelar, kartu, dan bahasa santai.
- Pilih per file sebelum dibersihkan; halaman File gede, Balikin file, dan Riwayat.
- Cache alat developer bisa dibersihkan lewat karantina.

### Changed
- Recycle Bin dibaca lewat Windows; yang dipilih dihapus permanen.
- Tidak ada yang tercentang otomatis setelah pindai.
- Rilis hanya jalan jika format, clippy, test, dan audit lolos.

### Removed
- Jendela lama yang meniru terminal (mode `--terminal` tetap ada).

## [0.0.1] - 2027-01-01

### Added
- Info Properties, ikon .exe, pemeriksaan `cargo audit`, dan rilis dan tag otomatis saat versi baru masuk `main`.
- Logo pembuka, animasi (matikan dengan `M`), ikon jendela, dan konsol tersembunyi.
- Laporan HTML baru: info PC, karantina, saran, nama teknisi dan konsumen, dwibahasa.
- Bahasa Indonesia dan Inggris di tampilan (tombol `L`), mengikuti bahasa Windows.
- Tab Karantina, Laporan, dan File besar, pencarian, serta batal memindai.
- Jendela sendiri dengan font bawaan; mode terminal lewat `--terminal`.
- Tampilan terminal interaktif (keyboard dan mouse) bertema pink.
- Bersihkan kategori aman (`--bersihkan`) dengan konfirmasi dan laporan HTML.
- Karantina, pemulihan, dan pengosongan karantina.
- Cache alat developer (npm, pip, Cargo, Gradle).
- Pemindaian penuh: file besar (`--penuh`) dan file ganda (`--ganda`).
- Tingkat Risiko tinggi dan Terkunci.
- Kerangka proyek Rust, dokumen dasar, dan pemeriksaan otomatis.
- Pemindaian file sementara, cache browser, dan cache gambar mini (hanya membaca).
- Pemindaian sisa Windows Update dan Recycle Bin drive C dan D.
- Tingkat keamanan Aman dan Hati-hati.

### Changed
- CI menjalankan semua pemeriksaan sampai selesai dan merangkum error di job summary.
