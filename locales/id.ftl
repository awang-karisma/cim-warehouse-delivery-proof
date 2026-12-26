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
tray-uploads-stopped = Unggahan berhenti
# Tooltip saat tidak ada unggahan dan tidak ada yang perlu ditangani staf.
tray-tooltip-idle = { $app }: siaga, menunggu foto baru
# Tooltip selama unggahan berjalan.
tray-tooltip-uploading = { $app }: mengunggah foto…

## Main window
# Halaman di sidebar, dari atas; Pengaturan ada di bagian bawah sidebar.
page-attention = Perlu Perhatian
page-photo-intake = Foto Masuk
page-deliveries = Pengiriman
page-supplier-receipts = Penerimaan Barang
page-settings = Pengaturan
# Halaman Perlu Perhatian: setiap hal yang perlu diselesaikan staf, dikelompokkan menurut jenisnya.
attention-none-title = Semua beres
attention-none = Tidak ada yang perlu diperhatikan.
attention-intro = Selesaikan hal berikut agar foto dapat diatur dan diarsipkan.
attention-check-failed = { $archive }: pemeriksaan identitas gagal; akan dicoba lagi nanti
attention-group-identity = Masalah identitas folder
attention-group-similar = Nama mirip
attention-group-held = Foto ditahan
attention-group-unplaced = Foto yang belum ditempatkan
attention-card-folder = Lokasi: { $folder }
attention-choose = Pilih tindakan…
attention-search = Cari…
attention-confirm = Terapkan
attention-rename-kept = Nama Discord dipertahankan. Perbarui Post Discord bila sudah siap.
attention-duplicate-hint = Hapus penanda .metadata yang tersalin dari folder yang bukan milik pelanggan ini, lalu pindai ulang.
attention-supplier-duplicate-hint = Hapus penanda .metadata yang tersalin dari folder yang bukan milik pemasok ini, lalu pindai ulang.
attention-open-held-review = Buka tinjauan foto ditahan
attention-open-session = Buka sesi Foto Masuk
attention-reveal = Buka folder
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
upload-now-button = Unggah sekarang
upload-now-running = Mengunggah…
# Selama unggahan: foto yang sudah terunggah dari yang tertunda, dan Pengiriman yang sedang diunggah.
upload-progress = Mengunggah { $done } dari { $total } foto: { $name }, { $date }
# Tampil di atas jendela sampai unggahan berhasil lagi.
upload-stopped = Unggahan berhenti sampai masalah ini diperbaiki: { $problem }
# Status bar dan banner unggahan yang berhenti.
status-idle = Tidak ada yang sedang diunggah
status-stopped = Berhenti
upload-now-tooltip = Unggah semua arsip sekarang
upload-now-menu = Unggah satu arsip saja
banner-open-settings = Buka Pengaturan
banner-retry = Coba lagi
upload-result-nothing-pending = Tidak ada yang perlu diunggah: semua foto sudah ada di Discord.
upload-result-uploaded = { $photos } foto dari { $deliveries } pengiriman berhasil diunggah.
upload-result-with-failures = { $photos } foto dari { $deliveries } pengiriman berhasil diunggah; { $failed } foto gagal diunggah (arahkan kursor ke status ini untuk rinciannya).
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
free-space-error-delivery-gone = Pengiriman { $customer } tanggal { $date } sudah tidak ada di folder.
upload-error-supplier-details = Penerimaan dari pemasok tidak memiliki penanggung jawab atau kurir.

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

