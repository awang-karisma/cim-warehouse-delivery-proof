# 10: Notifications through GPUI Kit

**What to build:** Operating-system notifications go through GPUI Kit instead of notify_rust, show as Bukti Kirim, and open Perlu Perhatian when clicked.

**Blocked by:** 06

**Status:** ready-for-agent

- [ ] `notify_rust` is replaced by GPUI Kit `Notification` with system delivery; the dependency is removed if nothing else uses it
- [ ] The app calls `App::set_app_identity` early at startup with the app's id and display name
- [ ] Clicking a notification brings the window to the front on Perlu Perhatian
- [ ] The existing rules for when to notify and the modal fallback in `src/shell/attention.rs` are kept and stay tested
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Manual check on the office PC: the notification shows as Bukti Kirim, not Windows PowerShell, and a click opens Perlu Perhatian
