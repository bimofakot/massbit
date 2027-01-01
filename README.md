# Massbit

Pembersih sampah penyimpanan untuk Windows 10/11 (64-bit), dibuat oleh **massbimdev** ([@bimofakot](https://github.com/bimofakot)).

> **Status: tahap awal.** Belum bisa memindai atau menghapus apa pun.

*English: a storage junk cleaner for Windows, in early development.*

## Rencana fitur v0.0.1
- Pindai dulu, baru bersihkan, dengan konfirmasi
- Tingkat keamanan: Aman, Hati-hati, Risiko tinggi, Terkunci
- Karantina yang bisa dikembalikan
- Laporan HTML yang mudah dipahami
- Bahasa Indonesia dan Inggris

## Tampilan
Jalankan tanpa opsi untuk membuka jendela Massbit, atau `--terminal` untuk tampilan di terminal. Font jendela berasal dari X11 misc-fixed (domain publik) lewat `embedded-graphics-unicodefonts`.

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