## Foto yang belum ditempatkan dan peringatan nama pelanggan
unplaced-reason-root = Foto ini berada langsung di folder bukti; pindahkan ke folder pelanggan dan tanggal pengiriman.
unplaced-reason-customer-folder = Foto ini berada langsung di folder pelanggan; pindahkan ke folder tanggal pengiriman.
unplaced-reason-invalid-date-format = Nama folder pengiriman harus menggunakan format YYYY-MM-DD.
unplaced-reason-impossible-date = Folder pengiriman memiliki tanggal yang tidak mungkin.
unplaced-reason-future-date = Tanggal folder pengiriman berada di masa depan.
unplaced-reason-too-deep = Foto ini berada di dalam subfolder di bawah folder pengiriman.
unplaced-reason-customer-name-too-long = Nama folder pelanggan terlalu panjang untuk judul post Discord.
customer-name-warning = Folder pelanggan “{ $customer }” mirip dengan post Discord “{ $existing }” dalam huruf besar-kecil atau spasi. Keduanya tidak akan digabungkan.
customer-warning-lookup-error = Peringatan nama pelanggan tidak dapat diperiksa: { $problem }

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
delivery-details-heading = Penanggung jawab dan kurir
delivery-details-hint = Keduanya boleh kosong: unggahan tidak menunggu. Menyimpan akan memperbarui pesan pengiriman ini di Discord.
delivery-details-staff = Penanggung jawab
delivery-details-courier = Kurir (opsional, mis. BSA)
delivery-details-save = Simpan nama
delivery-details-loading = Memuat…
delivery-details-saving = Menyimpan dan memperbarui Discord…
delivery-details-saved = Tersimpan.

## Verifikasi dan kosongkan ruang (bagian dari detail pengiriman)
free-space-verify-button = Periksa salinan di Discord
free-space-verify-running = Memeriksa salinan di Discord…
free-space-verify-result = { $verified } foto aman di Discord. { $missing ->
    [0] Tidak ada yang hilang.
   *[other] { $missing } foto hilang dan akan diunggah ulang.
}
free-space-button = Kosongkan ruang…
free-space-nothing = Belum ada foto di sini yang diunggah, jadi tidak ada yang bisa dikosongkan.
free-space-dialog-title = Hapus { $photos } foto ({ $size }) dari komputer ini?
free-space-dialog-description = Setiap foto diperiksa dulu di Discord; foto yang salinannya hilang di Discord tidak dihapus. Tidak ada yang dihapus di Discord.
free-space-confirm-button = Hapus { $photos } foto
free-space-cancel = Batal
free-space-running = Memeriksa Discord, lalu menghapus…
free-space-result = { $photos } foto dihapus, { $size } dikosongkan.
free-space-folder-removed = Folder sudah kosong dan telah dihapus.
free-space-folder-kept = Folder masih berisi file lain, jadi tidak dihapus.
free-space-kept-pending = { $file } tidak dihapus: belum diunggah.
free-space-kept-missing = { $file } tidak dihapus: salinannya di Discord hilang, jadi akan diunggah ulang.
free-space-kept-unverifiable = { $file } tidak dihapus: aplikasi tidak tahu post Discord mana yang harus diperiksa.
free-space-kept-changed = { $file } tidak dihapus: file berubah setelah diperiksa.
free-space-kept-not-deleted = { $file } tidak dihapus: file tidak bisa dihapus (mungkin sedang dibuka di program lain).
free-space-size-kb = { $amount } KB
free-space-size-mb = { $amount } MB

## Galeri pengiriman
gallery-title = Foto di Discord
gallery-loading = Memuat foto dari Discord…
gallery-empty = Belum ada foto pengiriman ini yang diunggah.
gallery-missing = Hilang di Discord
gallery-error = Foto tidak dapat dimuat dari Discord.
gallery-reload = Muat ulang foto
gallery-close = Tutup
gallery-enlarged = Foto diperbesar: { $name }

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

