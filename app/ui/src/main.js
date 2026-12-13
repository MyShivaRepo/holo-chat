// Interface de holo-chat : My Devices, My Contacts, My Chats, Settings.
// - Un contact = une conversation, c'est-à-dire un clone de la DNA « chat » isolé
//   par un secret, et le label que je lui donne.
// - Mes appareils partagent un clone de la DNA « me » (appareils, contacts,
//   messages lus), isolé par un secret personnel.
import { AppWebsocket, encodeHashToBase64 } from "@holochain/client";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Format, cancel, checkPermissions, requestPermissions, scan } from "@tauri-apps/plugin-barcode-scanner";
import jsQR from "jsqr";
import QRCode from "qrcode";
import { splitLinks } from "./links.js";
import { retraction, withoutRetracted } from "./retractions.js";
import { swipeable } from "./swipe.js";

// Des codes distincts, pour qu'un contact ne soit jamais pris pour un appareil.
// - contact : suivi de « :nom », pour nommer le contact sans attendre le réseau.
// - device : montré par un appareil seul ; celui qui le lit lui désigne son espace.
// - space : montré par un appareil déjà associé ; celui qui le lit rejoint cet espace.
const PREFIX = { contact: "holochat:contact:2:", device: "holochat:device:1:", space: "holochat:space:1:" };
const GROUPED_KEY = "holochat.grouped.6"; // cet appareil partage son espace
const SPACE_KEY = "holochat.space.6";
const NAME_KEY = "holochat.device-name.6";
const CONTACT_CODE_KEY = "holochat.contact-code.6"; // code affiché, pas encore utilisé
const DEVICE_CODE_KEY = "holochat.device-code.6";
const WAITING_KEY = "holochat.waiting.6"; // association en cours : { count, until }
const USER_KEY = "holochat.user-name.6"; // nom sous lequel les autres me voient
const NEW_CONTACT = "New contact";
const VIEWS = ["devices", "contacts", "chats", "settings", "about", "contact", "chat", "code", "confirm", "scanning"];
const TABS = ["devices", "contacts", "chats", "settings"];
const $ = (id) => document.getElementById(id);

// Écrit dans le journal natif, pour vérifier l'app sans écran.
const report = (step, ok, detail) => invoke("report", { step, ok, detail }).catch(() => {});
const text = (e) => String(e?.message || e);

const status = (message, error = false) => {
  $("status").textContent = message;
  $("status").className = error ? "err" : "";
};
const fail = (step, e) => {
  status(text(e), true);
  report(step, false, text(e).slice(0, 200));
};
const run = (step, action) => () => action().catch((e) => fail(step, e));

let client;
let me;
let native = false; // lecture des QR codes par l'iPhone ou l'iPad
let view = null;
let tab = "chats";
let selected = null; // secret du contact affiché ou de la conversation ouverte
let devices = [];
let contacts = []; // { secret, label }
let myAgents = new Set();
let removals = []; // { kind, id, up_to } : ce que j'ai supprimé
let readMarks = {}; // secret → date du dernier message lu, sur un de mes appareils
const previews = new Map(); // secret → dernier message connu
let shown = ""; // empreinte des messages affichés
let pending = null; // action à confirmer
let cancelled = null; // où revenir si on renonce
let synced = ""; // dernier état journalisé

function show(name) {
  view = name;
  if (TABS.includes(name)) tab = name;
  for (const id of VIEWS) $(id).hidden = id !== name;
  $("tabs").hidden = !TABS.includes(name);
  for (const button of $("tabs").children) button.classList.toggle("active", button.dataset.tab === tab);
}

// ---------- Cellules et appels ----------

const clones = async (role) => {
  const info = await client.appInfo();
  return (info.cell_info[role] ?? []).filter((c) => c.type === "cloned").map((c) => c.value);
};

/** La base du conductor peut être brièvement verrouillée par une autre écriture. */
async function retry(action) {
  for (let attempt = 1; ; attempt++) {
    try {
      return await action();
    } catch (e) {
      if (attempt >= 5 || !/database is locked/.test(text(e))) throw e;
      await new Promise((resolve) => setTimeout(resolve, 300 * attempt));
    }
  }
}

