// Interface de holo-chat.
// - Une conversation est un clone de la DNA « chat », isolé par son secret : le
//   contenu du QR code.
// - Mes appareils partagent un clone de la DNA « me » (appareils, conversations,
//   messages lus), isolé par un secret personnel.
import { AppWebsocket, encodeHashToBase64 } from "@holochain/client";
import { invoke } from "@tauri-apps/api/core";
import { Format, cancel, checkPermissions, requestPermissions, scan } from "@tauri-apps/plugin-barcode-scanner";
import QRCode from "qrcode";

const CHAT_PREFIX = "holochat:1:";
const DEVICE_PREFIX = "holochat:dev:1:";
const LAST_KEY = "holochat.last.3";
const SPACE_KEY = "holochat.space.3";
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
  for (const id of ["home", "chat", "devices", "confirm", "scanning"]) $(id).hidden = id !== name;
};

let client;
let me;
let current = null; // conversation affichée : { secret, cell }
let shown = ""; // empreinte des messages affichés
let timer = null; // relecture de la conversation affichée
let pending = null; // secret d'association à confirmer
const previews = new Map(); // secret → dernier message connu
let myAgents = new Set(); // clés de mes appareils
let readMarks = {}; // secret → date du dernier message lu, sur un de mes appareils
let synced = ""; // dernier état journalisé

const mine = (message) => {
  const author = encodeHashToBase64(message.author);
  return author === me || myAgents.has(author);
};
const deviceName = () =>
  /iPhone/.test(navigator.userAgent) ? "iPhone" : $("scan").hidden ? "Mac" : "iPad";

const clones = async (role) => {
  const info = await client.appInfo();
  return (info.cell_info[role] ?? []).filter((c) => c.type === "cloned").map((c) => c.value);
};

const joining = new Map(); // évite de créer deux fois le même clone
/** La cellule du secret donné, créée au besoin. */
function join(role, secret) {
  const key = role + ":" + secret;
  if (!joining.has(key)) {
    const cell = clones(role)
      .then(
        (cells) =>
          cells.find((c) => c.dna_modifiers.network_seed === secret) ??
          client.createCloneCell({ role_name: role, modifiers: { network_seed: secret } }),
      )
      .finally(() => joining.delete(key));
    joining.set(key, cell);
  }
  return joining.get(key);
}

const call = (cell, zome_name, fn_name, payload = null) =>
  client.callZome({ cell_id: cell.cell_id, zome_name, fn_name, payload });

const askedAt = new Map();
/** Au plus toutes les 30 s par sujet, et sans attendre : ce qui est reçu du réseau
 * sera vu à la prochaine lecture locale. */
function askNetwork(key, request) {
  if (Date.now() - (askedAt.get(key) ?? 0) < 30000) return;
  askedAt.set(key, Date.now());
  request().catch((e) => report("reseau", false, String(e?.message || e).slice(0, 200)));
}

// ---------- Mes appareils ----------

const spaceSecret = () => {
  if (!localStorage.getItem(SPACE_KEY)) localStorage.setItem(SPACE_KEY, crypto.randomUUID());
  return localStorage.getItem(SPACE_KEY);
};

/** Met en commun appareils, conversations et lectures avec mes autres appareils. */
async function sync() {
  const space = await join("me", spaceSecret());
  const meCall = (fn_name, payload) => call(space, "me", fn_name, payload);
  askNetwork("me", async () => {
    for (const fn_name of ["get_devices", "get_conversations", "get_read_marks"]) await meCall(fn_name, true);
  });

  let devices = await meCall("get_devices", false);
  if (!devices.some((d) => encodeHashToBase64(d.agent) === me)) {
    await meCall("add_device", deviceName());
    devices = await meCall("get_devices", false);
  }
  myAgents = new Set(devices.map((d) => encodeHashToBase64(d.agent)));

  const shared = await meCall("get_conversations", false);
  const local = (await clones("chat")).map((c) => c.dna_modifiers.network_seed);
  for (const secret of shared) if (!local.includes(secret)) await join("chat", secret);
  for (const secret of local) if (!shared.includes(secret)) await meCall("add_conversation", secret);

  readMarks = await meCall("get_read_marks", false);
  renderDevices(devices);

  const state = "appareils=" + devices.length + " conversations=" + new Set([...shared, ...local]).size;
  if (state !== synced) report("synchro", true, (synced = state));
}