## Pengaturan pertama
setup-heading = Atur Bukti Kirim
setup-step-language = Bahasa
setup-step-folder = Folder Bukti
setup-step-token = Token bot
setup-step-invite = Undang bot
setup-step-discord = Tujuan Discord
setup-step-start = Mulai bersama komputer
setup-language-help = Pilih bahasa untuk aplikasi.
setup-folder-picker = Pilih Folder Bukti
setup-no-folder = Folder Bukti belum dipilih
setup-choose-folder = Pilih Folder Bukti
setup-token-help = Tempel token bot Discord yang digunakan aplikasi ini.
setup-token-placeholder = Token bot Discord
setup-token-required = Masukkan token bot terlebih dahulu.
setup-token-valid = Token bot valid.
setup-token-invalid = Discord menolak token bot ini.
setup-private-bot-help = Jika Public Bot nonaktif, hanya pemilik bot yang dapat mengundangnya. Minta pemilik membuka tautan ini atau mengaktifkan Public Bot di Discord Developer Portal.
setup-invite-again = Undang bot lagi
setup-invite-another = Undang ke server lain
setup-check-token = Periksa token
setup-invite-help = Undang bot ke server perusahaan. Langkah ini lanjut sendiri setelah bot berada di sebuah server.
setup-open-invite = Buka undangan Discord
setup-check-again = Periksa lagi
setup-servers-loaded = Server Discord dimuat.
setup-discord-error = Discord tidak dapat dihubungi. Coba lagi.
setup-server-help = Pilih server dan Proof Forum untuk arsip.
setup-start-help = Aplikasi dapat dimulai di tray saat komputer menyala.
setup-folder-required = Pilih Folder Bukti.
setup-fields-required = Lengkapi kolom pengaturan yang wajib.
setup-save-error = Pengaturan tidak dapat disimpan. Periksa folder dan penyimpanan kredensial.
setup-saved = Pengaturan tersimpan.
setup-back = Kembali
setup-next = Lanjut
setup-save = Simpan dan mulai
setup-permissions-ok = Bot memiliki izin yang diperlukan.
setup-permissions-missing = Bot tidak memiliki izin untuk Proof Forum ini.
setup-server-label = Server
setup-forum-label = Proof Forum
setup-start-enabled = Mulai bersama komputer: Aktif
setup-start-disabled = Mulai bersama komputer: Nonaktif
setup-step-supplier = Arsip supplier (opsional)
setup-folder-help = Pilih folder tempat foto bukti pengiriman disimpan.
setup-supplier-help = Hanya jika Anda juga mengarsipkan penerimaan barang. Pilih Folder Supplier dan Supplier Proof Forum-nya, atau tekan Lanjut untuk melewati.
setup-supplier-skip = Kosongkan Folder Supplier
setup-invite-pending = Bot belum berada di server mana pun. Undang bot, lalu periksa lagi.
setup-checking = Memeriksa…
setup-server-placeholder = Pilih server
setup-forum-placeholder = Pilih Proof Forum
setup-show-ids = Tampilkan ID
setup-hide-ids = Sembunyikan ID
setup-server-id-placeholder = ID server
setup-forum-id-placeholder = ID Proof Forum


intake-heading = Pengatur Foto Masuk
intake-folder = Folder Foto Masuk
intake-duplicates-folder = Folder Duplikat
intake-holding-folder = Folder Penampungan Foto
intake-folder-unset = Belum diatur
intake-folder-choose = Pilih folder
intake-scan = Pindai Folder Foto Masuk
intake-scanning = Memindai Foto Bukti...
intake-review-empty = Tidak ada Foto Bukti di Folder Foto Masuk.
intake-scan-error = Tidak dapat memindai { $path }: { $detail }
intake-folder-overlap = Pilih Folder Foto Masuk yang terpisah dari Folder Bukti dan tidak berada di dalam folder keluaran: { $path }
intake-holding-overlap = Pilih Folder Penampungan Foto di luar Folder Foto Masuk: { $path }
intake-warning-missing-date = Tanggal tidak ada
intake-warning-missing-time = Waktu pengambilan tidak ada
intake-warning-conflict = Nama file dan EXIF berbeda
intake-gps-evidence = Bukti GPS
intake-candidate-time = Perkiraan waktu pengambilan: { $time }