const joining = new Map(); // évite de créer deux fois le même clone
/** La cellule du secret donné, créée au besoin. */
function cellFor(role, secret) {
  const key = role + ":" + secret;
  if (!joining.has(key)) {
    const cell = clones(role)
      .then(
        (cells) =>
          cells.find((c) => c.dna_modifiers.network_seed === secret) ??
          retry(() => client.createCloneCell({ role_name: role, modifiers: { network_seed: secret } })),
      )
      .finally(() => joining.delete(key));
    joining.set(key, cell);
  }
  return joining.get(key);
}

async function call(role, secret, fn_name, payload = null) {
  const { cell_id } = await cellFor(role, secret);
  return retry(() => client.callZome({ cell_id, zome_name: role, fn_name, payload }));
}

const askedAt = new Map();
/** Au plus toutes les `every` ms par sujet, et sans attendre : ce qui est reçu du
 * réseau sera vu à la prochaine lecture locale. Le relais public bride les excès. */
function askNetwork(key, request, every = 30000) {
  if (Date.now() - (askedAt.get(key) ?? 0) < every) return;
  askedAt.set(key, Date.now());
  request().catch((e) => report("network", false, text(e).slice(0, 200)));
}

// ---------- Mon espace : appareils, contacts, lectures ----------

const spaceSecret = () => {
  if (!localStorage.getItem(SPACE_KEY)) localStorage.setItem(SPACE_KEY, crypto.randomUUID());
  return localStorage.getItem(SPACE_KEY);
};
const mySpace = (fn_name, payload) => call("me", spaceSecret(), fn_name, payload);

/** Vrai dès que mon espace est partagé avec un autre appareil. */
const grouped = () => devices.length > 1 || localStorage.getItem(GROUPED_KEY) === "1";

const deviceName = () =>
  localStorage.getItem(NAME_KEY) ?? (/iPhone/.test(navigator.userAgent) ? "iPhone" : native ? "iPad" : "Mac");

const userName = () => localStorage.getItem(USER_KEY) ?? "";

/** Met en commun appareils, contacts et lectures avec mes autres appareils. */
async function sync() {
  askNetwork("me", async () => {
    for (const fn_name of ["get_devices", "get_contacts", "get_read_marks", "get_profile", "get_removals"]) await mySpace(fn_name, true);
  });
  removals = await mySpace("get_removals", false);
  let known = await mySpace("get_devices", false);
  const mine = known.find((d) => encodeHashToBase64(d.agent) === me);
  if (mine?.removed) return leaveSpace();
  if (mine?.name !== deviceName()) {
    await mySpace("add_device", deviceName());
    known = await mySpace("get_devices", false);
  }
  devices = known.filter((d) => !d.removed);
  if (devices.length > 1) localStorage.setItem(GROUPED_KEY, "1");
  // Les messages d'un appareil retiré restent les miens.
  myAgents = new Set([me, ...known.map((d) => encodeHashToBase64(d.agent))]);
  contacts = await mySpace("get_contacts", false);
  readMarks = await mySpace("get_read_marks", false);
  const profile = await mySpace("get_profile", false);
  if (profile) localStorage.setItem(USER_KEY, profile);
  // Rejoindre les conversations de mes contacts.
  for (const { secret } of contacts) await cellFor("chat", secret);
  // Un contact supprimé sur un autre appareil : quitter son écran.
  if ((view === "contact" || view === "chat") && !contacts.some((c) => c.secret === selected)) show(tab);

  const state = "devices=" + devices.length + " contacts=" + contacts.length;
  if (state !== synced) report("sync", true, (synced = state));
}

