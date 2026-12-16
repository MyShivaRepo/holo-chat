# holo-chat : expression du besoin

Holochain-powered chat for Apple, Windows and Linux devices.

## 1. Contexte
Application de messagerie pair-à-pair basée sur Holochain, sans serveur central,
pour les appareils Apple (**MacBook**, **iPhone**, **iPad**) et les ordinateurs
sous **Windows** et **Linux**.

## 2. Vocabulaire
- **User** : une personne, identifiée par son identité propre.
- **Device** : un appareil (MacBook, iPhone, iPad, PC Windows ou Linux)
  appartenant à un User.
  Un User peut posséder un ou plusieurs Devices, de types quelconques.

## 3. Besoins fondamentaux

### B1. Communication inter-utilisateurs
**User_A / Device_1 ↔ User_B / Device_1**
- User_A envoie un message depuis un de ses Devices et User_B le reçoit
  sur un de ses Devices, et inversement.
- La communication est pair-à-pair, sans serveur central : aucun serveur ne
  conserve de messages, de contacts ni de comptes, qui restent sur les Devices.
- Deux services réseau sont néanmoins utilisés : la **mise en relation**
  (*bootstrap*), pour que les Devices se trouvent, et le **relais**, quand ils ne
  peuvent pas se connecter directement. Ils ne lisent pas le contenu, qui est
  chiffré, mais voient des adresses réseau, des horaires et des volumes. Ce sont
  aujourd'hui les serveurs d'essai de Holochain : à remplacer avant toute
  publication.
- Les Devices concernés peuvent être de n'importe quel type.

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

### B4. Interface utilisateur
L'interface ne doit pas être ambiguë : ajouter un **contact** (une autre personne)
et associer un **appareil** (soi-même) sont deux actions distinctes.

- **Langue** : toute l'interface est en anglais.
- **Navigation** : quatre sections en bas de l'écran, sur chaque application
  (mobile et ordinateur) : **Devices**, **Contacts**, **Chats**, **Settings**.
- **Icônes** : chaque section porte une icône moderne au-dessus de son libellé :
  **Devices**, un ordinateur portable et un smartphone ; **Contacts**, une
  tête de personne stylisée, sans genre ; **Chats**, deux bulles de
  conversation imbriquées ; **Settings**, un engrenage stylisé.
- **Copie** : le texte d'un message peut être sélectionné, en tout ou partie,
  puis copié.
- **Liens** : les adresses web contenues dans un message sont cliquables et
  s'ouvrent dans le navigateur de l'appareil.
- **Devices** : tous les appareils d'un même User (soi-même), y compris
  l'appareil courant. Le bouton **Associate Device** lit le QR code d'un autre
  appareil. Tout appareil, associé ou non, peut afficher son code
  (**Show my Device's QR code**) ; c'est toujours le nouvel appareil qui rejoint
  ceux déjà associés. Tant que les appareils ne se sont pas trouvés,
  l'application indique **Waiting for your other devices…**.
- **Contacts** : tous mes contacts. Le bouton **Connect Contact** lit le
  QR code du contact, qui est alors ajouté à la liste.
- Il est possible d'associer un **label** à chaque contact. Ce label est privé
  et partagé entre mes appareils.
- Chaque application peut afficher son propre QR code pour être lue :
  **Show my Device's QR code** (Devices), **Show my Contact's QR code** (Contacts).
- **Chats** : les conversations, désignées par le label du contact.
- **Settings** : trois sous-sections, chacune avec un bouton **Back** :
  - **About Holo-Chat** : la version courante du logiciel ;
  - **About this User** : le nom de l'utilisateur et son QR code de contact ;
  - **About this Device** : le nom de l'appareil et son QR code d'appareil.
- **Nom d'utilisateur** : chaque utilisateur choisit, avant toute mise en
  relation, le nom sous lequel il souhaite être vu par les autres. Il est
  commun à ses appareils. À la mise en relation, le contact est ajouté sous ce
  nom ; chacun peut ensuite le renommer pour lui seul (label).

### B5. Suppression
- **Geste** : glisser un élément de droite à gauche fait apparaître **Delete**,
  sur toutes les plateformes.
- **Contact** (Contacts) : le contact et sa conversation disparaissent.
- **Conversation** (Chats) : ses messages sont effacés, le contact reste.
- **Message** (dans une conversation) : seul son auteur peut le supprimer, après
  confirmation. Il disparaît chez lui et chez son interlocuteur, sur tous leurs
  appareils. Cette règle prime sur la « Portée » ci-dessous.
- **Appareil** (Devices) : il quitte mes appareils et vide ses listes à sa
  prochaine synchronisation. L'appareil courant ne peut pas être supprimé.
- **Portée** : la suppression vaut pour tous mes appareils, et seulement pour
  eux ; mon contact garde sa copie.
- La suppression d'un contact ou d'un appareil demande une confirmation.
- Elle masque les données sans les détruire à coup sûr, et ne protège pas
  contre un appareil perdu ou volé.

## 4. Contraintes connues
- Cibles : macOS, iOS, iPadOS, Windows et Linux.
- Un conductor Holochain natif sur iOS est expérimental
  (voir l'issue de faisabilité à venir).
- Sur iOS, le nœud est actif uniquement quand l'app est au premier plan.

## 5. Hors périmètre / à préciser
- Conversations de groupe : non demandées pour l'instant.
- Pièces jointes, chiffrement de bout en bout, notifications : à préciser.