error-customer-identity = Selesaikan peringatan identitas Pelanggan sebelum mengunggah.
identity-missing-marker = { $customer }: penanda identitas Pelanggan hilang.
identity-altered-marker = { $customer }: penanda identitas Pelanggan telah diubah.
identity-duplicate-post = { $customer }: Post Pelanggan terhubung ke lebih dari satu folder.
identity-unknown-post = { $customer }: penanda merujuk Post Pelanggan yang tidak dikenal.
identity-ambiguous-history = { $customer }: identitas Pelanggan lama perlu diselesaikan oleh staf.
identity-missing-folder = { $customer }: folder Pelanggan terhubung hilang atau diganti nama tanpa penandanya.
identity-restore = Pulihkan penanda
identity-unresolved-customer = { $customer }: pilih Post Pelanggan jika nama folder ini telah diubah.
identity-link-post = Hubungkan ke { $title } ({ $id })
identity-acknowledge-missing = Simpan riwayat unggahan tanpa folder
identity-link-history = Tetapkan ke { $folder } / { $title } ({ $id })
identity-renamed = Folder Pelanggan berubah dari { $old } menjadi { $customer }; Discord mungkin masih menggunakan nama lama.
identity-update-discord = Perbarui Post Pelanggan Discord
identity-keep-discord = Pertahankan nama Discord
tray-identity-attention = Bukti Kirim: identitas Pelanggan memerlukan perhatian
intake-attention-ok = OK
identity-attention-notice = Identitas Pelanggan memerlukan perhatian. Buka Perlu Perhatian untuk menyelesaikannya.
error-supplier-identity = Selesaikan peringatan identitas Pemasok sebelum mengunggah.
supplier-identity-missing-marker = { $customer }: penanda identitas Pemasok hilang.
supplier-identity-altered-marker = { $customer }: penanda identitas Pemasok telah diubah.
supplier-identity-duplicate-post = { $customer }: Post Pemasok terhubung ke lebih dari satu folder.
supplier-identity-unknown-post = { $customer }: penanda merujuk Post Pemasok yang tidak dikenal.
supplier-identity-ambiguous-history = { $customer }: identitas Pemasok lama perlu diselesaikan oleh staf.
supplier-identity-missing-folder = { $customer }: folder Pemasok terhubung hilang atau diganti nama tanpa penandanya.
supplier-identity-unresolved = { $customer }: pilih Post Pemasok jika nama folder ini telah diubah.
supplier-identity-renamed = Folder Pemasok berubah dari { $old } menjadi { $customer }; Discord mungkin masih menggunakan nama lama.
supplier-identity-update-discord = Perbarui Post Pemasok Discord
tray-supplier-identity-attention = Identitas Pemasok memerlukan perhatian
supplier-identity-attention-notice = Identitas Pemasok memerlukan perhatian. Buka Perlu Perhatian untuk menyelesaikannya.

intake-session-error = Tidak dapat memulai sesi pengelompokan: { $detail }
intake-similar = Pelanggan yang mirip — pilih Pelanggan yang ada atau buat Pelanggan baru secara jelas
intake-create-customer = Buat Pelanggan baru
intake-link-post = Hubungkan ke Pos Pelanggan yang ada
intake-block-customer = Setiap grup memerlukan Pelanggan.
intake-block-customer-choice = Pilih Pelanggan yang ada atau buat Pelanggan baru secara jelas.
intake-block-date = Setiap grup memerlukan Tanggal Pengiriman.
intake-block-invalid-customer = Pelanggan tidak valid.
intake-block-date-review = Konfirmasi atau ubah Tanggal Pengiriman untuk foto dengan peringatan.
intake-block-staff = Grup untuk satu Pengiriman memiliki Staf Penanggung Jawab yang berbeda.
intake-block-post-missing = Pos Pelanggan yang dipilih tidak ditemukan di Forum Bukti.
intake-block-post-linked = Pos Pelanggan sudah terhubung dengan Pelanggan lain.
intake-block-already-linked = Pelanggan yang sudah terhubung tidak dapat dibuat sebagai Pelanggan baru.
intake-block-post-choice = Pilih Pos Pelanggan yang ada atau buat Pelanggan baru secara jelas.
intake-block-post-changed = Pilihan Pos Pelanggan berubah; tinjau kembali.
intake-session-busy = Sedang memproses Forum Bukti dan berkas lokal…
intake-ready-to-scan = Siap memindai Folder Foto Masuk.
intake-configure-folder-first = Pilih Folder Foto Masuk di Pengaturan, bagian Foto Masuk, untuk memulai.
intake-step-review = Tinjau grup
intake-step-resolve = Selesaikan peringatan
intake-step-final = Tinjauan akhir
intake-step-current = saat ini
intake-step-complete = selesai
intake-step-upcoming = berikutnya
intake-confirming = Mengonfirmasi pengelompokan dan memindahkan foto…
intake-final-reviewing = Memeriksa Post Pelanggan dan detail pengiriman…
intake-session-results-heading = Hasil yang memerlukan perhatian
intake-final-summary-heading = Tinjauan akhir
intake-final-group = Grup { $number }
intake-group-posts = Pilihan Post Pelanggan
intake-group-block-customer = Grup { $number }: pilih Pelanggan.
intake-group-block-date = Grup { $number }: konfirmasi Tanggal Pengiriman.
intake-group-block-failure = { $path }: { $detail }
intake-blockers-heading = { $count ->
    [one] 1 kendala
   *[other] { $count } kendala
    }
