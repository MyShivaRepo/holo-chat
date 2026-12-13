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

## Utilisation

Au premier lancement, choisis le nom sous lequel tes contacts te verront. **Settings**
contient **About Holo-Chat** (version), **About this User** (nom et QR code de contact) et
**About this Device** (nom et QR code de l'appareil).

Quatre sections : **My Devices**, **My Contacts**, **My Chats**, **Settings**.
Les deux applications doivent être ouvertes ; la première mise en relation peut
prendre plusieurs minutes.

- **Associer un appareil** : « My Devices » ; l'un touche « Show my Device's QR code », l'autre « Associate Device », puis « Associate ». Peu importe lequel
  est déjà associé : le nouveau rejoint les autres. Ce code donne accès à tous les
  contacts et conversations.
- **Ajouter un contact** : l'un touche « My Contacts » puis « Show my Contact's QR code » ;
  l'autre « Connect Contact ». Chacun donne son propre label au contact.
- Sans caméra (simulateur), coller le code.

Pour supprimer un contact, une conversation, un message ou un appareil, glisser la
ligne de droite à gauche puis toucher **Delete**. La suppression vaut pour vos
appareils seulement : elle masque les données sans les détruire chez votre contact.

Seule exception, le message : seul son auteur peut le supprimer, et il disparaît alors
chez les deux interlocuteurs. Il est masqué par l'application, pas détruit.

## hApp

Zomes dans `dna/zomes`, assemblage et tests dans `dna/pack`. Les tests jouent
plusieurs appareils sur le Mac et ont besoin d'Internet.

```bash
npm run test:happ
```
