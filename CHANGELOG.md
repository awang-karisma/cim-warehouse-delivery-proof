## [0.1.0-dev.6](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.1.0-dev.5...v0.1.0-dev.6) (2026-12-24)

### Features

* add supplier receipts workspace ([313458a](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/313458a638f80252f4d622b84ca6ccc2d707de0a))
* guide organization review workflow ([ffadb6b](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/ffadb6b5ef50a2701b070224e4ae948e05e9857e))

## [0.1.0-dev.5](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.1.0-dev.4...v0.1.0-dev.5) (2026-12-24)

### Features

* separate delivery and photo intake workspaces ([4e9203a](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/4e9203ab81f15930b0c62f6539e41d6d8634c6f7))

### Bug Fixes

* validate Windows intake paths from the drive root ([cb7fe37](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/cb7fe373ca840a3338598f87b6dc6dd3c24eed68))

## [0.1.0-dev.4](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.1.0-dev.3...v0.1.0-dev.4) (2026-12-22)

### Features

* add safe photo intake scanning ([3f3e7d2](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/3f3e7d221eed2f022036760b676d2d7e6914903b))
* preserve Customer identity across folder renames ([4def29d](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/4def29d874400ee5bcac5c7e1feb9d57596b62db))
* quarantine duplicate and unresolved intake photos ([7dd76a8](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/7dd76a833aed47b2d23a1346b22e9490ed3102ba))
* review and confirm photo organization sessions ([c70aa68](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/c70aa68ac94d58a3bce9893c3666275b2bb6a48c))
* review selected held photos ([0e522f7](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/0e522f775315dd96c88006f856c0c7198590cee0))

### Bug Fixes

* carry organizer customer decisions into uploads ([762113b](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/762113bdd2a80853fdb39a44c1b49d74b70eeaa4))
* handle unconfigured attention and pending alerts ([f86c629](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/f86c629f9e1112bc650ff64ff7b9392b7b013af5))
* harden intake boundaries and review paths ([b122022](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/b122022ea7adff81d89ad3a1e1032e0a5a97824e))
* keep organizer forum work off the UI thread ([8d2f755](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/8d2f755eae77ea13730450241c0eb9bf38ce90ef))
* prioritize complete filename timestamps ([1589d80](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/1589d80f404c9a4a36df244f64949dcf2826db96))
* recover photo organization safely after interruption ([5d756d6](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/5d756d6b167bd0a95c0cfcf8b6a076f9a3872e70))

## [0.1.0-dev.3](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.1.0-dev.2...v0.1.0-dev.3) (2026-12-18)

### Features

* **database:** keep the upload ledger in SQLite with frozen migrations ([8494be3](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/8494be31944d7b346813d49ad753e5944df43d2e))

## [0.1.0-dev.2](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.1.0-dev.1...v0.1.0-dev.2) (2026-12-18)

### Features

* **deliveries:** add the Deliveries table and Delivery detail view to the main window ([13c85a6](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/13c85a6baafb42e7397b534161583aae5f482a81))
* **deliveries:** report unplaced photos ([11ada0f](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/11ada0ff0f17d5721138adceb3c839d85aa1be20))
* **discord:** retry transient Discord failures and keep failed photos pending ([148af5e](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/148af5ea619b581e399095101281fb0b91ddfa97))
* **log:** write a bounded English log file without the bot token ([bc0e742](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/bc0e74272ab6ef4b8cde9fb4af9e0b99d3310b79))
* **setup:** complete first-run wizard and settings ([e9a0a76](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/e9a0a763eafe3ac2424cb4c87aa5e6e2596f4f95))
* **shell:** show problems staff must fix in the window and tray tooltip ([d3321fb](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/d3321fb7ae386ea75b68e79800840f9a729c1c55))
* **upload:** link scanned Deliveries to their Customer Post and name a failed Delivery ([e0d2058](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/e0d205823268bf98d6816ce64fed3e8d69d32e53))
* **upload:** upload HEIC photos as upright JPEGs ([d258ce4](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/d258ce43d6a6b82ac15a6636ad303bfdbc8105c5))

### Bug Fixes

* **setup:** apply Discord permission overwrites in order ([3f389ce](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/3f389cef1cb600b7054454a8e88182fddecbdb9d))
* **setup:** collapse the nested invite check for clippy ([4fcaa72](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/4fcaa7243c0dbd715b51b6ec95155da91e5527f7))
* **setup:** preserve selections and settings lifecycle ([18ee77b](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/18ee77b83dc193036948a39a60d02a4f83c6a7ae))

## [0.1.0-dev.1](https://github.com/awang-karisma/cim-warehouse-delivery-proof/compare/v0.0.0...v0.1.0-dev.1) (2026-12-17)

### Features

* **heic:** add the --heic-only HEIC to JPEG smoke-test mode ([5d863ef](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/5d863efa373f3e5627983e7dd5939e4bbce3aadb))
* **heic:** merge HEIC to JPEG conversion and Windows libheif packaging ([178affd](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/178affd4950a019c7a0fe333e28c9c9e01a0baec))
* **shell:** add the tray app shell with Indonesian and English translation ([28d29f1](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/28d29f133a5332d802c4652ed582caf5a077d9f4))
* **shell:** merge the tray app shell with Indonesian and English translation ([2e69d7b](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/2e69d7b37213d13802fe6c67921e70fef070ce4a))
* **upload:** add the "Upload now" window and temporary settings ([31dc2fb](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/31dc2fb062f9fe8f0e2cc095f79e639018977c63))
* **upload:** add the upload engine, Proof Forum port and upload ledger ([755dc19](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/755dc197ba7a5f8117ae7c1f649535d30c25ce0b))
* **upload:** show "Upload now" in the main window with translated results ([91d54ac](https://github.com/awang-karisma/cim-warehouse-delivery-proof/commit/91d54ac8eeb8c7f518997a3f9da730d7423ee9b0))