intake-no-obvious-blockers = Tidak ada Pelanggan atau Tanggal Pengiriman yang kosong. Tinjauan akhir juga akan memeriksa Post Pelanggan.
intake-no-blockers = Tidak ada kendala. Pengelompokan ini siap dikonfirmasi.
intake-merge = Gabung dengan grup berikutnya
intake-cancel-session = Batalkan sesi
intake-final-review = Tinjau sebelum konfirmasi
intake-final-instruction = Tinjau ringkasan dan selesaikan kendala sebelum mengonfirmasi pemindahan foto.
intake-confirm-session = Konfirmasi dan pindahkan foto
intake-final-back = Kembali mengedit
intake-retry-session = Coba lagi memindahkan foto
intake-hold-group = Tahan grup ini
intake-to-hold = Akan ditahan
intake-held-notice = Foto perlu ditinjau
intake-move-failure = Foto tidak dapat dipindahkan; coba lagi
intake-reason-date = Tanggal tidak ada
intake-reason-conflict = Nama berkas dan EXIF tidak cocok
intake-reason-customer = Pelanggan tidak diketahui
intake-reason-manual = Ditahan secara manual
intake-duplicate-result = SHA-256 sama persis: { $duplicate }; dipertahankan { $retained }
intake-attention-notice = Pengelompokan foto memerlukan perhatian.
intake-held-menu = Foto Ditahan
intake-new-menu = Foto Masuk
intake-held-start = Tinjau foto terpilih
intake-groups-heading = Grup ({ $count })
intake-group-number = Grup { $number }
intake-no-customer = (belum ada Pelanggan)
intake-no-date = tanggal belum diisi
intake-no-staff = tanpa staf
intake-photo-count = { $count } foto
intake-status-ready = Siap
intake-status-warning = Peringatan
intake-status-incomplete = Belum lengkap
intake-field-customer = Pelanggan
intake-field-date = Tanggal
intake-field-staff = Staf Penanggung Jawab
intake-customer-placeholder = Pilih Pelanggan…
intake-customer-search = Cari atau ketik Pelanggan baru…
intake-customer-create-label = Buat Pelanggan baru dari nama yang diketik
intake-date-placeholder = Pilih tanggal
intake-staff-placeholder = Pilih staf
intake-staff-search = Cari atau ketik nama staf…
intake-staff-add-label = Tambah nama staf yang diketik
intake-session-staff-label = Staf untuk semua grup
intake-select-all = Pilih semua
intake-select-none = Kosongkan pilihan
intake-split-here = Pisahkan di sini
intake-split-tooltip = Foto terpilih pertama dan semua foto sesudahnya menjadi grup baru
intake-move-menu = Pindahkan ke
intake-move-target = Grup { $number } · { $customer }
intake-hold-picked = Tahan foto terpilih
intake-picked-count = { $count } foto terpilih
intake-warning-title = Periksa tanggal
intake-warning-count = { $count } foto: { $warning }
intake-date-confirm = Tanggal ini sudah benar
intake-thumbnail-failed = Tidak bisa ditampilkan
intake-held-empty = Tidak ada foto ditahan untuk ditinjau.
preview-open = Lihat foto besar (atau klik dua kali foto)
preview-position = { $index } dari { $count }
preview-previous = Foto sebelumnya (←)
preview-next = Foto berikutnya (→)
preview-zoom-in = Perbesar (+)
preview-zoom-out = Perkecil (−)
preview-fit = Pas layar
preview-actual-size = Ukuran asli (1)
preview-close = Tutup
preview-loading = Memuat foto…
preview-hint = Ctrl + gulir untuk memperbesar atau memperkecil, seret untuk menggeser, klik dua kali untuk ukuran asli. Esc untuk menutup.