function renderDevices(devices) {
  $("device-list").replaceChildren(
    ...devices.map((d) => {
      const li = document.createElement("li");
      li.textContent = d.name + (encodeHashToBase64(d.agent) === me ? " (cet appareil)" : "");
      return li;
    }),
  );
}

async function showDevices() {
  clearTimeout(timer);
  status("");
  $("device-share").hidden = true;
  screen("devices");
}

// ---------- Conversations ----------

async function open(secret, { share = false } = {}) {
  status("Ouverture de la conversation…");
  const cell = await join("chat", secret);
  current = { secret, cell };
  localStorage.setItem(LAST_KEY, secret);
  shown = "";
  $("messages").replaceChildren();
  $("qr").innerHTML = await QRCode.toString(CHAT_PREFIX + secret, { type: "svg", margin: 2 });
  $("share").hidden = !share;
  screen("chat");
  status("Connexion en cours…");
  report("conversation", true, "ouverte");
  refresh();
}

const clock = (micros) => {
  const date = new Date(micros / 1000);
  const today = date.toDateString() === new Date().toDateString();
  return date.toLocaleString("fr", today ? { hour: "2-digit", minute: "2-digit" } : { day: "2-digit", month: "2-digit" });
};

/** Liste des conversations, la plus récemment active en premier. */
async function refreshList() {
  if ($("home").hidden) return;
  const cells = await clones("chat");
  await Promise.all(
    cells.map(async (cell) => {
      try {
        const secret = cell.dna_modifiers.network_seed;
        askNetwork(secret, () => call(cell, "chat", "get_messages", true));
        const last = (await call(cell, "chat", "get_messages", false)).at(-1);
        if (last) previews.set(cell.dna_modifiers.network_seed, last);
      } catch (e) {
        // Réseau pas encore prêt : on garde l'aperçu précédent.
        report("apercu", false, String(e?.message || e).slice(0, 200));
      }
    }),
  );
  if (!$("home").hidden) renderList(cells);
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
      text.textContent = !last ? "Conversation sans message" : (mine(last) ? "Vous : " : "") + last.text;
      button.append(text);
      if (last) {
        const time = document.createElement("time");
        time.textContent = clock(last.sent_at);
        button.append(time);
        if (!mine(last) && last.sent_at > (readMarks[secret] ?? 0)) button.className = "unread";
      }
      button.onclick = () => open(secret).catch((e) => fail("ouverture", e));
      const li = document.createElement("li");
      li.append(button);
      return li;
    });
  $("list").replaceChildren(...items);
  $("empty").hidden = items.length > 0;
}

async function refresh() {
  clearTimeout(timer);
  const conversation = current;
  if (!conversation) return;
  try {
    askNetwork(conversation.secret, () => call(conversation.cell, "chat", "get_messages", true));
    const messages = await call(conversation.cell, "chat", "get_messages", false);
    if (current !== conversation) return;
    status("");
    render(messages);
    await markRead(conversation.secret, messages.at(-1));
  } catch (e) {
    // Juste après l'ouverture, le réseau n'est pas toujours prêt : on réessaie.
    status("Connexion en cours…");
    report("lecture", false, String(e?.message || e).slice(0, 200));
  }
  if (current !== conversation) return;
  clearTimeout(timer);
  timer = setTimeout(refresh, 2000);
}

/** Note sur mes appareils que la conversation est lue jusqu'à ce message. */
async function markRead(secret, last) {
  if (!last || document.hidden || last.sent_at <= (readMarks[secret] ?? 0)) return;
  const space = await join("me", spaceSecret());
  await call(space, "me", "mark_read", { secret, up_to: last.sent_at });
  readMarks[secret] = last.sent_at;
}

