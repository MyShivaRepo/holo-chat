// Glisser une ligne de droite à gauche découvre « Delete » : au doigt, à la souris
// ou au pavé tactile. Une seule ligne ouverte à la fois.
const WIDTH = 88; // largeur du bouton, comme dans style.css
let open = null; // ligne ouverte

function set(li, offset) {
  li.classList.toggle("revealed", offset < 0);
  // La ligne rétrécit au lieu de sortir de l'écran : on voit ce qu'on supprime.
  li.querySelector(".swipe").style.marginRight = offset ? `${-offset}px` : "";
}

function close() {
  if (open) set(open, 0);
  open = null;
}

// Toucher ailleurs referme la ligne ouverte. Cette écoute au niveau de la page
// est aussi ce qui permet à iOS de transmettre l'appui sur « Delete » après un
// glissement : sans elle, l'appui est ignoré.
document.addEventListener(
  "pointerdown",
  (event) => {
    if (open && !open.contains(event.target)) close();
  },
  true,
);
for (const type of ["pointerup", "pointercancel", "click"]) document.addEventListener(type, () => {}, true);

/** Rend `li` glissable ; son unique enfant devient la partie qui coulisse. */
export function swipeable(li, onDelete) {
  const content = document.createElement("div");
  content.className = "swipe";
  content.append(...li.childNodes);
  const button = document.createElement("button");
  button.type = "button";
  button.className = "delete";
  button.textContent = "Delete";
  button.onclick = () => {
    close();
    onDelete();
  };
  li.append(button, content);
  li.classList.add("swipeable");

  let start = null; // { x, y, from, offset }
  let dragged = false;
  content.addEventListener("pointerdown", (event) => {
    dragged = false;
    start = { x: event.clientX, y: event.clientY, from: open === li ? -WIDTH : 0 };
  });
  content.addEventListener("pointermove", (event) => {
    if (!start) return;
    const dx = event.clientX - start.x;
    if (!dragged) {
      if (Math.abs(dx) < 8 || Math.abs(dx) < Math.abs(event.clientY - start.y)) return;
      dragged = true;
      // Au doigt la capture est déjà implicite ; on ne la demande qu'à la souris.
      if (event.pointerType === "mouse") content.setPointerCapture(event.pointerId);
      li.classList.add("dragging");
    }
    getSelection()?.removeAllRanges();
    start.offset = Math.max(-WIDTH, Math.min(0, start.from + dx));
    set(li, start.offset);
  });
  const end = () => {
    if (start && dragged) {
      li.classList.remove("dragging");
      const stays = start.offset < -WIDTH / 2;
      set(li, stays ? -WIDTH : 0);
      open = stays ? li : null;
    }
    start = null;
  };
  content.addEventListener("pointerup", end);
  content.addEventListener("pointercancel", end);
  // Un glissement, ou un toucher sur une ligne ouverte, n'ouvre rien.
  content.addEventListener(
    "click",
    (event) => {
      if (!dragged && open !== li) return;
      event.stopPropagation();
      event.preventDefault();
      if (!dragged) close();
      dragged = false;
    },
    true,
  );
  // Pavé tactile du Mac : balayage horizontal à deux doigts.
  content.addEventListener(
    "wheel",
    (event) => {
      if (Math.abs(event.deltaX) <= Math.abs(event.deltaY)) return;
      event.preventDefault();
      if (event.deltaX > 8) {
        if (open !== li) close();
        set(li, -WIDTH);
        open = li;
      } else if (event.deltaX < -8 && open === li) close();
    },
    { passive: false },
  );
  return li;
}
