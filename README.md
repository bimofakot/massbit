# Massbit

Pembersih sampah penyimpanan untuk Windows 10/11 (64-bit), dibuat oleh **massbimdev** ([@bimofakot](https://github.com/bimofakot)).

> **Status: versi awal (`0.0.x`).** Coba di komputer sendiri dulu sebelum dipakai di komputer konsumen.

*English: a storage junk cleaner for Windows, in early development.*

## Fitur
- Pindai dulu, baru bersihkan, dengan konfirmasi
- Tingkat keamanan: Aman, Hati-hati, Risiko tinggi, Terkunci
- Karantina yang bisa dikembalikan
- Laporan HTML yang mudah dipahami
- Bahasa Indonesia dan Inggris

## Unduh
Ambil `massbit.exe` dari halaman [Releases](https://github.com/bimofakot/massbit/releases), lalu cocokkan hash-nya:

```powershell
Get-FileHash .\massbit.exe -Algorithm SHA256
```

File belum ditandatangani, jadi Windows SmartScreen bisa menampilkan peringatan.

## Tampilan
Jalankan tanpa opsi untuk membuka jendela Massbit, atau `--terminal` untuk tampilan di terminal.

1. Tunggu pemindaian, lalu pilih sendiri yang mau dibersihkan (tidak ada yang tercentang otomatis).
2. Buka kategori untuk memilih per file.
3. Klik **Gas bersihin**, lalu konfirmasi.

| Isi | Yang terjadi |
|---|---|
| Aman | Dihapus permanen |
| Recycle Bin | Dihapus permanen |
| Cache developer dan File gede | Dikarantina, bisa dipulihkan di **Balikin file** |

## Perintah
| Perintah | Fungsi |
|---|---|
| `--bersihkan` | Hapus permanen kategori Aman, lalu buat laporan. Opsi: `--teknisi`, `--konsumen` |
| `--karantina <file>` | Pindahkan satu file ke karantina |
| `--pulihkan <folder sesi>` | Kembalikan ke lokasi asal |
| `--kosongkan <folder sesi>` | Hapus permanen isi sesi |

## Batasan
Massbit melegakan penyimpanan. Ia tidak menambah RAM, tidak membersihkan registry, tidak uninstall aplikasi, dan tidak mengirim data ke internet.

## Menjalankan dari kode sumber
Perlu [Rust](https://rustup.rs).

```powershell
git clone https://github.com/bimofakot/massbit.git
cd massbit
cargo run
```

## Lisensi
[MIT](LICENSE). Tanpa jaminan.
