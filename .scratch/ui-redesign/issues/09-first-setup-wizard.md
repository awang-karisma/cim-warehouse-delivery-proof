# 09: First-setup wizard, first run only

**What to build:** The setup wizard runs only on a new install and becomes quicker: dropdown pickers, one task per step, raw ids hidden, and a final Simpan dan mulai.

**Blocked by:** 08

**Status:** ready-for-agent

- [ ] The wizard opens only when `setup::needs_setup` is true; Pengaturan never opens it
- [ ] Server and forums are chosen with `Select` pickers; raw ids sit behind a `Collapsible`
- [ ] Each step holds one task, and the current step uses the accent colour
- [ ] The last step is "Simpan dan mulai" and lands on Foto Masuk
- [ ] The wizard and the Pengaturan Discord section share one check implementation
- [ ] Every new piece of UI text exists in both catalogs
- [ ] Checked in the real window on a fresh config folder at 1366 × 768