## Penerimaan Barang (foto tanda terima dari pemasok)
supplier-receipts-heading = Penerimaan Barang
supplier-not-configured = Penerimaan barang belum diatur. Pilih Folder Pemasok dan Proof Forum Pemasok yang berbeda di Pengaturan.
supplier-settings-help = Arsip pemasok (opsional)
supplier-folder-picker = Pilih Folder Pemasok
supplier-folder-unset = Belum diatur
supplier-folder-choose = Pilih Folder Pemasok
supplier-settings-required = Isi Folder Pemasok dan Proof Forum Pemasok sekaligus, atau kosongkan keduanya.
supplier-permissions-checking = Memeriksa izin bot di Proof Forum Pemasok…
supplier-permissions-missing = Bot belum punya izin di Proof Forum Pemasok. Beri izin View Channel, Send Messages, Send Messages in Threads, Create Public Threads, Attach Files, dan Read Message History di sana.
supplier-forum-check-failed = Proof Forum Pemasok tidak dapat diperiksa. Pastikan ID forum benar dan berada di server ini.
supplier-settings-distinct = Folder Pemasok dan Proof Forum Pemasok harus berbeda dari arsip pelanggan.
supplier-column-supplier = Pemasok
supplier-column-arrival-date = Tanggal tiba
supplier-column-photos = Foto
supplier-column-pending = Menunggu
supplier-column-status = Status
supplier-column-discord = Discord
supplier-open-in-discord = Buka
supplier-filter-supplier = Saring menurut pemasok
supplier-filter-dates = Tanggal tiba
supplier-scan-button = Pindai ulang
supplier-scanning = Memindai Folder Pemasok…
supplier-shown = Menampilkan { $shown } dari { $total } pemasok.
supplier-empty = Belum ada penerimaan barang di Folder Pemasok.
supplier-none-match = Tidak ada pemasok yang cocok dengan saringan.
supplier-status-uploaded = Semua terunggah
supplier-status-pending = Menunggu unggah
supplier-status-error = Gagal
supplier-status-empty = Tidak ada foto
supplier-unplaced-reason-root = Foto ini berada langsung di Folder Pemasok; pindahkan ke folder pemasok dan tanggal tiba.
supplier-unplaced-reason-supplier-folder = Foto ini berada langsung di folder pemasok; pindahkan ke folder tanggal tiba.
supplier-unplaced-reason-invalid-date-format = Nama folder tanggal tiba harus menggunakan format YYYY-MM-DD.
supplier-unplaced-reason-impossible-date = Folder tanggal tiba memiliki tanggal yang tidak mungkin.
supplier-unplaced-reason-future-date = Tanggal folder tanggal tiba berada di masa depan.
supplier-unplaced-reason-too-deep = Foto ini berada di dalam subfolder di bawah folder tanggal tiba.
supplier-unplaced-reason-name-too-long = Nama folder pemasok terlalu panjang untuk judul post Discord.
supplier-detail-back = Kembali ke daftar penerimaan barang
supplier-detail-supplier = Pemasok
supplier-detail-arrival-date = Tanggal tiba
supplier-detail-photos = Foto
supplier-detail-pending = Menunggu
supplier-detail-status = Status
supplier-detail-error = Kesalahan unggah terakhir
supplier-detail-open-in-discord = Buka post pemasok di Discord
supplier-detail-gone = Penerimaan ini sudah tidak ada di Folder Pemasok.
supplier-not-uploaded = Belum ada di Discord

