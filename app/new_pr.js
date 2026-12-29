// The new pull request dialog: what is typed stays here, the plugin answers
// with the branches, the texts from the commits and how the creation went.
const $ = (id) => document.getElementById(id);
const send = (op, more = {}) => openidea.postMessage(JSON.stringify({ op, ...more }));
const chosen = { source: "", target: "" };
let branches = { local: [], remote: [] };
let labels = {};
let picker = null;
let waiting = false;

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children);
  return node;
}

// One request at a time: a second click would create a second pull request.
function ask(op, more) {
  if (waiting) return;
  waiting = true;
  $("error").textContent = "";
  update();
  send(op, { ...chosen, ...more });
}

function update() {
  for (const id of ["create", "fill-title", "fill-description"]) $(id).disabled = waiting;
  $("busy").hidden = !waiting;
  for (const side of ["source", "target"]) {
    $(side).textContent = `${chosen[side] || "—"} ▾`;
    $(side).setAttribute("aria-label", `${$(`${side}-label`).textContent}: ${chosen[side]}`);
  }
}

function closePicker(refocus) {
  if (!picker) return;
  picker.node.remove();
  picker.opener.setAttribute("aria-expanded", "false");
  if (refocus) picker.opener.focus();
  picker = null;
}

function openPicker(side) {
  const opener = $(side);
  if (picker?.opener === opener) return closePicker(true);
  closePicker();
  const search = el("input", { type: "text", placeholder: labels.search });
  search.setAttribute("aria-label", labels.search);
  const options = el("div", { className: "options" });
  options.setAttribute("role", "listbox");
  const node = el("div", { className: "picker" }, search, options);
  let rows = [];
  let at = 0;

  const choose = (name) => {
    chosen[side] = name;
    closePicker(true);
    update();
  };
  const highlight = (to) => {
    at = Math.max(0, Math.min(to, rows.length - 1));
    rows.forEach((row, i) => {
      row.classList.toggle("active", i === at);
      row.setAttribute("aria-selected", i === at);
    });
    rows[at]?.scrollIntoView({ block: "nearest" });
  };
  const fill = () => {
    const wanted = search.value.toLowerCase();
    rows = [];
    options.replaceChildren();
    for (const group of ["local", "remote"]) {
      const names = branches[group].filter((name) => name.toLowerCase().includes(wanted));
      if (!names.length) continue;
      options.append(el("div", { className: "group", textContent: labels[group] }));
      for (const name of names) {
        const row = el("div", { className: "option", textContent: name, onclick: () => choose(name) });
        row.setAttribute("role", "option");
        rows.push(row);
        options.append(row);
      }
    }
    highlight(rows.findIndex((row) => row.textContent === chosen[side]));
  };
  search.oninput = fill;
  search.onkeydown = (event) => {
    if (event.key === "ArrowDown") highlight(at + 1);
    else if (event.key === "ArrowUp") highlight(at - 1);
    else if (event.key === "Enter") rows[at]?.click();
    else if (event.key === "Escape") closePicker(true);
    else if (event.key === "Tab") return closePicker(true);
    else return;
    // Escape closes the list only, not the dialog.
    event.preventDefault();
    event.stopPropagation();
  };

  const box = opener.getBoundingClientRect();
  Object.assign(node.style, { left: `${box.left}px`, top: `${box.bottom + 2}px`, width: `${box.width}px` });
  document.body.append(node);
  opener.setAttribute("aria-expanded", "true");
  picker = { node, opener };
  fill();
  search.focus();
}

for (const side of ["source", "target"]) $(side).onclick = () => openPicker(side);
for (const part of ["title", "description"]) $(`fill-${part}`).onclick = () => ask("fill", { field: part });
// No <form>: the IDE's sandboxed frame does not allow submitting one.
const create = () => ask("create", { title: $("title").value, description: $("description").value, draft: $("draft").checked });
$("create").onclick = create;
$("cancel").onclick = () => openidea.dialog.close();
$("title").onkeydown = (event) => event.key === "Enter" && create();
addEventListener("pointerdown", (event) => {
  if (picker && !picker.node.contains(event.target) && !picker.opener.contains(event.target)) closePicker();
});
addEventListener("resize", () => closePicker());

openidea.onMessage((text) => {
  const state = JSON.parse(text);
  // A creation left behind by a closed dialog must not close this one.
  if (state.done) return waiting && openidea.dialog.close();
  waiting = false;
  if (state.labels) {
    ({ labels, local: branches.local, remote: branches.remote } = state);
    chosen.source = state.source;
    chosen.target = state.target;
    for (const name of ["source", "target", "title", "description", "draft"]) $(`${name}-label`).textContent = labels[name];
    for (const part of ["title", "description"]) $(`fill-${part}`).textContent = labels.fromBranch;
    $("cancel").textContent = labels.cancel;
    $("create").textContent = labels.create;
    $("form").hidden = false;
  }
  if (state.fill) $(state.fill.field).value = state.fill.text;
  $("error").textContent = state.error || "";
  // Without a repository there are no labels: only the reason is shown.
  if (state.error) $("form").hidden = false;
  update();
});
send("ready");
