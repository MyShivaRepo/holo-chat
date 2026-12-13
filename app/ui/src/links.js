// Repère les adresses web d'un message. Seuls http et https sont cliquables.
const ADDRESS = /\b(?:https?:\/\/|www\.)[^\s<>"«»]+/gi;
const PAIRS = { ")": "(", "]": "[", "}": "{" };

/** La ponctuation de la phrase qui suit une adresse n'en fait pas partie. */
function trim(address) {
  const count = (c) => address.split(c).length - 1;
  for (;;) {
    const last = address.at(-1);
    if (".,;:!?'’…".includes(last) || (PAIRS[last] && count(last) > count(PAIRS[last]))) address = address.slice(0, -1);
    else return address;
  }
}

/** Le texte découpé en morceaux : `{ text }`, et `url` pour ceux qui sont des adresses. */
export function splitLinks(text) {
  const parts = [];
  let done = 0;
  for (const match of text.matchAll(ADDRESS)) {
    const address = trim(match[0]);
    if (/^(?:https?:\/\/|www\.)$/i.test(address) || address.toLowerCase() === "www") continue;
    if (match.index > done) parts.push({ text: text.slice(done, match.index) });
    parts.push({ text: address, url: /^www\./i.test(address) ? "https://" + address : address });
    done = match.index + address.length;
  }
  if (done < text.length) parts.push({ text: text.slice(done) });
  return parts;
}
