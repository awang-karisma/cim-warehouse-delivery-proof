# 11: Photo Intake review prototype

**What to build:** A throwaway GPUI Kit window that compares two Photo Intake review layouts with fake Photo Review Groups, for the maintainer to look at on Linux at 1366 × 768: (A) a group list beside the selected group's editor, (B) today's single scrolling page tidied with the new components. The Photo Intake redesign ticket is written after the maintainer decides.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] The prototype lives on a `prototype/photo-intake-review` branch out of `dev` as a cargo example, not in app code
- [ ] It shows about 6 fake Photo Review Groups with long Indonesian Customer names, dates, a Responsible Staff, warnings and 8–30 placeholder thumbnails each
- [ ] A segmented switch flips between layout A (group list + editor with Customer `Combobox`, `DatePicker`, Staff and a thumbnail grid) and layout B (one tidied scrolling page)
- [ ] Both layouts support selecting photos, "Pindahkan ke ▾", split and merge on the fake data
- [ ] It opens at 1366 × 768 and runs with one documented command on Linux
- [ ] The maintainer has looked at it and recorded the decision under `## Comments`
