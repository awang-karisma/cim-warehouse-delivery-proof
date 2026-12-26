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
tray-uploads-stopped = Uploads stopped
# Tooltip while nothing is uploading and nothing needs staff.
tray-tooltip-idle = { $app }: idle, watching for new photos
# Tooltip during an upload pass.
tray-tooltip-uploading = { $app }: uploading photos…

## Main window
# Sidebar pages, top to bottom; Settings sits at the bottom of the sidebar.
page-attention = Needs attention
page-photo-intake = Photo Intake
page-deliveries = Deliveries
page-supplier-receipts = Supplier Receipts
page-settings = Settings
# Needs attention page: everything staff must resolve, grouped by kind.
attention-none-title = All clear
attention-none = Nothing needs attention.
attention-intro = Resolve these so photos can be organized and archived.
attention-check-failed = { $archive }: the identity check failed; it will be retried
attention-group-identity = Folder identity problems
attention-group-similar = Similar names
attention-group-held = Held photos
attention-group-unplaced = Unplaced photos
attention-card-folder = Folder: { $folder }
attention-choose = Choose an action…
attention-search = Search…
attention-confirm = Apply
attention-rename-kept = The Discord name was kept. Update the Discord post when you're ready.
attention-duplicate-hint = Remove the copied .metadata marker from the folder that isn't this Customer's, then rescan.
attention-supplier-duplicate-hint = Remove the copied .metadata marker from the folder that isn't this Supplier's, then rescan.
attention-open-held-review = Open the held photos review
attention-open-session = Open the Photo Intake session
attention-reveal = Open folder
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
upload-now-button = Upload now
upload-now-running = Uploading…
# During a pass: photos uploaded of those found pending, and the Delivery being uploaded.
upload-progress = Uploading { $done } of { $total ->
    [one] { $total } photo
   *[other] { $total } photos
}: { $name }, { $date }
# Shown at the top of the window until a pass succeeds again.
upload-stopped = Uploads have stopped until this is fixed: { $problem }
# Status bar and the banner of a stopped upload.
status-idle = Nothing is uploading
status-stopped = Stopped
upload-now-tooltip = Upload every archive now
upload-now-menu = Upload only one archive
banner-open-settings = Open Settings
banner-retry = Try again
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
} couldn't be uploaded (hover this status for details).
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
free-space-error-delivery-gone = The delivery { $customer } on { $date } is no longer in the folder.
upload-error-supplier-details = Supplier receipts have no responsible staff or courier.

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

## Unplaced photos and customer name warnings
unplaced-reason-root = This photo is directly in the proof folder; move it into a customer and delivery date folder.
unplaced-reason-customer-folder = This photo is directly in a customer folder; move it into a delivery date folder.
unplaced-reason-invalid-date-format = The delivery folder name must use YYYY-MM-DD.
unplaced-reason-impossible-date = The delivery folder has an impossible date.
unplaced-reason-future-date = The delivery folder date is in the future.
unplaced-reason-too-deep = This photo is nested below the delivery folder.
unplaced-reason-customer-name-too-long = The customer folder name is too long for a Discord post title.
customer-name-warning = Customer folder “{ $customer }” resembles the existing Discord post “{ $existing }” in case or spacing. They will not be merged.
customer-warning-lookup-error = Customer name warnings could not be checked: { $problem }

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
delivery-details-heading = Responsible staff and courier
delivery-details-hint = Both may stay empty: uploads never wait for them. Saving updates this delivery's messages in Discord.
delivery-details-staff = Responsible staff
delivery-details-courier = Courier (optional, e.g. BSA)
delivery-details-save = Save names
delivery-details-loading = Loading…
delivery-details-saving = Saving and updating Discord…
delivery-details-saved = Saved.

