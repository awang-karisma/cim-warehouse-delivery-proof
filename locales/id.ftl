## Indonesian catalog (default and fallback language).
## Every key here must also exist in en.ftl; `cargo test` checks it.

## Language names, each written in its own language.
language-indonesian = Bahasa Indonesia
language-english = English

## Tray menu
tray-show = Tampilkan jendela
tray-quit = Keluar
# Tooltip selama unggahan dihentikan oleh masalah yang harus diperbaiki staf.
tray-tooltip-problem = { $app }: unggahan berhenti. { $problem }

## Main window
window-close-hint = Menutup jendela ini tidak menghentikan { $app }; aplikasi tetap berjalan di tray. Pilih "{ tray-quit }" di menu tray untuk keluar.
language-heading = Bahasa

## About
about-heading = Tentang
about-version = Versi
about-commit = Commit
about-build-date = Tanggal build
about-build-date-unknown = Tidak tercatat (build lokal)

## Errors
error-preferences-save = Pilihan bahasa tidak dapat disimpan: { $detail }

## Unggah (pesan dari inti aplikasi; kunci tercantum di notice::keys::ALL)
upload-heading = Unggah
upload-now-button = Unggah sekarang
upload-now-running = Mengunggah…
# Tampil di atas jendela sampai unggahan berhasil lagi.
upload-stopped = Unggahan berhenti sampai masalah ini diperbaiki: { $problem }
upload-result-nothing-pending = Tidak ada yang perlu diunggah: semua foto sudah ada di Discord.
upload-result-uploaded = { $photos } foto dari { $deliveries } pengiriman berhasil diunggah.
upload-result-with-failures = { $photos } foto dari { $deliveries } pengiriman berhasil diunggah; { $failed } foto gagal diunggah (lihat di bawah).
upload-error-unauthorized = Discord menolak token bot. Periksa token lalu coba lagi.
upload-error-missing-permission = Bot tidak memiliki izin yang diperlukan di forum bukti (melihat, membuat post, mengirim pesan, melampirkan file).
upload-error-proof-forum-not-found = Forum bukti atau salah satu post pelanggannya sudah tidak ada di Discord.
upload-error-discord-unavailable = Discord sedang tidak dapat dihubungi ({ $detail }). Coba lagi nanti.
upload-error-discord-unexpected = Discord memberi jawaban yang tidak terduga: { $detail }
upload-error-proof-folder-unreadable = Folder bukti { $path } tidak dapat dibaca: { $detail }
upload-error-photo-unreadable = Foto { $path } tidak dapat dibaca: { $detail }
upload-error-photo-unconvertible = Foto HEIC { $path } tidak dapat diubah ke JPEG, jadi tidak diunggah: { $detail }
upload-error-ledger = Catatan unggahan { $path } tidak dapat dibaca atau disimpan: { $detail }
upload-error-settings-missing = File pengaturan { $path } tidak ditemukan.
upload-error-settings-invalid = File pengaturan { $path } tidak valid: { $detail }
upload-error-token-missing = Token bot belum diatur (variabel lingkungan { $variable }).

## Tabel pengiriman
deliveries-heading = Pengiriman
deliveries-column-customer = Pelanggan
deliveries-column-delivery-date = Tanggal pengiriman
deliveries-column-photos = Foto
deliveries-column-pending = Menunggu
deliveries-column-status = Status
deliveries-column-discord = Discord
deliveries-status-uploaded = Semua terunggah
deliveries-status-pending = Menunggu unggah
deliveries-status-error = Gagal
deliveries-status-empty = Tidak ada foto
deliveries-open-in-discord = Buka
deliveries-not-uploaded = Belum ada di Discord
deliveries-filter-customer = Saring menurut pelanggan
deliveries-filter-dates = Tanggal pengiriman
deliveries-scan-button = Pindai ulang
deliveries-scanning = Memindai folder bukti…
deliveries-empty = Belum ada pengiriman di folder bukti.
deliveries-none-match = Tidak ada pengiriman yang cocok dengan saringan.
deliveries-shown = Menampilkan { $shown } dari { $total } pengiriman.

## Detail pengiriman
delivery-detail-back = Kembali ke daftar pengiriman
delivery-detail-customer = Pelanggan
delivery-detail-delivery-date = Tanggal pengiriman
delivery-detail-photos = Foto
delivery-detail-pending = Menunggu
delivery-detail-status = Status
delivery-detail-error = Kesalahan unggah terakhir
delivery-detail-open-in-discord = Buka post pelanggan di Discord
delivery-detail-gone = Pengiriman ini sudah tidak ada di folder bukti.

## Tanggal, mis. "17 Desember 2026"
date-long = { $day } { $month } { $year }
month-january = Januari
month-february = Februari
month-march = Maret
month-april = April
month-may = Mei
month-june = Juni
month-july = Juli
month-august = Agustus
month-september = September
month-october = Oktober
month-november = November
month-december = Desember
