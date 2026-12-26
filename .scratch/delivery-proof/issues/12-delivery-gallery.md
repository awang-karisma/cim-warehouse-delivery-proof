# 12: Delivery gallery

**What to build:** The Delivery detail view shows a gallery of the Delivery's uploaded Proof Photos, loaded from their Discord attachments, so staff can check what the archive holds without leaving the app. Images are cached for display only. Nothing is written into the Proof Folder and nothing is downloaded as a file (ADR 0002).

**Blocked by:** 10

**Status:** ready-for-human

- [x] The gallery shows a thumbnail grid of the Delivery's uploaded photos from Discord, using cached URL images; a click shows a larger view
- [x] Expired Discord attachment URLs are refreshed by fetching the message through the Proof Forum port
- [x] A photo whose message or attachment no longer exists shows as missing, not as an error dialog
- [x] Nothing from the gallery is written into the Proof Folder
- [x] Every new piece of UI text exists in both the Indonesian and English catalogs

## Comments

- Logic is in `src/gallery.rs` (`gallery::load`, tested against `FakeProofForum`); `UploadEngine::delivery_gallery` runs it; the view is `src/deliveries/gallery_view.rs` (`DeliveryGallery`), added to the detail view by `DeliveryDetailView::with_gallery`. Works for Customer and Supplier detail views, since the engine knows its namespace.
- Photos are not cached on disk: ADR 0002 says the app never downloads photos as files, so downloaded bytes live in memory only (`gallery::ImageCache`, shared for the session) and are decoded by GPUI from memory. Nothing is written anywhere.
- The Proof Forum port gained `FetchedAttachment::url` and `ProofForum::download_attachment` (Discord adapter: CDN hosts only, no bot token sent). Each load fetches the message first, so the address used is always fresh.
- Left for a person: look at the gallery in the real window on the office Windows PC (thumbnail grid, click to enlarge, a deleted message showing "Missing in Discord"). Not driven here.
- **Linux real-window check, 2026-12-25** (driver build, own XDG folders, test bot from `.env`, Indonesian, dark theme, 1366 × 768):
  - The detail page loads the Delivery's photos from Discord as a thumbnail grid; clicking one shows "Foto diperbesar: foto1.jpg" with "Tutup".
  - Finding: at 1366 × 768 the enlarged photo opens below the grid, mostly off-screen, and the page doesn't scroll to it; staff have to scroll down to see it.
  - Not checked: "Missing in Discord" (needs a message deleted in Discord), the office Windows PC.
