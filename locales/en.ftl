## English catalog.
## Every key here must also exist in id.ftl; `cargo test` checks it.

## Language names, each written in its own language.
language-indonesian = Bahasa Indonesia
language-english = English

## Tray menu
tray-show = Show window
tray-quit = Quit
# Tooltip while uploads are stopped by a problem staff must fix.
tray-tooltip-problem = { $app }: uploads stopped. { $problem }

## Main window
window-close-hint = Closing this window doesn't stop { $app }; it keeps running in the tray. Choose "{ tray-quit }" in the tray menu to exit.
language-heading = Language

## About
about-heading = About
about-version = Version
about-commit = Commit
about-build-date = Built
about-build-date-unknown = Not recorded (local build)

## Errors
error-preferences-save = The language choice could not be saved: { $detail }

## Upload (the core's messages; keys listed in notice::keys::ALL)
upload-heading = Upload
upload-now-button = Upload now
upload-now-running = Uploading…
# Shown at the top of the window until a pass succeeds again.
upload-stopped = Uploads have stopped until this is fixed: { $problem }
upload-result-nothing-pending = Nothing to upload: every photo is already in Discord.
upload-result-uploaded = Uploaded { $photos ->
    [one] 1 photo
   *[other] { $photos } photos
} from { $deliveries ->
    [one] 1 delivery
   *[other] { $deliveries } deliveries
}.
upload-result-with-failures = Uploaded { $photos ->
    [one] 1 photo
   *[other] { $photos } photos
} from { $deliveries ->
    [one] 1 delivery
   *[other] { $deliveries } deliveries
}; { $failed ->
    [one] 1 photo
   *[other] { $failed } photos
} couldn't be uploaded (see below).
upload-error-unauthorized = Discord rejected the bot token. Check the token and try again.
upload-error-missing-permission = The bot lacks a permission it needs in the proof forum (view, create posts, send messages, attach files).
upload-error-proof-forum-not-found = The proof forum or one of its customer posts no longer exists in Discord.
upload-error-discord-unavailable = Discord can't be reached right now ({ $detail }). Try again later.
upload-error-discord-unexpected = Discord gave an unexpected answer: { $detail }
upload-error-proof-folder-unreadable = The proof folder { $path } can't be read: { $detail }
upload-error-photo-unreadable = The photo { $path } can't be read: { $detail }
upload-error-photo-unconvertible = The HEIC photo { $path } can't be converted to JPEG, so it wasn't uploaded: { $detail }
upload-error-ledger = The upload record { $path } can't be read or saved: { $detail }
upload-error-settings-missing = The settings file { $path } is missing.
upload-error-settings-invalid = The settings file { $path } is invalid: { $detail }
upload-error-token-missing = The bot token isn't set (environment variable { $variable }).

## Deliveries table
deliveries-heading = Deliveries
deliveries-column-customer = Customer
deliveries-column-delivery-date = Delivery date
deliveries-column-photos = Photos
deliveries-column-pending = Pending
deliveries-column-status = Status
deliveries-column-discord = Discord
deliveries-status-uploaded = All uploaded
deliveries-status-pending = Pending
deliveries-status-error = Error
deliveries-status-empty = No photos
deliveries-open-in-discord = Open
deliveries-not-uploaded = Not in Discord yet
deliveries-filter-customer = Filter by customer
deliveries-filter-dates = Delivery dates
deliveries-scan-button = Scan again
deliveries-scanning = Scanning the proof folder…
deliveries-empty = No deliveries in the proof folder yet.
deliveries-none-match = No delivery matches the filter.
deliveries-shown = Showing { $shown } of { $total ->
    [one] 1 delivery
   *[other] { $total } deliveries
}.

## Delivery detail
delivery-detail-back = Back to deliveries
delivery-detail-customer = Customer
delivery-detail-delivery-date = Delivery date
delivery-detail-photos = Photos
delivery-detail-pending = Pending
delivery-detail-status = Status
delivery-detail-error = Last upload error
delivery-detail-open-in-discord = Open the customer post in Discord
delivery-detail-gone = This delivery is no longer in the proof folder.

## Dates, e.g. "17 December 2026"
date-long = { $day } { $month } { $year }
month-january = January
month-february = February
month-march = March
month-april = April
month-may = May
month-june = June
month-july = July
month-august = August
month-september = September
month-october = October
month-november = November
month-december = December
