// The Azure CLI dialog: draws the state the plugin posts.
const root = document.getElementById("setup");
const send = (op, value = "") => openidea.postMessage(JSON.stringify({ op, value }));

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter(Boolean));
  return node;
}

function mark(ok) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("class", ok ? "ok" : "fail");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", `M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0${ok ? "M5.2 8.2l2 2 3.6-4" : "M5.8 5.8l4.4 4.4M10.2 5.8l-4.4 4.4"}`);
  svg.append(path);
  return svg;
}

function avatar(name) {
  const words = name.replace(/@.*/, "").split(/[\s._-]+/).filter(Boolean);
  const initials = [words[0], words.length > 1 && words[words.length - 1]].filter(Boolean).map((w) => [...w][0]);
  const hue = [...name].reduce((sum, c) => (sum * 31 + c.codePointAt(0)) % 360, 7);
  const node = el("span", { className: "avatar", textContent: initials.join("").toUpperCase(), title: name });
  node.style.background = `hsl(${hue} 45% 42%)`;
  return node;
}

const button = (text, onclick, props = {}) => el("button", { type: "button", textContent: text, onclick, ...props });
const heading = (text) => el("h3", { textContent: text });

function account({ user, subscriptions }, labels) {
  const rows = subscriptions.map((s) =>
    el("li", {}, el("span", { textContent: s.name }), s.active && el("span", { className: "pill ok", textContent: labels.active })),
  );
  return el("section", { className: "person" }, avatar(user), el("div", { className: "body" }, el("strong", { textContent: user }), el("ul", {}, ...rows)));
}

function job({ title, log, running, ok }, labels) {
  const output = el("div", { className: "log", textContent: log });
  const answer = el("input", { type: "text", id: "answer" });
  answer.setAttribute("aria-label", labels.send);
  const submit = () => {
    send("input", answer.value);
    answer.value = "";
  };
  answer.onkeydown = (event) => event.key === "Enter" && submit();
  return el(
    "section",
    {},
    heading(title),
    output,
    running
      ? el("div", { className: "field" }, answer, button(labels.send, submit), button(labels.cancel, () => send("cancel")))
      : el("div", { className: "result" }, mark(ok), el("span", { textContent: ok ? labels.done : labels.failed })),
    running && el("p", { className: "hint", textContent: labels.running }),
  );
}

function about({ labels, donations, copied }) {
  return [
    heading(labels.disclaimerTitle),
    el("p", { className: "legal", textContent: labels.disclaimer }),
    heading(labels.donationsTitle),
    el("p", { className: "legal", textContent: labels.donations }),
    ...donations.map((d) =>
      el(
        "div",
        { className: "method" },
        el("img", { className: "qr", alt: `QR ${d.name}`, src: `data:image/svg+xml,${encodeURIComponent(d.qr)}` }),
        el("div", { className: "body" }, el("strong", { textContent: d.name }), el("br"), el("code", { textContent: d.url })),
        button(copied === d.id ? labels.copied : labels.copy, () => send("copy", d.id), { id: `copy-${d.id}` }),
      ),
    ),
  ];
}

function draw(state) {
  const { labels } = state;
  const typed = document.getElementById("answer")?.value;
  const focused = document.activeElement?.id;
  const path = el("input", { type: "text", id: "path", readOnly: true, value: state.path });
  path.setAttribute("aria-label", labels.az);
  const choose = button("…", () => send("choose"), { title: labels.choose });
  choose.setAttribute("aria-label", labels.choose);
  const az = state.version
    ? [
        heading(`${labels.az} ${state.version}`),
        el("div", { className: "field" }, path, choose),
        el("p", { className: "hint", textContent: labels.chooseHint }),
      ]
    : [
        heading(labels.az),
        el("div", { className: "result" }, mark(false), el("span", { textContent: labels.missing })),
        ...state.methods.map((m) =>
          el(
            "div",
            { className: "method" },
            el("div", { className: "body" }, el("strong", { textContent: labels.global }), el("br"), el("code", { textContent: m.line })),
            button(labels.download, () => send("install", m.id), { className: "primary", disabled: !!state.job?.running }),
          ),
        ),
        el("p", { className: "hint", textContent: `${labels.page} ${state.page}` }),
        el("p", { className: "hint", textContent: labels.chooseHint }),
      ];
  const connection = state.version && [
    heading(labels.check),
    button(labels.check, () => send("check")),
    state.check && el("div", { className: "result" }, mark(state.check.ok), el("span", { textContent: state.check.text })),
    state.check?.fix && button(labels.extension, () => send(state.check.fix), { className: "primary", disabled: !!state.job?.running }),
  ];
  const accounts = state.version && [
    heading(labels.accounts),
    ...(state.accounts.length ? state.accounts.map((a) => account(a, labels)) : [el("p", { textContent: labels.empty })]),
    button(labels.add, () => send("login"), { className: "primary", disabled: !!state.job?.running }),
  ];
  const running = state.job && job(state.job, labels);
  const shown =
    state.section === "about"
      ? about(state)
      : state.section === "accounts"
      ? [...(accounts || [el("p", { textContent: labels.missing })]), running]
      : [...az, running, ...(connection || [])];
  root.replaceChildren(...shown.filter(Boolean));
  const answer = document.getElementById("answer");
  if (answer && typed) answer.value = typed;
  if (focused) document.getElementById(focused)?.focus();
  const output = root.querySelector(".log");
  if (output) output.scrollTop = output.scrollHeight;
}

// A running program is asked for more of its output.
let timer = null;
openidea.onMessage((text) => {
  const state = JSON.parse(text);
  clearTimeout(timer);
  if (state.job?.running) timer = setTimeout(() => send("poll"), 1000);
  draw(state);
});
send("ready");
