# 12: Delivery gallery

**What to build:** The Delivery detail view shows a gallery of the Delivery's uploaded Proof Photos, loaded from their Discord attachments, so staff can check what the archive holds without leaving the app. Images are cached for display only. Nothing is written into the Proof Folder and nothing is downloaded as a file (ADR 0002).

**Blocked by:** 10

**Status:** ready-for-agent

- [ ] The gallery shows a thumbnail grid of the Delivery's uploaded photos from Discord, using cached URL images; a click shows a larger view
- [ ] Expired Discord attachment URLs are refreshed by fetching the message through the Proof Forum port
- [ ] A photo whose message or attachment no longer exists shows as missing, not as an error dialog
- [ ] Nothing from the gallery is written into the Proof Folder
- [ ] Every new piece of UI text exists in both the Indonesian and English catalogs
