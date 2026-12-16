# holo-chat

Holochain-powered chat for all devices. Requirements (in French):
[exigences](exigences/besoin.md).

## Download

Test builds for platforms are on the
[Releases page](https://github.com/MyShivaRepo/holo-chat/releases). Each release
explains how to install it. There are builds for Mac (Apple silicon and Intel), Windows and Linux. Only the Apple silicon build has been used by hand.

## Build (iOS)

```bash
npm install
```

```bash
APPLE_DEVELOPMENT_TEAM=<team> npm run build:ios -- --debug --target aarch64-sim
```

```bash
APPLE_DEVELOPMENT_TEAM=<team> npm run build:ios -- --debug --export-method debugging
```

## Build (macOS)

```bash
npm run build:mac -- --debug
```

The application is produced in `target/debug/bundle/macos/holo-chat.app`.

## Usage

On first launch, choose the name your contacts will see. **Settings** contains
**About Holo-Chat** (version), **About this User** (name and contact QR code) and
**About this Device** (name and device QR code).

Four sections: **Devices**, **Contacts**, **Chats**, **Settings**.
Both applications must be open; the first connection can take several minutes.

- **Associate a device**: in “Devices”, one taps “Show my Device's QR code”,
  the other “Associate Device”, then “Associate”. It does not matter which one is
  already associated: the new one joins the others. This code gives access to all
  contacts and conversations.
- **Add a contact**: one taps “Contacts” then “Show my Contact's QR code”;
  the other taps “Connect Contact”. Each gives their own label to the contact.
- Without a camera (simulator), paste the code.

The text of a message can be selected, in whole or in part, and copied. With a
mouse, delete a message by dragging from the empty part of its row.

To delete a contact, a conversation, a message or a device, swipe the row from
right to left, then tap **Delete**. The deletion applies to your devices only: it
hides the data without destroying it on your contact's side.

Messages are the one exception: only the author can delete a message, and it then
disappears for both people. The application hides it; it is not destroyed.

## hApp

Zomes are in `dna/zomes`, packaging and tests in `dna/pack`. The tests simulate
several devices on the Mac and need Internet access.

```bash
npm run test:happ
```
