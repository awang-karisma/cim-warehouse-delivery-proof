# 06: Perlu Perhatian page

**What to build:** One page lists every Attention Item from both archives and Photo Intake, grouped by kind of problem: folder identity problems, similar-name decisions, held photos and Unplaced Photos. Each card names its folder and archive and offers its choices as one control. The workspaces no longer show notices inline.

**Blocked by:** 02, 04

**Status:** ready-for-human

- [x] The Perlu Perhatian page groups Attention Items by kind: "Masalah identitas folder", "Nama mirip", "Foto ditahan", "Foto yang belum ditempatkan"
- [x] Each card names its folder and archive (Pengiriman or Penerimaan Barang) and offers its choices as one control, e.g. a `Select` of candidate posts and one confirm button, replacing today's button walls in `src/deliveries/table_view.rs`
- [x] Resolving an item uses the existing `UploadEngine` and organizer operations unchanged, and the item disappears once resolved
- [x] Held photos open the existing Held Photos review
- [x] The sidebar `Badge` shows the total number of Attention Items
- [x] Pengiriman, Penerimaan Barang and Foto Masuk no longer show identity notices, similar-name warnings or Unplaced Photos inline
- [x] Collecting and grouping Attention Items from both archives is unit-tested
- [x] Every new piece of UI text exists in both catalogs
- [x] Checked in the real window at 1366 × 768 with a renamed folder, a missing marker, a similar name, a held photo and an Unplaced Photo

## Comments

- Built: `src/attention_items.rs` holds the plain logic. `collect` gathers both archives' `ArchiveAttention` and the held photos (`HeldItem`) into `Collected`, grouped by `Kind` (identity, similar names, held, unplaced), and `Collected::total` is the sidebar count. A rename whose Discord name was kept stays listed but isn't counted; a failed check counts as one. `Resolution::apply` runs the same `UploadEngine` operation the archive pages used. `src/attention_view.rs` renders the cards: archive `Tag`, folder, one `Select` of choices (searchable past eight) and one "Terapkan" button. Held photos get "Buka tinjauan foto ditahan" (`PhotoOrganizerView::open_held_review`, with the photo selected), and Unplaced Photos get "Buka folder" (`App::reveal_path`).
- Data: `UploadEngine::scan_folder_attention` (new, with `FolderAttention`) reads folder names and Unplaced Photos without hashing photos or asking Discord. The shell keeps them per archive (`Shell::folder_attention`, `update_folder_attention`), from `refresh_attention` and from every `DeliveriesView::scan`. `IdentityState` now also keeps the candidate posts. `attention::held_items` replaces the held-photo count. Opening Perlu Perhatian refreshes the held photos. After a choice succeeds, `AttentionEvent::Resolved` rescans that archive (`SupplierView::rescan` for Penerimaan Barang), and the item drops off the page.
- Removed from `src/deliveries/table_view.rs`: the `scan_issues` section and its helpers (`unplaced_reason`, `identity_key`, the `decide_*`/`resolve_*`/`restore_marker`/`acknowledge_missing` wrappers). The tray and OS notices now point to Perlu Perhatian (`identity-attention-notice`, `supplier-identity-attention-notice`).
- Checked in the real window on Linux at 1366 × 768, in English and Indonesian, dark and light, with a temporary bypass (fake Proof Forum, no keyring) that was not committed. With a renamed Customer folder, "Pertahankan nama Discord" left it listed and uncounted. "Pulihkan penanda" fixed a missing Customer marker and an altered Supplier marker. A similar name was settled with "Buat Pelanggan baru". A missing folder was settled with "Simpan riwayat unggahan tanpa folder". Each item left the page and the count went down. A held photo opened the Held Photos review with it selected. Unplaced Photos of both archives were listed, and Pengiriman no longer shows notices.
- Left for a person: "Perbarui Post Discord" against the live Proof Forum (it retitles the post), and "Buka folder" opening Explorer on the office Windows PC.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - The page lists a photo left in the Proof Folder root under "Foto yang belum ditempatkan" with its reason and "Buka folder"; the sidebar badge counts it. "Perbarui Post Discord" and "Buka folder" were not clicked.