## Verify and free space (a section of the delivery detail)
free-space-verify-button = Check Discord copies
free-space-verify-running = Checking the Discord copies…
free-space-verify-result = { $verified ->
    [one] 1 photo is
   *[other] { $verified } photos are
} safely in Discord. { $missing ->
    [0] Nothing is missing.
    [one] 1 photo was missing and will be uploaded again.
   *[other] { $missing } photos were missing and will be uploaded again.
}
free-space-button = Free space…
free-space-nothing = No photo here is uploaded yet, so there is nothing to free.
free-space-dialog-title = Delete { $photos ->
    [one] 1 photo
   *[other] { $photos } photos
} ({ $size }) from this computer?
free-space-dialog-description = Each photo is checked in Discord first; any photo whose Discord copy is missing is kept. Nothing is deleted in Discord.
free-space-confirm-button = Delete { $photos ->
    [one] 1 photo
   *[other] { $photos } photos
}
free-space-cancel = Cancel
free-space-running = Checking Discord, then deleting…
free-space-result = Deleted { $photos ->
    [one] 1 photo
   *[other] { $photos } photos
} and freed { $size }.
free-space-folder-removed = The folder was empty and has been removed.
free-space-folder-kept = The folder still holds other files, so it was kept.
free-space-kept-pending = Kept { $file }: not uploaded yet.
free-space-kept-missing = Kept { $file }: its Discord copy is missing, so it will be uploaded again.
free-space-kept-unverifiable = Kept { $file }: the app doesn't know which Discord post to check.
free-space-kept-changed = Kept { $file }: the file changed after it was checked.
free-space-kept-not-deleted = Kept { $file }: it could not be deleted (it may be open in another program).
free-space-size-kb = { $amount } KB
free-space-size-mb = { $amount } MB

## Delivery gallery
gallery-title = Photos in Discord
gallery-loading = Loading photos from Discord…
gallery-empty = No photos of this delivery have been uploaded yet.
gallery-missing = Missing in Discord
gallery-error = The photos could not be loaded from Discord.
gallery-reload = Reload photos
gallery-close = Close
gallery-enlarged = Enlarged photo: { $name }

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

## First-run setup
setup-heading = Set up Bukti Kirim
setup-step-language = Language
setup-step-folder = Proof Folder
setup-step-token = Bot token
setup-step-invite = Invite bot
setup-step-discord = Discord destination
setup-step-start = Start with computer
setup-language-help = Choose the language for the app.
setup-folder-picker = Choose the Proof Folder
setup-no-folder = No Proof Folder selected
setup-choose-folder = Choose Proof Folder
setup-token-help = Paste the token for the Discord bot used by this app.
setup-token-placeholder = Discord bot token
setup-token-required = Enter a bot token first.
setup-token-valid = The bot token is valid.
setup-token-invalid = Discord rejected this bot token.
setup-check-token = Check token
setup-invite-help = Invite the bot to your company server. This step moves on by itself once the bot is on a server.
setup-private-bot-help = If Public Bot is off, only the bot owner can invite it. Ask the owner to open this link or enable Public Bot in the Discord Developer Portal.
setup-invite-again = Invite bot again
setup-invite-another = Invite to another server
setup-open-invite = Open Discord invite
setup-check-again = Check again
setup-servers-loaded = Discord servers loaded.
setup-discord-error = Discord could not be reached. Try again.
setup-server-help = Choose the server and the Proof Forum for the archive.
setup-start-help = The app can start in the tray when the computer starts.
setup-folder-required = Choose a Proof Folder.
setup-fields-required = Complete the required setup fields.
setup-save-error = Setup could not be saved. Check the folder and credential store.
setup-saved = Setup saved.
setup-back = Back
setup-next = Next
setup-save = Save and start
setup-permissions-ok = The bot has the required permissions.
setup-permissions-missing = The bot is missing permissions for this Proof Forum.
setup-server-label = Server
setup-forum-label = Proof Forum
setup-start-enabled = Start with computer: On
setup-start-disabled = Start with computer: Off
setup-step-supplier = Supplier archive (optional)
setup-folder-help = Choose the folder where delivery proof photos are kept.
setup-supplier-help = Only if you also archive supplier receipts. Choose the Supplier Folder and its Supplier Proof Forum, or press Next to skip.
setup-supplier-skip = Clear the Supplier Folder
setup-invite-pending = The bot is not on any server yet. Invite it, then check again.
setup-checking = Checking…
setup-server-placeholder = Choose a server
setup-forum-placeholder = Choose a Proof Forum
setup-show-ids = Show IDs
setup-hide-ids = Hide IDs
setup-server-id-placeholder = Server ID
setup-forum-id-placeholder = Proof Forum ID