/** Cet appareil a été retiré depuis un autre : il repart seul, listes vides. */
function leaveSpace() {
  for (const key of [SPACE_KEY, GROUPED_KEY, DEVICE_CODE_KEY, CONTACT_CODE_KEY, WAITING_KEY]) localStorage.removeItem(key);
  devices = [];
  contacts = [];
  removals = [];
  readMarks = {};
  previews.clear();
  synced = "";
  show("devices");
  status("This device was removed from your devices.");
  report("removal", true, "this device left the group");
}

// ---------- Supprimer ----------

/** Les messages que je n'ai pas supprimés. */
function visible(secret, messages) {
  const cleared = Math.max(0, ...removals.filter((r) => r.kind === "Conversation" && r.id === secret).map((r) => r.up_to));
  const hidden = new Set(removals.filter((r) => r.kind === "Message").map((r) => r.id));
  return withoutRetracted(messages, isMine, (m) => encodeHashToBase64(m.hash)).filter(
    (m) => m.sent_at > cleared && !hidden.has(encodeHashToBase64(m.hash)),
  );
}

async function remove(kind, id, up_to = 0) {
  await mySpace("remove", { kind, id, up_to });
  await sync();
  await refreshPreviews();
  render();
  if (view === "chat") await refreshChat();
  status("Deleted.");
  report("removal", true, kind);
}

function confirmAction(title, question, button, action, danger = false, back = null) {
  pending = action;
  cancelled = back;
  $("confirm-title").textContent = title;
  $("confirm-text").textContent = question;
  $("confirm-yes").textContent = button;
  $("confirm-yes").classList.toggle("danger", danger);
  status("");
  show("confirm");
}

/** Ne pas proposer « Delete » sans confirmation pour un contact ou un appareil. */
const askRemoval = (title, question, kind, id) =>
  confirmAction(
    title,
    question,
    "Delete",
    async () => {
      show(tab);
      await remove(kind, id);
    },
    true,
  );

const labelOf = (secret) => contacts.find((c) => c.secret === secret)?.label ?? NEW_CONTACT;

async function addContact(secret, label = NEW_CONTACT) {
  await mySpace("add_contact", { secret, label });
  contacts = await mySpace("get_contacts", false);
}

/** Un contact pas encore nommé prend le nom qu'il s'est choisi. */
async function adoptNames() {
  for (const { secret, label } of contacts) {
    if (label !== NEW_CONTACT) continue;
    askNetwork("name:" + secret, () => call("chat", secret, "get_members", true), 8000);
    const members = await call("chat", secret, "get_members", false);
    const other = members.find((m) => !myAgents.has(encodeHashToBase64(m.agent)));
    if (!other || other.name === NEW_CONTACT) continue;
    await mySpace("rename_contact", { secret, label: other.name });
    contacts = await mySpace("get_contacts", false);
    if (view === "contact" && selected === secret && !$("label").value) $("label").value = other.name;
    report("contact", true, "name received");
  }
}

// ---------- Association en cours ----------

/** Après une association : attendre de voir au moins `count` appareils (15 min au plus). */
const expectDevices = (count) =>
  localStorage.setItem(WAITING_KEY, JSON.stringify({ count, until: Date.now() + 15 * 60000 }));

function renderWaiting() {
  const waiting = JSON.parse(localStorage.getItem(WAITING_KEY) ?? "null");
  const done = !waiting || devices.length >= waiting.count || Date.now() > waiting.until;
  if (done) localStorage.removeItem(WAITING_KEY);
  $("waiting").hidden = done;
}

// ---------- Listes ----------

const row = (tag, ...children) => {
  const element = document.createElement(tag);
  element.append(...children);
  const li = document.createElement("li");
  li.append(element);
  return li;
};
/** Ne remplace la liste que si elle change, pour ne pas perdre un toucher en cours. */
function fill(id, items, keys) {
  const next = items.map((li, i) => keys[i] + li.innerHTML).join();
  if ($(id).dataset.print === next) return;
  $(id).dataset.print = next;
  $(id).replaceChildren(...items);
}
const span = (content, className = "") => {
  const element = document.createElement("span");
  element.textContent = content;
  element.className = className;
  return element;
};

