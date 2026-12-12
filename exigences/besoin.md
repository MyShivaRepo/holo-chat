# holo-chat : expression du besoin

Holochain-powered chat for Apple devices.

## 1. Contexte
Application de messagerie pair-à-pair basée sur Holochain, sans serveur central,
pour les appareils Apple : **MacBook**, **iPhone**, **iPad**.

## 2. Vocabulaire
- **User** : une personne, identifiée par son identité propre.
- **Device** : un appareil Apple (MacBook, iPhone ou iPad) appartenant à un User.
  Un User peut posséder un ou plusieurs Devices, de types quelconques.

## 3. Besoins fondamentaux

### B1. Communication inter-utilisateurs
**User_A / Device_1 ↔ User_B / Device_1**
- User_A envoie un message depuis un de ses Devices et User_B le reçoit
  sur un de ses Devices, et inversement.
- La communication est pair-à-pair, sans serveur central.
- Les Devices concernés peuvent être de n'importe quel type Apple.

### B2. Synchronisation inter-appareils
**User_A / Device_1 ↔ User_A / Device_2**
- Un même User retrouve sur chacun de ses Devices le même historique
  de conversations et le même état (messages reçus, envoyés, lus).
- Un message envoyé ou reçu sur Device_1 apparaît sur Device_2, et inversement.
- La synchronisation fonctionne entre Devices de types différents
  (ex. iPhone ↔ MacBook, iPad ↔ iPhone).
- Un Device resté hors ligne se met à jour à sa reconnexion.
- **Association d'appareils** : l'un des Devices affiche un QR code, l'autre
  le scanne ; aucune saisie d'identifiant n'est nécessaire.
- **Contenu synchronisé** : la liste de mes Devices, mes conversations, les
  messages envoyés et reçus, et ce que j'ai lu.
- Un Device nouvellement associé reçoit l'historique antérieur.
- Sans serveur, un Device ne se met à jour que si un autre appareil détenant
  les données est allumé avec l'application ouverte.

### B3. Mise en relation par QR code
**User_A / Device_1 → User_B / Device_1**
- User_A affiche un QR code sur son Device ; User_B le scanne pour
  établir la conversation. Un seul scan suffit.
- Aucune saisie d'identifiant n'est nécessaire.
- Un Device sans caméra (ex. simulateur) peut afficher le QR code, ou
  rejoindre une conversation en collant le code.

## 4. Contraintes connues
- Cibles : macOS, iOS, iPadOS.
- Un conductor Holochain natif sur iOS est expérimental
  (voir l'issue de faisabilité à venir).
- Sur iOS, le nœud est actif uniquement quand l'app est au premier plan.

## 5. Hors périmètre / à préciser
- Conversations de groupe : non demandées pour l'instant.
- Pièces jointes, chiffrement de bout en bout, notifications : à préciser.
