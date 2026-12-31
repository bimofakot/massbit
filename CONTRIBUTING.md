# Berkontribusi

1. Buka issue dulu untuk perubahan besar.
2. Pakai Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`).
3. Sebelum pull request, jalankan `cargo fmt`, `cargo clippy -- -D warnings`, dan `cargo test`.
4. Catat perubahan di bagian `[Unreleased]` pada CHANGELOG.

Fitur yang menghapus file wajib punya tes.