const clock = (micros) => {
  const date = new Date(micros / 1000);
  const today = date.toDateString() === new Date().toDateString();
  return date.toLocaleString("en-GB", today ? { hour: "2-digit", minute: "2-digit" } : { day: "2-digit", month: "short" });
};

const isMine = (message) => myAgents.has(encodeHashToBase64(message.author));
const isUnread = (secret) => {
  const last = previews.get(secret);
  return !!last && !isMine(last) && last.sent_at > (readMarks[secret] ?? 0);
};

function renderDevices() {
  renderWaiting();
  const items = devices.map((d) => {
    const note = document.createElement("small");
    note.textContent = encodeHashToBase64(d.agent) === me ? "This device" : "";
    const main = span("", "main");
    main.append(span(d.name));
    const li = row("div", main, note);
    const id = encodeHashToBase64(d.agent);
    if (id === me) return li;
    return swipeable(li, () =>
      askRemoval(`Delete ${d.name}?`, "It will leave your devices and empty its lists.", "Device", id),
    );
  });
  fill("device-list", items, devices.map((d) => encodeHashToBase64(d.agent)));
}

function renderContacts() {
  const items = contacts.map(({ secret, label }) => {
    const main = span("", "main");
    main.append(span(label));
    const li = row("button", main, span("›"));
    li.firstChild.onclick = () => openContact(secret);
    return swipeable(li, () =>
      askRemoval(`Delete ${label}?`, "The contact and its chat will disappear from all your devices.", "Contact", secret),
    );
  });
  fill("contact-list", items, contacts.map((c) => c.secret));
  $("no-contacts").hidden = contacts.length > 0;
}

function renderChats() {
  const when = ({ secret }) => previews.get(secret)?.sent_at ?? 0;
  const sorted = [...contacts].sort((a, b) => when(b) - when(a));
  const items = sorted.map(({ secret, label }) => {
    const last = previews.get(secret);
    const main = span("", "main");
    main.append(span(label), span(!last ? "No messages yet" : (isMine(last) ? "You: " : "") + last.text));
    const time = document.createElement("time");
    time.textContent = last ? clock(last.sent_at) : "";
    const li = row("button", main, time);
    li.firstChild.classList.toggle("unread", isUnread(secret));
    li.firstChild.onclick = run("open", () => openChat(secret));
    if (!last) return li;
    const up_to = () => Math.max(Date.now() * 1000, previews.get(secret)?.sent_at ?? 0);
    return swipeable(li, run("removal", () => remove("Conversation", secret, up_to())));
  });
  fill("chat-list", items, sorted.map((c) => c.secret + isUnread(c.secret)));
  $("no-chats").hidden = contacts.length > 0;
  $("tabs").querySelector('[data-tab="chats"]').classList.toggle("badge", contacts.some((c) => isUnread(c.secret)));
}

async function refreshPreviews() {
  await Promise.all(
    contacts.map(async ({ secret }) => {
      try {
        askNetwork(secret, () => call("chat", secret, "get_messages", true));
        const last = visible(secret, await call("chat", secret, "get_messages", false)).at(-1);
        if (last) previews.set(secret, last);
        else previews.delete(secret);
      } catch (e) {
        // Réseau pas encore prêt : on garde l'aperçu précédent.
        report("preview", false, text(e).slice(0, 200));
      }
    }),
  );
}

const render = () => {
  renderDevices();
  renderContacts();
  renderChats();
};

// ---------- Contact et conversation ----------

/** Un lien d'un message : il s'ouvre dans le navigateur de l'appareil, pas dans l'application. */
function link(label, url) {
  const a = document.createElement("a");
  a.href = url;
  a.textContent = label;
  a.onclick = (event) => {
    event.preventDefault();
    run("link", async () => {
      await openUrl(url);
      report("link", true, "opened");
    })();
  };
  return a;
}

const askMessageRemoval = (secret, id) =>
  confirmAction(
    "Delete message",
    "It will be deleted for you and for your contact.",
    "Delete",
    async () => {
      await call("chat", secret, "send_message", retraction(id));
      report("removal", true, "message retracted");
      await openChat(secret);
      status("Deleted.");
    },
    true,
    () => openChat(secret),
  );

