#!/usr/bin/env bash
# Development only. Deletes the app's local SQLite database so the next start
# creates it from the current migrations. Needed after editing a migration
# that isn't released yet: the app refuses to open a database whose applied
# migrations changed, and never deletes it by itself.
#
# This loses the upload ledger: photos already in Discord count as Pending
# again and are uploaded a second time. Never run it on a staff PC.
#
# Linux path; on Windows delete
# %APPDATA%\warehouse-delivery-proof\warehouse-delivery-proof.sqlite3 (and its
# -wal and -shm files) by hand.
set -euo pipefail

folder="${XDG_DATA_HOME:-$HOME/.local/share}/warehouse-delivery-proof"
database="$folder/warehouse-delivery-proof.sqlite3"

if [ ! -e "$database" ]; then
  echo "no database at $database"
  exit 0
fi
read -r -p "Delete $database and its upload ledger? Type 'delete' to confirm: " answer
if [ "$answer" != "delete" ]; then
  echo "kept"
  exit 1
fi
rm -f -- "$database" "$database-wal" "$database-shm"
echo "deleted $database"
