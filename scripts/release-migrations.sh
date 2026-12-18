#!/usr/bin/env bash
# Freezes the unreleased migrations: appends each migrations/NNNN_*.sql not yet
# in migrations/released.txt, with its checksum. Run it on `dev` right before
# merging into `main`, and commit the result. From then on those migrations
# must never change; later schema changes go in a new migration.
#
# The checksum is the SHA-256 of the file with carriage returns removed, the
# same as `database::checksum` in the app.
set -euo pipefail
cd "$(dirname "$0")/.."

released=migrations/released.txt
added=0
for file in migrations/[0-9][0-9][0-9][0-9]_*.sql; do
  name=$(basename "$file")
  if grep -q "^$name " "$released"; then
    continue
  fi
  sum=$(tr -d '\r' < "$file" | sha256sum | cut -d' ' -f1)
  echo "$name $sum" >> "$released"
  echo "released $name"
  added=$((added + 1))
done
if [ "$added" -eq 0 ]; then
  echo "every migration is already released"
fi