function openContact(secret) {
  selected = secret;
  $("label").value = labelOf(secret) === NEW_CONTACT ? "" : labelOf(secret);
  $("label").placeholder = NEW_CONTACT;
  status("");
  show("contact");
}

async function openChat(secret) {
  selected = secret;
  shown = "";
  $("messages").replaceChildren();
  $("chat-title").textContent = labelOf(secret);
  show("chat");
  status("Connecting…");
  report("chat", true, "open");
  await refreshChat();
}

let chatTimer = null;
async function refreshChat() {
  clearTimeout(chatTimer);
  const secret = selected;
  if (view !== "chat") return;
  try {
    askNetwork(secret, () => call("chat", secret, "get_messages", true));
    const messages = visible(secret, await call("chat", secret, "get_messages", false));
    if (view !== "chat" || selected !== secret) return;
    status("");
    $("chat-title").textContent = labelOf(secret);
    renderMessages(messages);
    await markRead(secret, messages.at(-1));
  } catch (e) {
    // Juste après l'ouverture, le réseau n'est pas toujours prêt : on réessaie.
    status("Connecting…");
    report("read", false, text(e).slice(0, 200));
  }
  clearTimeout(chatTimer);
  chatTimer = setTimeout(refreshChat, 2000);
}

/** Note sur mes appareils que la conversation est lue jusqu'à ce message. */
async function markRead(secret, last) {
  if (!last) return;
  previews.set(secret, last);
  if (document.hidden || last.sent_at <= (readMarks[secret] ?? 0)) return;
  await mySpace("mark_read", { secret, up_to: last.sent_at });
  readMarks[secret] = last.sent_at;
}

function renderMessages(messages) {
  const print = messages.map((m) => encodeHashToBase64(m.hash) + (isMine(m) ? "+" : "-")).join();
  if (print === shown) return;
  shown = print;
  $("messages").replaceChildren(
    ...messages.map((m) => {
      const bubble = document.createElement("div");
      bubble.className = "bubble";
      bubble.append(...splitLinks(m.text).map(({ text, url }) => (url ? link(text, url) : text)));
      const time = document.createElement("time");
      time.textContent = clock(m.sent_at);
      bubble.append(time);
      const li = document.createElement("li");
      li.append(bubble);
      // Seul l'auteur d'un message peut le supprimer.
      if (!isMine(m)) return li;
      li.className = "mine";
      return swipeable(li, () => askMessageRemoval(selected, encodeHashToBase64(m.hash)));
    }),
  );
  $("messages").scrollTop = $("messages").scrollHeight;
  report("messages", true, "total=" + messages.length + " received=" + messages.filter((m) => !isMine(m)).length);
}

// ---------- Afficher son code ----------

const stored = (key) => {
  if (!localStorage.getItem(key)) localStorage.setItem(key, crypto.randomUUID());
  return localStorage.getItem(key);
};
let codeShown = null; // { kind, about, value }

/** `about` : depuis Settings, avec le nom de l'utilisateur ou de l'appareil. */
async function showCode(kind, about = false) {
  const named = kind === "device" || !!userName();
  // Un appareil déjà associé montre directement son espace : le nouveau le rejoint.
  const sharing = kind === "device" && grouped();
  const secret = sharing ? spaceSecret() : stored(kind === "device" ? DEVICE_CODE_KEY : CONTACT_CODE_KEY);
  const suffix = kind === "contact" ? ":" + encodeURIComponent(userName()) : "";
  codeShown = { kind, about, devices: devices.length, value: PREFIX[sharing ? "space" : kind] + secret + suffix };
  $("code-title").textContent = about
    ? kind === "device"
      ? "About this Device"
      : "About this User"
    : kind === "device"
      ? "My device code"
      : "My contact code";
  // Sans nom d'utilisateur, on le demande avant de montrer le code de contact.
  $("name-form").hidden = !about && named;
  $("name").value = kind === "device" ? deviceName() : userName();
  $("name").placeholder = kind === "device" ? "Name of this device" : "Your name";
  $("qr").innerHTML = named ? await QRCode.toString(codeShown.value, { type: "svg", margin: 2 }) : "";
  $("copy").hidden = !named;
  $("code-hint").textContent = !named
    ? "Choose the name your contacts will see, then tap Save."
    : kind === "contact"
      ? "Your contact opens My Contacts and taps Connect Contact."
      : "On your other device, open My Devices and tap Associate Device." +
        (sharing ? " Whoever scans this code gets all your contacts and chats." : "");
  status("");
  show("code");
  if (!named || sharing) return;
  await cellFor(kind === "device" ? "me" : "chat", secret);
  if (kind === "contact") await call("chat", secret, "join", userName());
}