## Tabel pengiriman: kolom, keadaan kosong, pintasan
deliveries-column-staff = Penanggung jawab
deliveries-column-courier = Kurir
deliveries-empty-title = Belum ada pengiriman
deliveries-empty-description = Letakkan foto di folder bukti, di dalam folder Pelanggan lalu folder tanggal (TTTT-BB-HH), kemudian pindai ulang.
supplier-empty-title = Belum ada penerimaan barang
supplier-empty-description = Letakkan foto di Folder Pemasok, di dalam folder pemasok lalu folder tanggal kedatangan (TTTT-BB-HH), kemudian pindai ulang.
table-no-match-title = Tidak ada yang cocok
table-clear-filters = Hapus saringan
table-scan-failed-title = Folder tidak dapat dibaca
table-open-settings = Buka Pengaturan
supplier-not-configured-title = Arsip pemasok belum diatur
table-shortcut-search = Cari
table-shortcut-rescan = Pindai ulang

## Pengaturan
settings-section-discord = Koneksi Discord
settings-section-folders = Folder
settings-section-photo-intake = Foto Masuk
settings-section-language-startup = Bahasa dan mulai otomatis
settings-save = Simpan
settings-discard = Buang
settings-cancel = Batal
settings-saved = Perubahan tersimpan.
settings-save-error = Pengaturan tidak dapat disimpan: { $detail }
settings-unsaved-title = Simpan perubahan?
settings-unsaved-description = Ada perubahan yang belum disimpan di bagian { $section }.
settings-unsaved-hint = Ada perubahan yang belum disimpan.
settings-discord-description = Simpan memeriksa token, server, dan izin bot di kedua forum lebih dulu. Jika ada yang gagal, tidak ada yang disimpan.
settings-token = Token bot
settings-token-save-error = Token bot tidak dapat disimpan di penyimpanan kredensial: { $detail }
settings-supplier-forum = Proof Forum Pemasok
settings-supplier-forum-help = Forum terpisah untuk foto penerimaan barang (opsional).
settings-supplier-forum-none = Tidak ada
settings-discord-pick = Pilih…
settings-discord-reload = Muat ulang daftar dari Discord
settings-discord-loading = Memuat daftar dari Discord…
settings-discord-checking = Memeriksa koneksi Discord…
settings-discord-server-missing = Bot tidak ada di server ini. Undang bot ke server ini, atau pilih server lain.
settings-discord-forum-missing = Proof Forum ini bukan forum di server yang dipilih.
settings-folders-description = Folder tempat foto bukti diletakkan untuk diunggah.
settings-folder-proof = Folder Bukti
settings-folder-supplier = Folder Pemasok
settings-folder-supplier-help = Folder foto penerimaan barang (opsional), terpisah dari Folder Bukti.
settings-folder-clear = Kosongkan
settings-intake-description = Folder tempat foto dari ponsel disalin, dan cara foto dikelompokkan.
settings-intake-gap = Jeda tidak aktif (menit)
settings-intake-gap-help = Foto yang diambil berselang lebih lama dari ini masuk ke kelompok baru.
settings-intake-session-open = Selesaikan atau batalkan sesi di Foto Masuk dulu, lalu ubah foldernya.
settings-start-error = Mulai bersama komputer tidak dapat diubah: { $detail }
settings-about-tray = Menutup jendela tidak menghentikan Bukti Kirim: aplikasi tetap berjalan di tray. Pilih "Keluar" di menu tray untuk menghentikannya.