intake-heading = Photo Intake Organizer
intake-folder = Photo Intake Folder
intake-duplicates-folder = Duplicates folder
intake-holding-folder = Photo Holding Folder
intake-folder-unset = Not configured
intake-folder-choose = Choose folder
intake-scan = Scan Photo Intake Folder
intake-scanning = Scanning for Proof Photos...
intake-review-empty = No Proof Photos found in the Photo Intake Folder.
intake-scan-error = Could not scan { $path }: { $detail }
intake-folder-overlap = Choose a Photo Intake Folder separate from the Proof Folder and not inside a managed output folder: { $path }
intake-holding-overlap = Choose a Photo Holding Folder outside the Photo Intake Folder: { $path }
intake-warning-missing-date = Missing date
intake-warning-missing-time = Missing capture time
intake-warning-conflict = Filename and EXIF disagree
intake-gps-evidence = GPS evidence
intake-candidate-time = Candidate capture time: { $time }


error-customer-identity = Resolve Customer identity warnings before uploading.
identity-missing-marker = { $customer }: the Customer identity marker is missing.
identity-altered-marker = { $customer }: the Customer identity marker was altered.
identity-duplicate-post = { $customer }: the Customer Post is linked to more than one folder.
identity-unknown-post = { $customer }: the marker names an unknown Customer Post.
identity-ambiguous-history = { $customer }: historical Customer identity needs staff resolution.
identity-missing-folder = { $customer }: the linked Customer folder is missing or renamed without its marker.
identity-restore = Restore marker
identity-unresolved-customer = { $customer }: select a Customer Post if this is a renamed folder.
identity-link-post = Link to { $title } ({ $id })
identity-acknowledge-missing = Keep historical uploads without a folder
identity-link-history = Assign to { $folder } / { $title } ({ $id })
identity-renamed = Customer folder changed from { $old } to { $customer }; Discord may still use the old name.
identity-update-discord = Update Discord Customer Post
identity-keep-discord = Keep Discord name
tray-identity-attention = Bukti Kirim: Customer identity needs attention
intake-attention-ok = OK
identity-attention-notice = Customer identity needs attention. Open Needs attention to resolve it.
error-supplier-identity = Resolve Supplier identity warnings before uploading.
supplier-identity-missing-marker = { $customer }: the Supplier identity marker is missing.
supplier-identity-altered-marker = { $customer }: the Supplier identity marker was altered.
supplier-identity-duplicate-post = { $customer }: the Supplier Post is linked to more than one folder.
supplier-identity-unknown-post = { $customer }: the marker names an unknown Supplier Post.
supplier-identity-ambiguous-history = { $customer }: historical Supplier identity needs staff resolution.
supplier-identity-missing-folder = { $customer }: the linked Supplier folder is missing or renamed without its marker.
supplier-identity-unresolved = { $customer }: select a Supplier Post if this is a renamed folder.
supplier-identity-renamed = Supplier folder changed from { $old } to { $customer }; Discord may still use the old name.
supplier-identity-update-discord = Update Discord Supplier Post
tray-supplier-identity-attention = Supplier identity needs attention
supplier-identity-attention-notice = Supplier identity needs attention. Open Needs attention to resolve it.

intake-session-error = Could not start the organization session: { $detail }
intake-similar = Similar Customers — select an existing Customer or explicitly create a new one
intake-create-customer = Create new Customer
intake-link-post = Link existing Customer Post
intake-block-customer = Every group needs a Customer.
intake-block-customer-choice = Select an existing Customer or explicitly create one.
intake-block-date = Every group needs a Delivery Date.
intake-block-invalid-customer = Invalid Customer.
intake-block-date-review = Confirm or override the Delivery Date for photos with warnings.
intake-block-staff = Groups for one Delivery have conflicting Responsible Staff.
intake-block-post-missing = The selected Customer Post was not found in the Proof Forum.
intake-block-post-linked = The Customer Post is already linked to another Customer.
intake-block-already-linked = A linked Customer cannot be created as a new Customer.
intake-block-post-choice = Choose an existing Customer Post or explicitly create a new Customer.
intake-block-post-changed = Customer Post candidates changed; review them again.
intake-session-busy = Working with the Proof Forum and local files…
intake-ready-to-scan = Ready to scan the Photo Intake Folder.
intake-configure-folder-first = Choose a Photo Intake Folder in Settings, under Photo Intake, to begin.
intake-step-review = Review groups
intake-step-resolve = Resolve warnings
intake-step-final = Final review
intake-step-current = current
intake-step-complete = complete
intake-step-upcoming = next
intake-confirming = Confirming the organization and moving photos…
intake-final-reviewing = Checking Customer Posts and delivery details…
intake-session-results-heading = Results that need your attention
intake-final-summary-heading = Final review
intake-final-group = Group { $number }
intake-group-posts = Customer Post options
intake-group-block-customer = Group { $number }: choose a Customer.
intake-group-block-date = Group { $number }: confirm a Delivery Date.
intake-group-block-failure = { $path }: { $detail }
intake-blockers-heading = { $count ->
    [one] 1 blocker
   *[other] { $count } blockers
    }
