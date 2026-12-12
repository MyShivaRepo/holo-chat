# holo-chat

Holochain-powered chat for Apple devices. Besoin : [exigences](exigences/besoin.md).

## Construire (iOS)

```bash
npm install
```

```bash
APPLE_DEVELOPMENT_TEAM=<équipe> npm run build:ios -- --debug --target aarch64-sim
```

```bash
APPLE_DEVELOPMENT_TEAM=<équipe> npm run build:ios -- --debug --export-method debugging
```

## Construire (macOS)

```bash
npm run build:mac -- --debug
```

L'application est produite dans `target/debug/bundle/macos/holo-chat.app`.

## Associer mes appareils

Sur le premier appareil : « Mes appareils » puis « Associer un appareil ». Sur le
second : « Scanner un QR code » (ou coller le code), puis « Associer ». Les deux
applications doivent être ouvertes ; la première mise en relation peut prendre
plusieurs minutes. Ce code donne accès à toutes les conversations.

## hApp

Zomes dans `dna/zomes`, assemblage et tests dans `dna/pack`. Les tests jouent
plusieurs appareils sur le Mac et ont besoin d'Internet.

```bash
npm run test:happ
```
