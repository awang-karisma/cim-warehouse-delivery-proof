# Delivery Proof Archive

The warehouse keeps photo evidence of outbound deliveries and inbound supplier receipts in separate archives on the company's Discord server.

## Language

**Customer**:
An organization that receives deliveries, identified by its name (e.g. "Puskesmas Ubung").
_Avoid_: Client, recipient

**Supplier**:
An organization that supplies goods received at the warehouse. If an organization is also a **Customer**, its supplier receipts and customer deliveries belong to separate archives.
_Avoid_: Courier

**Supplier Receipt**:
An inbound receipt of goods from a **Supplier** at the warehouse, documented with photos taken during unboxing.
_In Indonesian_: penerimaan barang
_Avoid_: Delivery, invoice, barang masuk (clashes with "Foto Masuk")

**Delivery Staff**:
A company employee who makes deliveries and takes the photos that prove them.
_Avoid_: Driver, courier, user

**Responsible Staff**:
The Delivery Staff member named as responsible for a Delivery; may be unassigned at upload time and filled in later.
_Avoid_: Uploader, owner, author

**Courier**:
An external delivery company (e.g. "BSA") that carried a Delivery on the company's behalf; optional on a Delivery, alongside Responsible Staff.
_Avoid_: Expedition, vendor, ekspedisi

**Proof Photo**:
A photo taken by Delivery Staff as evidence that a delivery was made to a Customer.
_Avoid_: Picture, image, photo proof, attachment

**Delivery Date**:
The calendar date, in the company's local timezone, on which a delivery to a Customer was made.
_Avoid_: Upload date, sync date

**Delivery**:
All deliveries to one Customer on one Delivery Date, together with their Proof Photos; a second visit on the same day belongs to the same Delivery.
_Avoid_: Trip, visit, shipment, batch

## Local folders

**Proof Folder**:
The root folder on a computer, chosen during first setup, where Delivery Staff put Proof Photos to be uploaded.
_Avoid_: Root, inbox, sync folder
**Photo Intake Folder**:
A configurable folder where Delivery Staff copy a flat dump of Proof Photos from one or more phones before the photos are organized into Delivery Folders.
_Avoid_: Phone import folder, inbox
**Photo Review Group**:
A temporary set of Proof Photos grouped by candidate Delivery Date and capture-time proximity before a Customer is assigned.
_Avoid_: Date folder, batch

**Organization Session**:
One staff member's act of reviewing and assigning Customers to one or more Photo Review Groups from a Photo Intake Folder.
_Avoid_: Import session, upload session
**Photo Holding Folder**:
A configurable folder outside the active Photo Intake Folder where unresolved Proof Photos are kept for a later review, together with the reason they were held.
_Avoid_: Recycle bin, unsorted folder

**Delivery Folder**:
A folder at `<Proof Folder>/<Customer name>/<YYYY-MM-DD>/` holding the Proof Photos of one Delivery.
_Avoid_: Date folder

**Supplier Folder**:
The separate local folder where staff keep unboxing photos, organized by **Supplier** and the date the warehouse received the goods.

**Identity Marker**:
The app-owned `.metadata` file in a Customer folder or a Supplier's folder in the Supplier Folder, written once its Customer Post or Supplier Post exists. It holds the post's Discord ID, the last known folder name, a version and an integrity value, so a renamed, copied or edited folder is noticed instead of uploading into a new or wrong post. Customer and Supplier identities are kept apart.
_Avoid_: Metadata file, sidecar

**Pending Photo**:
A Proof Photo in a Delivery Folder that has not yet been uploaded to its Customer Post.
_Avoid_: Queued photo, new photo

**Unplaced Photo**:
A photo in the Proof Folder that is not inside a validly named Delivery Folder, so it can't be attributed to a Delivery and is not uploaded.
_In Indonesian_: foto yang belum ditempatkan
_Avoid_: Orphan, unsorted photo

**Attention Item**:
Something staff must resolve by hand before photos can be organized or archived: an identity problem with a Customer or Supplier folder, a similar-name decision, a held photo, or an Unplaced Photo. A stopped upload is not an Attention Item.
_In Indonesian_: perlu perhatian
_Avoid_: Alert, warning, problem, issue

## Discord

**Proof Forum**:
The single Discord forum channel, inside a configured category, that holds every Customer Post.
_Avoid_: Forum (on its own), archive channel

**Customer Post**:
The post in the Proof Forum for one Customer, titled exactly with the Customer's name, holding that Customer's Proof Photos as messages labelled with their Delivery Date in Indonesian format (e.g. "17 Desember 2026").
_Avoid_: Thread, forum (for a single Customer), customer channel

**Supplier Proof Forum**:
The Discord forum channel that holds evidence of **Supplier Receipts**, separate from the **Proof Forum** on the same company server.

**Supplier Post**:
The post in the **Supplier Proof Forum** for one **Supplier**, titled exactly with the Supplier's name, holding its Supplier Receipt photos as messages labelled with the Indonesian receipt date.
_Avoid_: Supplier thread, Customer Post (for a Supplier)
