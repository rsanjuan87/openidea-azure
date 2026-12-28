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

function row(item) {
  const node = el(
    "div",
    { className: "row", tabIndex: 0, draggable: !!state.board },
    icon(item.icon, item.state.label),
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
  const select = () => send({ op: "select", id: item.id });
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

function actionButton(action) {
  const primary = action.id === "checkout" ? "primary" : "";
  return button(action.label, () => send({ op: "do", action: action.id, id: state.selected, value: action.value }), {
    className: primary,
  });
}

function drawDetail() {
  const detail = state.detail;
  const root = $("detail");
  if (!detail) return root.replaceChildren();
  const nodes = [
    el("h2", { textContent: detail.title }),
    el("div", { className: "subtitle", textContent: detail.subtitle }),
    el("div", { className: "labels" }, ...detail.marks.map((m) => el("span", {}, icon(m.icon), el("span", { textContent: m.label })))),
    el("div", { className: "actions" }, ...detail.actions.map(actionButton)),
  ];
  for (const section of detail.sections) {
    nodes.push(el("h3", { textContent: section.title }));
    for (const line of section.rows) {
      nodes.push(
        el(
          "div",
          { className: "line" },
          line.icon && icon(line.icon),
          el("span", { textContent: line.text }),
          ...line.actions.map(actionButton),
        ),
      );
    }
    if (section.text) nodes.push(el("pre", { textContent: section.text }));
  }
  root.replaceChildren(...nodes);
}

function draw() {
  const { tabs = [], filters = [], toolbar = [], commands = [], labels } = state;
  $("tabs").replaceChildren(
    ...tabs.map((tab) => {
      const node = button(tab.label, () => send({ op: "tab", tab: tab.id }));
      node.setAttribute("role", "tab");
      node.setAttribute("aria-selected", tab.active);
      return node;
    }),
  );
  $("filters").replaceChildren(
    ...filters.map((filter) => {
      const node = button(filter.label, () => send({ op: "filter", value: filter.id }));
      node.setAttribute("aria-pressed", filter.active);
      return node;
    }),
  );
  $("toolbar").replaceChildren(...toolbar.map((a) => button(a.label, () => send({ op: "do", action: a.id }))));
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
}

$("search").oninput = drawList;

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
});
send({ op: "ready" });
