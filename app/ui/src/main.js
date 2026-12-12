// Interface de holo-chat. Une conversation est un clone de la DNA « chat », isolé
// par son `network_seed` : ce secret est le contenu du QR code.
import { AppWebsocket, encodeHashToBase64 } from "@holochain/client";
import { invoke } from "@tauri-apps/api/core";
import { Format, cancel, checkPermissions, requestPermissions, scan } from "@tauri-apps/plugin-barcode-scanner";
import QRCode from "qrcode";

const CODE_PREFIX = "holochat:1:";
const LAST_KEY = "holochat.last";
const $ = (id) => document.getElementById(id);

// Écrit dans le journal natif, pour vérifier l'app sans écran.
const report = (step, ok, detail) => invoke("report", { step, ok, detail }).catch(() => {});

const status = (text, error = false) => {
  $("status").textContent = text;
  $("status").className = error ? "err" : "";
};
const fail = (step, e) => {
  const message = String(e?.message || e);
  status(message, true);
  report(step, false, message.slice(0, 200));
};
const screen = (name) => {
  for (const id of ["home", "chat", "scanning"]) $(id).hidden = id !== name;
};

let client;
let me;
let current = null; // clone affiché
let shown = ""; // empreinte des messages affichés
const previews = new Map(); // secret → dernier message connu
let timer = null;

const clones = async () => {
  const info = await client.appInfo();
  return (info.cell_info.chat ?? []).filter((c) => c.type === "cloned").map((c) => c.value);
};

/** Ouvre la conversation du secret donné, en créant le clone au besoin. */
async function join(secret) {
  const existing = (await clones()).find((c) => c.dna_modifiers.network_seed === secret);
  return (
    existing ??
    (await client.createCloneCell({ role_name: "chat", modifiers: { network_seed: secret } }))
  );
}

async function open(secret, { share = false } = {}) {
  status("Ouverture de la conversation…");
  current = await join(secret);
  localStorage.setItem(LAST_KEY, secret);
  shown = "";
  $("messages").replaceChildren();
  $("qr").innerHTML = await QRCode.toString(CODE_PREFIX + secret, { type: "svg", margin: 2 });
  $("share").hidden = !share;
  screen("chat");
  status("Connexion en cours…");
  report("conversation", true, "ouverte");
  refresh();
}

const fetchMessages = (cell) =>
  client.callZome({ cell_id: cell.cell_id, zome_name: "chat", fn_name: "get_messages", payload: null });

const clock = (micros) => {
  const date = new Date(micros / 1000);
  const today = date.toDateString() === new Date().toDateString();
  return date.toLocaleString("fr", today ? { hour: "2-digit", minute: "2-digit" } : { day: "2-digit", month: "2-digit" });
};

/** Liste des conversations, la plus récemment active en premier. */
async function refreshList() {
  clearTimeout(timer);
  if (current || $("home").hidden) return;
  const cells = await clones();
  await Promise.all(
    cells.map(async (cell) => {
      try {
        const last = (await fetchMessages(cell)).at(-1);
        if (last) previews.set(cell.dna_modifiers.network_seed, last);
      } catch (e) {
        // Réseau pas encore prêt : on garde l'aperçu précédent.
        report("apercu", false, String(e?.message || e).slice(0, 200));
      }
    }),
  );
  if (current || $("home").hidden) return;
  renderList(cells);
  clearTimeout(timer);
  timer = setTimeout(refreshList, 5000);
}

function renderList(cells) {
  const when = (cell) => previews.get(cell.dna_modifiers.network_seed)?.sent_at ?? 0;
  const items = [...cells]
    .sort((a, b) => when(b) - when(a))
    .map((cell) => {
      const secret = cell.dna_modifiers.network_seed;
      const last = previews.get(secret);
      const button = document.createElement("button");
      const text = document.createElement("span");
      text.textContent = !last
        ? "Conversation sans message"
        : (encodeHashToBase64(last.author) === me ? "Vous : " : "") + last.text;
      button.append(text);
      if (last) {
        const time = document.createElement("time");
        time.textContent = clock(last.sent_at);
        button.append(time);
      }
      button.onclick = () => open(secret).catch((e) => fail("ouverture", e));
      const li = document.createElement("li");
      li.append(button);
      return li;
    });
  $("list").replaceChildren(...items);
  $("empty").hidden = items.length > 0;
  report("liste", true, "conversations=" + items.length + " avec_message=" + cells.filter(when).length);
}

