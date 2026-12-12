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

## hApp

Zomes dans `dna/zomes`, assemblage et tests dans `dna/pack`. Les tests jouent
plusieurs appareils sur le Mac et ont besoin d'Internet.

```bash
npm run test:happ
```