function render(messages) {
  const print = messages.map((m) => encodeHashToBase64(m.hash) + (mine(m) ? "+" : "-")).join();
  if (print === shown) return;
  shown = print;
  const items = messages.map((m) => {
    const li = document.createElement("li");
    li.textContent = m.text;
    if (mine(m)) li.className = "mine";
    const time = document.createElement("time");
    time.textContent = new Date(m.sent_at / 1000).toLocaleTimeString("fr", { hour: "2-digit", minute: "2-digit" });
    li.append(time);
    return li;
  });
  $("messages").replaceChildren(...items);
  $("messages").scrollTop = $("messages").scrollHeight;
  const others = messages.filter((m) => !mine(m)).length;
  // Le QR code a servi dès qu'un message de l'autre personne arrive.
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

// ---------- Codes (scannés ou collés) ----------

async function useCode(code) {
  const value = code.trim();
  if (value.startsWith(DEVICE_PREFIX) && value.length > DEVICE_PREFIX.length) {
    pending = value.slice(DEVICE_PREFIX.length);
    status("");
    return screen("confirm");
  }
  if (value.startsWith(CHAT_PREFIX) && value.length > CHAT_PREFIX.length) {
    return open(value.slice(CHAT_PREFIX.length));
  }
  status("Ce code ne vient pas de holo-chat.", true);
}

/** Rejoint l'espace de mes autres appareils ; la synchro y apporte mes conversations. */
async function associate() {
  localStorage.setItem(SPACE_KEY, pending);
  pending = null;
  synced = "";
  readMarks = {};
  report("association", true, "espace rejoint");
  home();
  status("Association en cours…");
  await sync();
  status("");
  await refreshList();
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
    await useCode(result.content);
  } catch (e) {
    home();
    // Une annulation n'est pas une erreur.
    if (!/cancel/i.test(String(e?.message || e))) fail("scan", e);
  }
}

async function copy(button, text) {
  await navigator.clipboard.writeText(text);
  const label = button.textContent;
  button.textContent = "Copié";
  setTimeout(() => (button.textContent = label), 1500);
}

$("create").onclick = () => open(crypto.randomUUID(), { share: true }).catch((e) => fail("creation", e));
$("scan").onclick = scanCode;
$("cancel-scan").onclick = async () => {
  await cancel().catch(() => {});
  home();
};
$("join").onsubmit = (event) => {
  event.preventDefault();
  useCode($("code").value)
    .then(() => ($("code").value = ""))
    .catch((e) => fail("rejoindre", e));
};
$("back").onclick = home;
$("my-devices").onclick = showDevices;
$("devices-back").onclick = home;
$("add-device").onclick = async () => {
  $("device-qr").innerHTML = await QRCode.toString(DEVICE_PREFIX + spaceSecret(), { type: "svg", margin: 2 });
  $("device-share").hidden = false;
};
$("copy-device").onclick = () => copy($("copy-device"), DEVICE_PREFIX + spaceSecret());
$("confirm-yes").onclick = () => associate().catch((e) => fail("association", e));
$("confirm-no").onclick = () => {
  pending = null;
  home();
};
$("toggle-qr").onclick = () => ($("share").hidden = !$("share").hidden);
$("copy").onclick = () => copy($("copy"), CHAT_PREFIX + current.secret);
// Le clavier iOS recouvre la page au lieu de la réduire : on suit la zone visible.
window.visualViewport?.addEventListener("resize", () => {
  document.body.style.height = window.visualViewport.height + "px";
  window.scrollTo(0, 0);
  $("messages").scrollTop = $("messages").scrollHeight;
});
// Laisser la place aux messages pendant la saisie.
$("text").onfocus = () => ($("share").hidden = true);
$("send").onsubmit = async (event) => {
  event.preventDefault();
  const input = $("text");
  const text = input.value.trim();
  const button = event.target.querySelector("button");
  if (!text || !current || button.disabled) return;
  button.disabled = true;
  try {
    await call(current.cell, "chat", "send_message", text);
    input.value = "";
    report("envoi", true, "message enregistré");
    refresh();
  } catch (e) {
    fail("envoi", e);
  }
  button.disabled = false;
};

/** Toutes les 5 s : synchronise mes appareils, puis rafraîchit la liste. */
async function tick() {
  try {
    await sync();
  } catch (e) {
    report("synchro", false, String(e?.message || e).slice(0, 200));
  }
  try {
    await refreshList();
  } catch (e) {
    report("liste", false, String(e?.message || e).slice(0, 200));
  }
  setTimeout(tick, 5000);
}

try {
  $("scan").hidden = !(await invoke("can_scan"));
  client = await AppWebsocket.connect();
  me = encodeHashToBase64(client.myPubKey);
  status("");
  report("start", true, "me=" + me.slice(-8));
  const last = localStorage.getItem(LAST_KEY);
  if (last) await open(last);
  else home();
  tick();
} catch (e) {
  fail("start", e);
}