async function saveName() {
  const name = $("name").value.trim();
  if (!name) return;
  const { kind, about } = codeShown;
  if (kind === "device") {
    localStorage.setItem(NAME_KEY, name);
    await sync();
  } else {
    await mySpace("set_profile", name);
    localStorage.setItem(USER_KEY, name);
  }
  $("name").blur();
  await showCode(kind, about);
  status("Saved.");
}

/** Attend que le code de contact affiché ait été lu par l'autre. */
async function watchContactCode() {
  const secret = localStorage.getItem(CONTACT_CODE_KEY);
  if (!secret) return;
  askNetwork("members", () => call("chat", secret, "get_members", true), 8000);
  const members = await call("chat", secret, "get_members", false);
  if (!members.some((m) => !myAgents.has(encodeHashToBase64(m.agent)))) return;
  localStorage.removeItem(CONTACT_CODE_KEY);
  await addContact(secret);
  await adoptNames();
  report("contact", true, "joined by the other side");
  if (view === "code" && codeShown?.kind === "contact") openContact(secret);
  status("Contact added.");
}

/** Rejoint l'espace de mes autres appareils, avec les contacts déjà présents ici. */
async function joinSpace(space) {
  const before = contacts;
  localStorage.setItem(SPACE_KEY, space);
  localStorage.setItem(GROUPED_KEY, "1");
  localStorage.removeItem(DEVICE_CODE_KEY);
  expectDevices(2);
  synced = "";
  devices = [];
  const mine = removals.filter((r) => r.kind !== "Device");
  await mySpace("add_device", deviceName());
  for (const contact of before) await mySpace("add_contact", contact);
  for (const removal of mine) await mySpace("remove", removal);
  await sync();
  report("association", true, "space joined");
}

/** Appareil seul qui a montré son code : attend que celui qui l'a lu désigne son espace. */
async function watchDeviceCode() {
  const secret = localStorage.getItem(DEVICE_CODE_KEY);
  if (!secret || grouped()) return;
  askNetwork("offer", () => call("me", secret, "get_space_offer", true), 8000);
  const space = await call("me", secret, "get_space_offer", false);
  if (!space) return;
  await joinSpace(space);
  if (view === "code") show("devices");
  status("Device associated.");
}

/** Appareil associé qui montre son code : revient à la liste quand le nouveau apparaît. */
function watchNewDevice() {
  if (view !== "code" || codeShown?.kind !== "device" || devices.length <= codeShown.devices) return;
  show("devices");
  status("Device associated.");
}

// ---------- Lire un code ----------

let scanKind = null;
let stream = null;

function stopCamera() {
  stream?.getTracks().forEach((track) => track.stop());
  stream = null;
  if (native) cancel().catch(() => {});
}

function closeScanner() {
  scanKind = null;
  stopCamera();
  show(tab);
}

