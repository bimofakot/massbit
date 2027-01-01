# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/), versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Unreleased]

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
