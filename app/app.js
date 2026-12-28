// Draws the state the plugin posts and sends back what the person does.
const $ = (id) => document.getElementById(id);
const send = (message) => {
  if (message.op !== "copy") $("busy").hidden = false;
  openidea.postMessage(JSON.stringify(state.context ? { ...message, context: state.context } : message));
};

const circle = (x, y, r = 2) => `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
const ICONS = {
  "pr-open": circle(4, 4) + circle(4, 12) + circle(12, 12) + "M4 6v4M8 4h2a2 2 0 012 2v4",
  "pr-draft": circle(4, 4) + circle(4, 12) + circle(12, 12) + "M4 6v4M12 4v.5M12 7v.5",
  "pr-completed": circle(4, 4) + circle(4, 12) + circle(12, 9) + "M4 6v4M6 5c1 3 2 4 4 4",
  "pr-abandoned": circle(4, 4) + circle(4, 12) + circle(12, 12) + "M4 6v4M10 3l4 4M14 3l-4 4M12 9v1",
  conflict: "M8 2l6.5 11.5h-13zM8 6.5v3M8 11.5v.1",
  ok: circle(8, 8, 6) + "M5.2 8.2l2 2 3.6-4",
  fail: circle(8, 8, 6) + "M5.8 5.8l4.4 4.4M10.2 5.8l-4.4 4.4",
  pending: circle(8, 8, 6) + "M8 4.8V8l2.2 1.6",
  running: "M13.5 8a5.5 5.5 0 11-2-4.2M12 1.5v2.8H9.2",
  canceled: circle(8, 8, 6) + "M3.8 12.2l8.4-8.4",
  none: circle(8, 8, 6),
  auto: "M9 1.5L3.5 9H8l-1 5.5L12.5 7H8z",
  comment: "M2 3h12v8H7l-3 2.5V11H2z",
  "work-item": "M3 2.5h10v11H3zM5.5 6h5M5.5 9h3",
  branch: circle(5, 4) + circle(5, 12) + circle(11, 5) + "M5 6v4M11 7c0 2.5-3 2.5-6 3",
  tag: "M2 2h5.5l6.5 6.5-5.5 5.5L2 7.5zM5 5v.1",
  commit: circle(8, 8, 3) + "M1.5 8H5M11 8h3.5",
  pipeline: circle(3.5, 8) + circle(12.5, 8) + "M5.5 8h5",
  checkout: "M8 1.5v8M5 6.5l3 3 3-3M2.5 10.5v3h11v-3",
  refresh: "M13.5 8a5.5 5.5 0 11-2-4.2M12 1.5v2.8H9.2",
  chevron: "M4.5 6.5L8 10l3.5-3.5",
  suggest: "M2 3h12v8H7l-3 2.5V11H2zM5.5 7l1.8 1.8L10.8 5.3",
  undo: "M5.5 3L2.5 6l3 3M2.5 6h7a4 4 0 010 8H6",
  more: circle(3, 8, 1) + circle(8, 8, 1) + circle(13, 8, 1),
};

function icon(name, label) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", name);
  const path = document.createElementNS(svg.namespaceURI, "path");
  path.setAttribute("d", ICONS[name] || ICONS.none);
  svg.append(path);
  if (!label) {
    svg.setAttribute("aria-hidden", "true");
    return svg;
  }
  // The wrapper carries the tooltip: WebKit shows none for an SVG.
  const span = document.createElement("span");
  span.title = label;
  span.setAttribute("role", "img");
  span.setAttribute("aria-label", label);
  span.append(svg);
  return span;
}

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter(Boolean));
  return node;
}

function button(label, onclick, extra = {}) {
  return el("button", { type: "button", textContent: label, onclick, ...extra });
}

function iconButton(name, label, onclick) {
  const node = button("", onclick, { className: "icon", title: label });
  node.setAttribute("aria-label", label);
  node.append(icon(name));
  return node;
}

let state = { items: [], labels: {} };

// Initials on a colour of their own: Azure's pictures need a signed-in request.
function avatar(name, state) {
  const words = name.replace(/@.*/, "").split(/[\s._-]+/).filter(Boolean);
  const initials = [words[0], words.length > 1 && words[words.length - 1]].filter(Boolean).map((w) => [...w][0]);
  const hue = [...name].reduce((sum, c) => (sum * 31 + c.codePointAt(0)) % 360, 7);
  const node = el("span", { className: "avatar", textContent: initials.join("").toUpperCase(), title: name });
  node.style.background = `hsl(${hue} 45% 42%)`;
  if (state) node.append(el("span", { className: "badge" }, state));
  return node;
}

function row(item) {
  const state_ = icon(item.icon, item.state.label);
  const node = el(
    "div",
    { className: "row", tabIndex: 0, draggable: !!state.board },
    item.person ? avatar(item.person, state_) : el("span", { className: "lead" }, state_),
    el(
      "div",
      { className: "text" },
      el("div", { className: "title", textContent: item.title, title: item.title }),
      el("div", { className: "subtitle", textContent: item.subtitle }),
    ),
    el("span", { className: "marks" }, ...item.marks.map((m) => icon(m.icon, m.label))),
    item.checkout &&
      iconButton("checkout", item.checkout, (event) => {
        event.stopPropagation();
        send({ op: "do", action: "checkout", id: item.id });
      }),
  );
  node.setAttribute("role", "option");
  node.setAttribute("aria-selected", item.id === state.selected);
  node.dataset.id = item.id;
  const select = () => {
    dismissed = null;
    showLayout();
    send({ op: "select", id: item.id });
  };
  node.onclick = select;
  node.onkeydown = (event) => {
    if (event.target !== node) return;
    const rows = [...$("list").querySelectorAll(".row")];
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) rows[rows.indexOf(node) + step]?.focus();
    else if (event.key === "Enter" || event.key === " ") select();
    else return;
    event.preventDefault();
  };
  node.ondragstart = (event) => event.dataTransfer.setData("text/plain", item.id);
  return node;
}

function drawList() {
  const wanted = $("search").value.trim().toLowerCase();
  const found = state.items.filter((i) => `${i.title} ${i.subtitle}`.toLowerCase().includes(wanted));
  const focused = document.activeElement?.dataset?.id;
  const list = $("list");
  if (state.board) {
    const columns = state.board.map((name) => {
      const column = el(
        "div",
        { className: "column" },
        el("h3", { textContent: name }),
        ...found.filter((i) => i.column === name).map(row),
      );
      column.ondragover = (event) => {
        event.preventDefault();
        column.classList.add("over");
      };
      column.ondragleave = () => column.classList.remove("over");
      column.ondrop = (event) => {
        event.preventDefault();
        const id = event.dataTransfer.getData("text/plain");
        const item = state.items.find((i) => i.id === id);
        column.classList.remove("over");
        if (item && item.column !== name) send({ op: "do", action: "move", id, value: name });
      };
      return column;
    });
    list.removeAttribute("role");
    list.replaceChildren(el("div", { className: "board" }, ...columns));
  } else {
    list.setAttribute("role", "listbox");
    list.replaceChildren(...found.map(row));
  }
  if (focused) list.querySelector(`[data-id="${CSS.escape(focused)}"]`)?.focus();
}

const run = (action) => send({ op: "do", action: action.id, id: state.selected, value: action.value });

function actionButton(action) {
  const primary = action.id === "checkout" ? "primary" : "";
  return button(action.label, () => run(action), { className: primary });
}

let openMenu = null;
function closeMenu(refocus) {
  if (!openMenu) return;
  const { list, opener } = openMenu;
  openMenu = null;
  list.remove();
  opener.setAttribute("aria-expanded", "false");
  if (refocus) opener.focus();
}

// A button that opens its actions in a popup, moved through with the arrows.
function menuButton(label, actions) {
  const more = label === state.labels.more;
  const opener = button(more ? "" : label, () => (openMenu?.opener === opener ? closeMenu() : show()), {
    className: "menu-button",
    title: more ? label : "",
  });
  opener.setAttribute("aria-haspopup", "menu");
  opener.setAttribute("aria-expanded", "false");
  if (more) opener.setAttribute("aria-label", label);
  opener.append(icon(more ? "more" : "chevron"));
  opener.onkeydown = (event) => {
    if (event.key !== "ArrowDown") return;
    event.preventDefault();
    show();
  };

  function show() {
    closeMenu();
    const items = actions.map((action) =>
      button(
        action.label,
        () => {
          closeMenu(true);
          run(action);
        },
        { className: action.danger ? "danger" : "", tabIndex: -1 },
      ),
    );
    for (const item of items) item.setAttribute("role", "menuitem");
    items.forEach((item, i) => actions[i].icon && item.prepend(icon(actions[i].icon)));
    const list = el("div", { className: "menu" }, ...items);
    list.setAttribute("role", "menu");
    list.setAttribute("aria-label", label);
    list.onkeydown = (event) => {
      const at = items.indexOf(document.activeElement);
      const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[event.key];
      if (to !== undefined) items[(to + items.length) % items.length].focus();
      else if (event.key === "Escape") closeMenu(true);
      else if (event.key === "Tab") return closeMenu(true);
      else return;
      event.preventDefault();
    };
    document.body.append(list);
    const at = opener.getBoundingClientRect();
    const left = Math.min(at.left, document.body.clientWidth - list.offsetWidth - 4);
    const below = at.bottom + 2;
    const top = below + list.offsetHeight > window.innerHeight ? at.top - list.offsetHeight - 2 : below;
    list.style.left = `${Math.max(left, 4)}px`;
    list.style.top = `${Math.max(top, 4)}px`;
    opener.setAttribute("aria-expanded", "true");
    openMenu = { list, opener };
    items[0].focus();
  }
  return opener;
}

// Actions of one group share a menu; a group of one stays a button.
function actionBar(actions) {
  const groups = new Map();
  for (const action of actions) {
    const key = action.group || action.id;
    groups.set(key, [...(groups.get(key) || []), action]);
  }
  const nodes = [...groups].map(([key, list]) =>
    list[0].group && (list.length > 1 || key === state.labels.more) ? menuButton(key, list) : actionButton(list[0]),
  );
  return el("div", { className: "actions" }, ...nodes);
}

function detailRow(line) {
  const lead = line.person ? avatar(line.person, line.icon && icon(line.icon)) : line.icon && icon(line.icon);
  const head = (line.title || line.meta) &&
    el(
      "div",
      {},
      line.title && el("strong", { textContent: line.title }),
      line.meta && el("span", { className: "meta", textContent: line.meta }),
    );
  return el(
    "div",
    { className: "line" },
    lead,
    el(
      "div",
      { className: "body" },
      head,
      line.text && el("div", { className: "words", textContent: line.text }),
      ...line.replies.map((reply) =>
        el("div", { className: "reply" }, avatar(reply.person), el("span", { className: "words", textContent: reply.text })),
      ),
      line.actions.length && el("div", { className: "links" }, ...line.actions.map(actionButton)),
    ),
  );
}

// A board takes the whole panel until a card is opened.
let dismissed = null;
const detailOpen = () => !!state.board && !!state.detail && dismissed !== state.selected;
function showLayout() {
  const main = document.querySelector("main");
  main.classList.toggle("boarding", !!state.board);
  main.classList.toggle("open", detailOpen());
}
function closeDetail() {
  dismissed = state.selected;
  showLayout();
  $("list").querySelector(`[data-id="${CSS.escape(dismissed)}"]`)?.focus();
}

// The accounts, with the az they are signed in to.
function showAccounts(info) {
  $("accounts")?.remove();
  const dialog = el("dialog", { id: "accounts" });
  dialog.setAttribute("aria-labelledby", "accounts-title");
  const close = button("×", () => dialog.close(), { className: "close", title: info.close });
  close.setAttribute("aria-label", info.close);
  const account = ({ user, subscriptions }) =>
    el(
      "section",
      { className: "person" },
      avatar(user),
      el(
        "div",
        { className: "body" },
        el("strong", { textContent: user }),
        el(
          "ul",
          {},
          ...subscriptions.map((s) =>
            el("li", {}, el("span", { textContent: s.name }), s.active && el("span", { className: "pill ok", textContent: info.active })),
          ),
        ),
      ),
    );
  dialog.append(
    el("header", {}, el("h2", { id: "accounts-title", textContent: info.title }), close),
    el("div", { className: "people" }, ...(info.accounts.length ? info.accounts.map(account) : [el("p", { textContent: info.empty })])),
    el(
      "footer",
      {},
      el(
        "div",
        { className: "az" },
        el("strong", { textContent: `az ${info.version}` }),
        el("code", { textContent: info.path || info.unknown }),
      ),
      button(info.choose, () => {
        dialog.close();
        send({ op: "do", action: "az-path" });
      }),
      button(
        info.add,
        () => {
          dialog.close();
          send({ op: "do", action: "add-account" });
        },
        { className: "primary" },
      ),
    ),
  );
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}

function drawDetail() {
  const detail = state.detail;
  const root = $("detail");
  if (!detail) return root.replaceChildren();
  const [source, target] = detail.chips;
  const chip = (name) => el("span", { className: "chip", textContent: name });
  const close = state.board && button("×", closeDetail, { className: "close", title: state.labels.close });
  close?.setAttribute("aria-label", state.labels.close);
  const nodes = [
    ...(close ? [close] : []),
    el("h2", { textContent: detail.title }),
    el(
      "div",
      { className: "byline" },
      detail.person && avatar(detail.person),
      el("span", { className: "subtitle", textContent: detail.subtitle }),
      source && chip(source),
      target && el("span", { className: "subtitle", textContent: "→" }),
      target && chip(target),
    ),
    el("div", { className: "labels" }, ...detail.marks.map((m) => el("span", { className: "pill" }, icon(m.icon), el("span", { textContent: m.label })))),
    actionBar(detail.actions),
  ];
  for (const section of detail.sections) {
    const count = section.rows.length;
    nodes.push(
      el("h3", {}, el("span", { textContent: section.title }), count && el("span", { className: "count", textContent: count })),
    );
    nodes.push(...section.rows.map(detailRow));
    if (section.text) nodes.push(el("pre", { textContent: section.text }));
  }
  root.replaceChildren(...nodes);
}

// Buttons are redrawn on every state: the focused one is found again by its place.
function focusKey() {
  const node = document.activeElement;
  const area = node?.closest("#filters, #toolbar, #detail, #problem");
  if (!area || node.dataset.id) return null;
  return [area.id, [...area.querySelectorAll("button")].indexOf(node)];
}

function draw() {
  closeMenu();
  const focused = focusKey();
  const { filters = [], toolbar = [], commands = [], labels } = state;
  $("filters").replaceChildren(
    ...filters.map((filter) => {
      const node = button(filter.label, () => send({ op: "filter", value: filter.id }));
      node.setAttribute("aria-pressed", filter.active);
      return node;
    }),
  );
  $("toolbar").replaceChildren(...toolbar.map((a) => button(a.label, () => send({ op: "do", action: a.id }))));
  if (state.account) {
    const account = button("", () => send({ op: "do", action: "accounts" }), { className: "account", title: labels.account });
    account.append(avatar(state.account), el("span", { textContent: state.account }));
    account.setAttribute("aria-label", `${labels.account}: ${state.account}`);
    $("toolbar").append(account);
  }
  $("search").placeholder = labels.search || "";
  $("search").setAttribute("aria-label", labels.search || "");
  const refresh = iconButton("refresh", labels.refresh || "", () => send({ op: "refresh" }));
  refresh.id = "refresh";
  $("refresh").replaceWith(refresh);
  $("problem").replaceChildren(
    ...(state.message ? [el("div", { textContent: state.message })] : []),
    ...commands.map((c) =>
      el(
        "div",
        { className: "command" },
        el("code", { textContent: c.line }),
        button(c.copy, () => send({ op: "copy", id: c.id })),
        button(c.run, () => send({ op: "do", action: c.id })),
      ),
    ),
  );
  drawList();
  drawDetail();
  showLayout();
  if (focused) $(focused[0]).querySelectorAll("button")[focused[1]]?.focus();
}

$("search").oninput = drawList;
addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !openMenu && !$("accounts") && detailOpen()) closeDetail();
});
addEventListener("pointerdown", (event) => {
  if (openMenu && !openMenu.list.contains(event.target) && !openMenu.opener.contains(event.target)) closeMenu();
});
addEventListener("resize", () => closeMenu());
addEventListener("blur", () => closeMenu());

// The list's width, dragged or moved with the arrow keys.
const resize = (width) => {
  const bounded = Math.min(Math.max(width, 160), document.body.clientWidth - 200);
  document.documentElement.style.setProperty("--list-width", `${bounded}px`);
};
$("splitter").onpointerdown = (down) => {
  $("splitter").setPointerCapture(down.pointerId);
  $("splitter").onpointermove = (move) => resize(move.clientX);
  $("splitter").onpointerup = () => ($("splitter").onpointermove = null);
};
$("splitter").onkeydown = (event) => {
  const step = { ArrowLeft: -24, ArrowRight: 24 }[event.key];
  if (step) resize($("list").offsetWidth + step);
};

openidea.onMessage((text) => {
  state = JSON.parse(text);
  $("busy").hidden = true;
  draw();
  if (state.dialog) showAccounts(state.dialog);
});
send({ op: "ready" });