async function startScanner(kind) {
  if (kind === "contact" && !userName()) {
    await showCode("contact", true);
    return;
  }
  scanKind = kind;
  $("scan-title").textContent =
    kind === "device" ? "Scan the QR code shown by your other device" : "Scan your contact's QR code";
  $("pasted").value = "";
  $("frame").hidden = false;
  status("");
  show("scanning");
  try {
    if (native) await scanNative(kind);
    else await scanWebcam(kind);
  } catch (e) {
    // Le champ « paste a code » reste disponible.
    report("scan", false, text(e).slice(0, 200));
    if (scanKind !== kind) return;
    $("frame").hidden = true;
    $("scan-title").textContent = "Camera unavailable: paste the code below";
  }
}

async function scanNative(kind) {
  let permission = await checkPermissions();
  if (permission !== "granted") permission = await requestPermissions();
  if (permission !== "granted") throw new Error("camera permission denied");
  const result = await scan({ windowed: true, formats: [Format.QRCode] });
  if (scanKind === kind) await useCode(result.content);
}

/** Sur Mac : la webcam, décodée dans la page. */
async function scanWebcam(kind) {
  stream = await navigator.mediaDevices.getUserMedia({ video: true });
  if (scanKind !== kind) return stopCamera();
  const video = $("camera");
  video.srcObject = stream;
  await video.play();
  report("scan", true, "webcam started");
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d", { willReadFrequently: true });
  while (scanKind === kind) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    if (!video.videoWidth) continue;
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    context.drawImage(video, 0, 0);
    const { data, width, height } = context.getImageData(0, 0, canvas.width, canvas.height);
    const found = jsQR(data, width, height);
    if (found?.data && scanKind === kind) return useCode(found.data);
  }
}

/** Traite un code scanné ou collé. */
async function useCode(code) {
  const kind = scanKind;
  const value = code.trim();
  const found = Object.keys(PREFIX).find((k) => value.startsWith(PREFIX[k]) && value.length > PREFIX[k].length);
  closeScanner();
  if (!found) return status("This is not a holo-chat code.", true);
  if ((found === "contact") !== (kind === "contact")) {
    return status(
      found === "contact" ? "This is a contact code: use My Contacts." : "This is a device code: use My Devices.",
      true,
    );
  }
  // Un code de contact porte aussi le nom de celui qui le montre.
  const [secret, encodedName = ""] = value.slice(PREFIX[found].length).split(":");
  let name = "";
  try {
    name = decodeURIComponent(encodedName).trim().slice(0, 60);
  } catch {
    // Nom illisible : il arrivera par le réseau.
  }
  if (found === "device") return confirmDevice({ join: false, secret });
  if (found === "space") {
    if (secret === spaceSecret()) return status("These two devices are already associated.", true);
    // Changer de groupe laisserait mes autres appareils de côté.
    if (grouped()) return status("Both devices already belong to different groups.", true);
    return confirmDevice({ join: true, secret });
  }
  if (secret === localStorage.getItem(CONTACT_CODE_KEY)) return status("This is your own code.", true);
  if (removals.some((r) => r.kind === "Contact" && r.id === secret)) {
    return status("You deleted this contact. Ask for a new QR code.", true);
  }
  status("Connecting…");
  await call("chat", secret, "join", userName());
  await addContact(secret, name || NEW_CONTACT);
  await adoptNames();
  report("contact", true, name ? "connected with name" : "connected");
  render();
  openContact(secret);
  status("Contact added.");
}

/** `join` : cet appareil rejoint l'autre ; sinon c'est l'autre qui nous rejoint. */
function confirmDevice(request) {
  confirmAction(
    request.join ? "Join your other devices?" : "Associate this device?",
    request.join
      ? "Your contacts and chats will be shared with them. Accept only if the code comes from your own device."
      : "It will receive all your contacts and chats. Accept only if this device is yours.",
    "Associate",
    () => associate(request),
  );
}

async function associate({ join, secret }) {
  show("devices");
  status("Associating…");
  if (join) await joinSpace(secret);
  else {
    await call("me", secret, "offer_space", spaceSecret());
    expectDevices(devices.length + 1);
    report("association", true, "space offered");
  }
  status("");
  renderDevices();
}

// ---------- Boutons ----------

