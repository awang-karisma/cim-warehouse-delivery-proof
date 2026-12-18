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
