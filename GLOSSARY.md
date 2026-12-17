# Delivery Proof Archive

Delivery staff take photos as proof that a delivery happened. This context covers organizing those photos per customer and per delivery date, and keeping them backed up on the company's Discord server.

## Language

**Customer**:
An organization that receives deliveries, identified by its name (e.g. "Puskesmas Ubung").
_Avoid_: Client, recipient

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

**Delivery Folder**:
A folder at `<Proof Folder>/<Customer name>/<YYYY-MM-DD>/` holding the Proof Photos of one Delivery.
_Avoid_: Date folder

**Pending Photo**:
A Proof Photo in a Delivery Folder that has not yet been uploaded to its Customer Post.
_Avoid_: Queued photo, new photo

**Unplaced Photo**:
A photo in the Proof Folder that is not inside a validly named Delivery Folder, so it can't be attributed to a Delivery and is not uploaded.
_Avoid_: Orphan, unsorted photo

## Discord

**Proof Forum**:
The single Discord forum channel, inside a configured category, that holds every Customer Post.
_Avoid_: Forum (on its own), archive channel

**Customer Post**:
The post in the Proof Forum for one Customer, titled exactly with the Customer's name, holding that Customer's Proof Photos as messages labelled with their Delivery Date in Indonesian format (e.g. "17 Desember 2026").
_Avoid_: Thread, forum (for a single Customer), customer channel
