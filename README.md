# Sistem Pengaduan Masyarakat (Rust)

Aplikasi Laravel pada folder `Sistem-Pengaduan-Masyarakat` dipakai sebagai
referensi alur. Versi ini berjalan di Loco.rs, memakai SeaORM untuk PostgreSQL,
dan merender halaman HTML dengan Tera.

## Fitur

- Halaman publik, pengiriman pengaduan dengan foto opsional JPG/PNG (maksimal
  2 MB), dan pengecekan status.
- Login petugas dengan sesi cookie dan perlindungan CSRF.
- Verifikasi password Argon2 baru dan bcrypt legacy dari akun Laravel yang
  dimigrasikan.
- Dashboard admin, bidang, dan ketua.
- Verifikasi/penolakan admin, penugasan bidang, dan tindak lanjut.
- Filter laporan dan halaman cetak yang dapat disimpan sebagai PDF dari browser.
- API JWT Loco tetap tersedia di `/api/auth`.

## Menjalankan

Atur koneksi PostgreSQL di `config/development.yaml`, lalu jalankan:

```sh
cargo loco start
```

Migrasi baru menambahkan `role` pada `users` dan tabel `pelapors`,
`pengaduans`, `tindak_lanjuts`, dan `laporans`. Migrasi otomatis aktif pada
konfigurasi development.

## Deploy dengan Docker

Image dibuat dengan multi-stage build. Compose menghubungkan aplikasi ke
PostgreSQL pada jaringan internal dan ke jaringan eksternal `proxy-net` untuk
Nginx Proxy Manager. Aplikasi tidak memublikasikan port langsung ke host;
arahkan Nginx Proxy Manager ke hostname `web` dan port `5150`.

Buat jaringan proxy sekali jika belum tersedia:

```sh
docker network create proxy-net
```

Buat `.env` di root proyek untuk nilai deployment berikut (ganti semua contoh
dengan nilai sebenarnya; gunakan rahasia acak yang kuat):

```dotenv
HOST=https://domain-anda.example
JWT_SECRET=ganti-dengan-rahasia-acak-yang-kuat
SESSION_SECRET=ganti-dengan-rahasia-acak-yang-kuat
MAILER_HOST=smtp.domain-anda.example
MAILER_USER=akun-smtp
MAILER_PASSWORD=password-smtp
```

Compose membaca `.env` untuk mengisi variabel konfigurasi, sementara
`.dockerignore` memastikan file tersebut tidak masuk ke image. Jalankan:

```sh
docker compose up -d --build
```

`config/production.yaml` dan service PostgreSQL menggunakan kredensial database
yang sama. Jika menggantinya sebelum deployment, perbarui keduanya. Migrasi
database otomatis aktif saat aplikasi mulai. Foto pengaduan memakai storage
lokal Loco (`storage`).

## Peran akun

Registrasi dari API membuat akun dengan peran `bidang` secara default. Berikan
peran admin atau ketua secara eksplisit setelah membuat akun:

```sql
UPDATE users SET role = 'admin' WHERE email = 'admin@example.com';
UPDATE users SET role = 'ketua' WHERE email = 'ketua@example.com';
```

Nilai peran yang digunakan adalah `admin`, `bidang`, dan `ketua`. Petugas
bidang hanya dapat melihat pengaduan yang ditugaskan kepadanya.

## Pengujian

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

Pastikan konfigurasi test menunjuk ke database PostgreSQL khusus pengujian;
`config/test.yaml` mengizinkan pengosongan database tersebut.
