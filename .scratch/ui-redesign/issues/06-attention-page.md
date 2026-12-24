# 06: Perlu Perhatian page

**What to build:** One page lists every Attention Item from both archives and Photo Intake, grouped by kind of problem: folder identity problems, similar-name decisions, held photos and Unplaced Photos. Each card names its folder and archive and offers its choices as one control. The workspaces no longer show notices inline.

**Blocked by:** 02, 04

**Status:** ready-for-agent

- [ ] The Perlu Perhatian page groups Attention Items by kind: "Masalah identitas folder", "Nama mirip", "Foto ditahan", "Foto yang belum ditempatkan"
- [ ] Each card names its folder and archive (Pengiriman or Penerimaan Barang) and offers its choices as one control, e.g. a `Select` of candidate posts and one confirm button, replacing today's button walls in `src/deliveries/table_view.rs`
- [ ] Resolving an item uses the existing `UploadEngine` and organizer operations unchanged, and the item disappears once resolved
- [ ] Held photos open the existing Held Photos review
- [ ] The sidebar `Badge` shows the total number of Attention Items
- [ ] Pengiriman, Penerimaan Barang and Foto Masuk no longer show identity notices, similar-name warnings or Unplaced Photos inline
- [ ] Collecting and grouping Attention Items from both archives is unit-tested
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window at 1366 × 768 with a renamed folder, a missing marker, a similar name, a held photo and an Unplaced Photo
