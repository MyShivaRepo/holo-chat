# Spécification : « Mon relais »

Rédigée le 30 décembre 2026 par Analyst (Gemma4), corrigée par le coordinateur (Claude).
Statut : **brouillon, non validé**. Ne fait pas partie de `exigences/besoin.md`.

## Besoin

Un ordinateur de l'utilisateur, laissé allumé, continue de recevoir et de remettre les messages quand son téléphone est éteint.

## Comportement attendu (première version)

- holo-chat démarre avec la session de l'ordinateur, si l'option est activée.
- L'application reste active quand on ferme sa fenêtre.
- Une indication « relais actif, dernier contact à telle heure » est affichée.

## Critères d'acceptation

1. holo-chat démarre à l'ouverture de la session, si l'option est activée.
2. Fermer la fenêtre la masque sans arrêter l'application ; une icône permet de la rouvrir ou de quitter.
3. Fenêtre masquée, les nouveaux contacts et leurs conversations sont toujours pris en compte.
4. Un message envoyé à un utilisateur dont le téléphone est éteint arrive à son rallumage, même si l'expéditeur s'est éteint entre-temps. **Hypothèse à tester.**
5. L'indication « relais actif, dernier contact à telle heure » s'affiche ; « contact » désigne le dernier échange avec l'un de mes appareils (proposition du coordinateur).

## Fichiers concernés

- `app/src-tauri/src/lib.rs` : démarrage de l'application et ouverture de la fenêtre.
- `app/ui/src/main.js` : `sync()` rejoint les conversations des contacts. `refreshChat` ne tourne que si une conversation est affichée et ne peut pas servir au relais.
- À vérifier : `app/src-tauri/Cargo.toml` et `app/src-tauri/tauri.conf.json` (démarrage automatique, icône).

## Questions ouvertes

- L'option est-elle désactivée par défaut ? (recommandé : oui)
- « Dernier contact » : avec mes propres appareils, ou avec n'importe qui ?

## Test préalable, sans code

A et B ont chacun un téléphone ; le Mac de B reste ouvert avec holo-chat, son téléphone éteint.

1. A envoie un message, puis éteint son appareil.
2. B rallume son téléphone.
3. Noter si le message arrive, et en combien de temps.

Répéter dans les deux sens, plusieurs fois.