intake-no-obvious-blockers = No missing Customer or Delivery Date. Final review will check Customer Posts too.
intake-no-blockers = No blockers found. You can confirm this organization.
intake-merge = Merge with next group
intake-cancel-session = Cancel session
intake-final-review = Review before confirmation
intake-final-instruction = Review the summary and resolve any blockers before confirming to move the photos.
intake-confirm-session = Confirm and move photos
intake-final-back = Back to editing
intake-retry-session = Retry moving photos
intake-hold-group = Hold this group
intake-to-hold = To be held
intake-held-notice = Photo needs review
intake-move-failure = Photo could not be moved; retry
intake-reason-date = Missing date
intake-reason-conflict = Filename and EXIF conflict
intake-reason-customer = Unknown Customer
intake-reason-manual = Manual hold
intake-duplicate-result = Exact SHA-256 match: { $duplicate }; retained { $retained }
intake-attention-notice = Photo organization needs attention.
intake-held-menu = Held Photos
intake-new-menu = Intake
intake-held-start = Review selected photos
intake-groups-heading = Groups ({ $count })
intake-group-number = Group { $number }
intake-no-customer = (no Customer yet)
intake-no-date = no date yet
intake-no-staff = no staff
intake-photo-count = { $count ->
    [one] 1 photo
   *[other] { $count } photos
    }
intake-status-ready = Ready
intake-status-warning = Warning
intake-status-incomplete = Incomplete
intake-field-customer = Customer
intake-field-date = Date
intake-field-staff = Responsible Staff
intake-customer-placeholder = Choose a Customer…
intake-customer-search = Search, or type a new Customer…
intake-customer-create-label = Create a new Customer from the typed name
intake-date-placeholder = Choose a date
intake-staff-placeholder = Choose staff
intake-staff-search = Search, or type a staff name…
intake-staff-add-label = Add the typed staff name
intake-session-staff-label = Staff for every group
intake-select-all = Select all
intake-select-none = Clear selection
intake-split-here = Split here
intake-split-tooltip = The first selected photo and every photo after it become a new group
intake-move-menu = Move to
intake-move-target = Group { $number } · { $customer }
intake-hold-picked = Hold selected photos
intake-picked-count = { $count } selected
intake-warning-title = Check the date
intake-warning-count = { $count ->
    [one] 1 photo
   *[other] { $count } photos
    }: { $warning }
intake-date-confirm = This date is right
intake-thumbnail-failed = Can't be shown
intake-held-empty = No held photos to review.
preview-open = View full size (or double-click the photo)
preview-position = { $index } of { $count }
preview-previous = Previous photo (←)
preview-next = Next photo (→)
preview-zoom-in = Zoom in (+)
preview-zoom-out = Zoom out (−)
preview-fit = Fit
preview-actual-size = Actual size (1)
preview-close = Close
preview-loading = Loading the photo…
preview-hint = Ctrl + scroll to zoom, drag to move around, double-click for actual size. Esc closes.

