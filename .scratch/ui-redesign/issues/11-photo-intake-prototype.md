# 11: Photo Intake review prototype

**What to build:** A throwaway GPUI Kit window that compares two Photo Intake review layouts with fake Photo Review Groups, for the maintainer to look at on Linux at 1366 × 768: (A) a group list beside the selected group's editor, (B) today's single scrolling page tidied with the new components. The Photo Intake redesign ticket is written after the maintainer decides.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] The prototype lives on a `prototype/photo-intake-review` branch out of `dev` as a cargo example, not in app code
- [x] It shows about 6 fake Photo Review Groups with long Indonesian Customer names, dates, a Responsible Staff, warnings and 8–30 placeholder thumbnails each
- [x] A segmented switch flips between layout A (group list + editor with Customer `Combobox`, `DatePicker`, Staff and a thumbnail grid) and layout B (one tidied scrolling page)
- [x] Both layouts support selecting photos, "Pindahkan ke ▾", split and merge on the fake data
- [x] It opens at 1366 × 768 and runs with one documented command on Linux
- [x] The maintainer has looked at it and recorded the decision under `## Comments`

## Comments

- The prototype is the `examples/photo_intake_review.rs` cargo example on the `prototype/photo-intake-review` branch (run it with `cargo run --example photo_intake_review`). Screenshots of both layouts are in its `.scratch/ui-redesign/prototype/`.
- Decision: the maintainer chose layout A, a group list beside the selected group's editor. The list stays about 270 px wide, as in the prototype. The build is ticket 12.