async function refresh() {
  clearTimeout(timer);
  const cell = current;
  if (!cell) return;
  try {
    const messages = await fetchMessages(cell);
    if (current !== cell) return;
    status("");
    render(messages);
  } catch (e) {
    // Juste après l'ouverture, le réseau n'est pas toujours prêt : on réessaie.
    status("Connexion en cours…");
    report("lecture", false, String(e?.message || e).slice(0, 200));
  }
  clearTimeout(timer);
  timer = setTimeout(refresh, 2000);
}

function render(messages) {
  const print = messages.map((m) => encodeHashToBase64(m.hash)).join();
  if (print === shown) return;
  shown = print;
  const items = messages.map((m) => {
    const li = document.createElement("li");
    li.textContent = m.text;
    if (encodeHashToBase64(m.author) === me) li.className = "mine";
    const time = document.createElement("time");
    time.textContent = new Date(m.sent_at / 1000).toLocaleTimeString("fr", { hour: "2-digit", minute: "2-digit" });
    li.append(time);
    return li;
  });
  $("messages").replaceChildren(...items);
  $("messages").scrollTop = $("messages").scrollHeight;
  const others = messages.filter((m) => encodeHashToBase64(m.author) !== me).length;
  // Le QR code a servi dès qu'un message de l'autre appareil arrive.
  if (others > 0) $("share").hidden = true;
  report("messages", true, "total=" + messages.length + " recus=" + others);
}

function home() {
  current = null;
  clearTimeout(timer);
  localStorage.removeItem(LAST_KEY);
  status("");
  screen("home");
  refreshList().catch((e) => fail("liste", e));
}

async function joinCode(code) {
  const value = code.trim();
  if (!value.startsWith(CODE_PREFIX) || value.length === CODE_PREFIX.length) {
    return status("Ce code n'est pas une conversation holo-chat.", true);
  }
  await open(value.slice(CODE_PREFIX.length));
}

async function scanCode() {
  try {
    let permission = await checkPermissions();
    if (permission !== "granted") permission = await requestPermissions();
    if (permission !== "granted") {
      return status("Autorisez la caméra dans Réglages pour scanner.", true);
    }
    status("");
    screen("scanning");
    const result = await scan({ windowed: true, formats: [Format.QRCode] });
    home();
    await joinCode(result.content);
  } catch (e) {
    home();
    // Une annulation n'est pas une erreur.
    if (!/cancel/i.test(String(e?.message || e))) fail("scan", e);
  }
}

$("create").onclick = () => open(crypto.randomUUID(), { share: true }).catch((e) => fail("creation", e));
$("scan").onclick = scanCode;
$("cancel-scan").onclick = async () => {
  await cancel().catch(() => {});
  home();
};
$("join").onsubmit = (event) => {
  event.preventDefault();
  joinCode($("code").value)
    .then(() => ($("code").value = ""))
    .catch((e) => fail("rejoindre", e));
};
$("back").onclick = home;
// Le clavier iOS recouvre la page au lieu de la réduire : on suit la zone visible.
window.visualViewport?.addEventListener("resize", () => {
  document.body.style.height = window.visualViewport.height + "px";
  window.scrollTo(0, 0);
  $("messages").scrollTop = $("messages").scrollHeight;
});
// Laisser la place aux messages pendant la saisie.
$("text").onfocus = () => ($("share").hidden = true);
$("toggle-qr").onclick = () => ($("share").hidden = !$("share").hidden);
$("copy").onclick = async () => {
  const secret = localStorage.getItem(LAST_KEY);
  await navigator.clipboard.writeText(CODE_PREFIX + secret);
  $("copy").textContent = "Copié";
  setTimeout(() => ($("copy").textContent = "Copier le code"), 1500);
};
$("send").onsubmit = async (event) => {
  event.preventDefault();
  const input = $("text");
  const text = input.value.trim();
  const button = event.target.querySelector("button");
  if (!text || !current || button.disabled) return;
  button.disabled = true;
  try {
    await client.callZome({ cell_id: current.cell_id, zome_name: "chat", fn_name: "send_message", payload: text });
    input.value = "";
    refresh();
  } catch (e) {
    fail("envoi", e);
  }
  button.disabled = false;
};

try {
  client = await AppWebsocket.connect();
  me = encodeHashToBase64(client.myPubKey);
  status("");
  report("start", true, "me=" + me.slice(-8));
  const last = localStorage.getItem(LAST_KEY);
  if (last) await open(last);
  else home();
} catch (e) {
  fail("start", e);
}