## Supplier receipts
supplier-receipts-heading = Supplier Receipts
supplier-not-configured = Supplier receipts are not configured. Set a Supplier Folder and a distinct Supplier Proof Forum in Settings.
supplier-settings-help = Optional supplier archive
supplier-folder-picker = Choose the Supplier Folder
supplier-folder-unset = Not configured
supplier-folder-choose = Choose Supplier Folder
supplier-settings-required = Set both the Supplier Folder and Supplier Proof Forum, or leave both empty.
supplier-permissions-checking = Checking the bot's permissions in the Supplier Proof Forum…
supplier-permissions-missing = The bot lacks permissions in the Supplier Proof Forum. Give it View Channel, Send Messages, Send Messages in Threads, Create Public Threads, Attach Files and Read Message History there.
supplier-forum-check-failed = Could not check the Supplier Proof Forum. Make sure the forum ID is right and belongs to this server.
supplier-settings-distinct = Supplier Folder and Supplier Proof Forum must be distinct from the Customer archive.
supplier-column-supplier = Supplier
supplier-column-arrival-date = Arrival date
supplier-column-photos = Photos
supplier-column-pending = Pending
supplier-column-status = Status
supplier-column-discord = Discord
supplier-open-in-discord = Open
supplier-filter-supplier = Filter by supplier
supplier-filter-dates = Arrival dates
supplier-scan-button = Scan again
supplier-scanning = Scanning the Supplier Folder…
supplier-shown = Showing { $shown } of { $total } suppliers.
supplier-empty = No supplier receipts in the Supplier Folder yet.
supplier-none-match = No supplier matches the filter.
supplier-status-uploaded = All uploaded
supplier-status-pending = Pending
supplier-status-error = Error
supplier-status-empty = No photos
supplier-unplaced-reason-root = This photo is directly in the Supplier Folder; move it into a supplier and arrival date folder.
supplier-unplaced-reason-supplier-folder = This photo is directly in a Supplier folder; move it into an arrival date folder.
supplier-unplaced-reason-invalid-date-format = The arrival folder name must use YYYY-MM-DD.
supplier-unplaced-reason-impossible-date = The arrival folder has an impossible date.
supplier-unplaced-reason-future-date = The arrival folder date is in the future.
supplier-unplaced-reason-too-deep = This photo is nested below the arrival folder.
supplier-unplaced-reason-name-too-long = The supplier folder name is too long for a Discord post title.
supplier-detail-back = Back to supplier receipts
supplier-detail-supplier = Supplier
supplier-detail-arrival-date = Arrival date
supplier-detail-photos = Photos
supplier-detail-pending = Pending
supplier-detail-status = Status
supplier-detail-error = Last upload error
supplier-detail-open-in-discord = Open the supplier post in Discord
supplier-detail-gone = This receipt is no longer in the Supplier Folder.
supplier-not-uploaded = Not in Discord yet

## Deliveries table: columns, empty states, shortcuts
deliveries-column-staff = Responsible staff
deliveries-column-courier = Courier
deliveries-empty-title = No deliveries yet
deliveries-empty-description = Put photos in the Proof Folder, inside a Customer folder and then a date folder (YYYY-MM-DD), then scan again.
supplier-empty-title = No supplier receipts yet
supplier-empty-description = Put photos in the Supplier Folder, inside a supplier folder and then an arrival date folder (YYYY-MM-DD), then scan again.
table-no-match-title = Nothing matches
table-clear-filters = Clear filters
table-scan-failed-title = The folder cannot be read
table-open-settings = Open Settings
supplier-not-configured-title = The supplier archive is not set up
table-shortcut-search = Search
table-shortcut-rescan = Scan again

## Settings
settings-section-discord = Discord connection
settings-section-folders = Folders
settings-section-photo-intake = Photo Intake
settings-section-language-startup = Language and startup
settings-save = Save
settings-discard = Discard
settings-cancel = Cancel
settings-saved = Changes saved.
settings-save-error = Could not save the settings: { $detail }
settings-unsaved-title = Save changes?
settings-unsaved-description = There are unsaved changes in { $section }.
settings-unsaved-hint = There are unsaved changes.
settings-discord-description = Save checks the token, the server and the bot's permissions in both forums first. If a check fails, nothing is saved.
settings-token = Bot token
settings-token-save-error = Could not store the bot token in the credential store: { $detail }
settings-supplier-forum = Supplier Proof Forum
settings-supplier-forum-help = A separate forum for supplier receipt photos (optional).
settings-supplier-forum-none = None
settings-discord-pick = Choose…
settings-discord-reload = Reload the lists from Discord
settings-discord-loading = Loading the lists from Discord…
settings-discord-checking = Checking the Discord connection…
settings-discord-server-missing = The bot is not on this server. Invite the bot to it, or choose another server.
settings-discord-forum-missing = This Proof Forum is not a forum on the chosen server.
settings-folders-description = The folders where proof photos are put to be uploaded.
settings-folder-proof = Proof Folder
settings-folder-supplier = Supplier Folder
settings-folder-supplier-help = The folder for supplier receipt photos (optional), apart from the Proof Folder.
settings-folder-clear = Clear
settings-intake-description = The folders phone photos are copied to, and how photos are grouped.
settings-intake-gap = Inactivity gap (minutes)
settings-intake-gap-help = Photos taken further apart than this start a new group.
settings-intake-session-open = Finish or cancel the session on Photo Intake first, then change its folders.
settings-start-error = Could not change start with computer: { $detail }
settings-about-tray = Closing the window doesn't stop Bukti Kirim: it keeps running in the tray. Choose "Quit" in the tray menu to stop it.
