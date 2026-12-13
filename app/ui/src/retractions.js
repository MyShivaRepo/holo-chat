// Supprimer un message pour les deux interlocuteurs : le journal d'une conversation ne s'efface pas,
// on y envoie donc un retrait, un message spécial qui désigne celui à masquer.
const RETRACT = "\u0001delete:";

export const retraction = (id) => RETRACT + id;

/**
 * Les messages à afficher : sans les retraits, ni les messages retirés. Un retrait ne vaut que si
 * message et retrait viennent du même côté (moi, depuis l'un de mes appareils, ou mon contact).
 */
export function withoutRetracted(messages, isMine, idOf) {
  const key = (id, mine) => `${id} ${mine}`;
  const gone = new Set(
    messages.filter((m) => m.text.startsWith(RETRACT)).map((m) => key(m.text.slice(RETRACT.length), isMine(m))),
  );
  return messages.filter((m) => !m.text.startsWith(RETRACT) && !gone.has(key(idOf(m), isMine(m))));
}