for (const button of $("tabs").children) {
  button.onclick = () => {
    status("");
    show(button.dataset.tab);
    render();
  };
}
$("associate").onclick = run("scan", () => startScanner("device"));
$("show-device").onclick = run("code", () => showCode("device"));
$("connect").onclick = run("scan", () => startScanner("contact"));
$("show-contact").onclick = run("code", () => showCode("contact"));
$("cancel-scan").onclick = closeScanner;
$("paste").onsubmit = (event) => {
  event.preventDefault();
  useCode($("pasted").value).catch((e) => fail("code", e));
};
$("code-back").onclick = () => show(tab);
$("contact-back").onclick = () => {
  status("");
  show(tab);
  render();
};
$("chat-back").onclick = () => {
  clearTimeout(chatTimer);
  status("");
  show(tab);
  render();
};
$("open-chat").onclick = run("open", () => openChat(selected));
$("label-form").onsubmit = (event) => {
  event.preventDefault();
  const label = $("label").value.trim() || NEW_CONTACT;
  run("label", async () => {
    await mySpace("rename_contact", { secret: selected, label });
    contacts = await mySpace("get_contacts", false);
    $("label").blur();
    report("contact", true, "label saved");
    status("Saved.");
  })();
};
$("name-form").onsubmit = (event) => {
  event.preventDefault();
  run("name", saveName)();
};
$("about-app").onclick = () => {
  status("");
  show("about");
};
$("about-back").onclick = () => show(tab);
$("about-user").onclick = run("code", () => showCode("contact", true));
$("about-device").onclick = run("code", () => showCode("device", true));
$("copy").onclick = run("copy", async () => {
  await navigator.clipboard.writeText(codeShown.value);
  $("copy").textContent = "Copied";
  setTimeout(() => ($("copy").textContent = "Copy code"), 1500);
});
$("confirm-yes").onclick = run("confirm", async () => {
  const action = pending;
  pending = null;
  await action?.();
});
$("confirm-no").onclick = () => {
  pending = null;
  if (cancelled) cancelled();
  else show(tab);
};
// Le clavier iOS recouvre la page au lieu de la réduire : on suit la zone visible.
window.visualViewport?.addEventListener("resize", () => {
  document.body.style.height = window.visualViewport.height + "px";
  window.scrollTo(0, 0);
  $("messages").scrollTop = $("messages").scrollHeight;
});
// iOS fait parfois défiler la page après coup, ce qui sort le champ de saisie de l'écran : elle reste en haut.
window.addEventListener("scroll", () => window.scrollTo(0, 0));
$("send").onsubmit = async (event) => {
  event.preventDefault();
  const input = $("text");
  const message = input.value.trim();
  const button = event.target.querySelector("button");
  if (!message || view !== "chat" || button.disabled) return;
  button.disabled = true;
  try {
    await call("chat", selected, "send_message", message);
    input.value = "";
    report("send", true, "message saved");
    refreshChat();
  } catch (e) {
    fail("send", e);
  }
  button.disabled = false;
};

/** Toutes les 3 s : synchronise, surveille les codes affichés, rafraîchit les listes. */
async function tick() {
  for (const [step, action] of [
    ["sync", sync],
    ["names", adoptNames],
    ["contact-code", watchContactCode],
    ["device-code", watchDeviceCode],
    ["new-device", async () => watchNewDevice()],
    ["previews", refreshPreviews],
  ]) {
    try {
      await action();
    } catch (e) {
      report(step, false, text(e).slice(0, 200));
    }
  }
  render();
  setTimeout(tick, 3000);
}

try {
  native = await invoke("can_scan");
  client = await AppWebsocket.connect();
  me = encodeHashToBase64(client.myPubKey);
  myAgents = new Set([me]);
  $("version").textContent = "Version " + (await getVersion());
  status("");
  report("start", true, "me=" + me.slice(-8));
  show("chats");
  // Avant toute mise en relation, choisir son nom.
  if (!userName()) {
    show("settings");
    await showCode("contact", true);
  }
  tick();
} catch (e) {
  fail("start", e);
}
