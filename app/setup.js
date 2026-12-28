// The accounts dialog: draws the list the plugin posts.
const root = document.getElementById("setup");
const send = (op) => openidea.postMessage(JSON.stringify({ op }));

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter(Boolean));
  return node;
}

function avatar(name) {
  const words = name.replace(/@.*/, "").split(/[\s._-]+/).filter(Boolean);
  const initials = [words[0], words.length > 1 && words[words.length - 1]].filter(Boolean).map((w) => [...w][0]);
  const hue = [...name].reduce((sum, c) => (sum * 31 + c.codePointAt(0)) % 360, 7);
  const node = el("span", { className: "avatar", textContent: initials.join("").toUpperCase(), title: name });
  node.style.background = `hsl(${hue} 45% 42%)`;
  return node;
}

function account({ user, subscriptions }, labels) {
  const rows = subscriptions.map((s) =>
    el("li", {}, el("span", { textContent: s.name }), s.active && el("span", { className: "pill ok", textContent: labels.active })),
  );
  return el("section", { className: "person" }, avatar(user), el("div", { className: "body" }, el("strong", { textContent: user }), el("ul", {}, ...rows)));
}

openidea.onMessage((text) => {
  const { accounts, labels } = JSON.parse(text);
  const add = el("button", {
    type: "button",
    className: "primary",
    textContent: labels.add,
    onclick: () => {
      send("login");
      openidea.dialog?.close();
    },
  });
  root.replaceChildren(
    el("h3", { textContent: labels.title }),
    ...(accounts.length ? accounts.map((a) => account(a, labels)) : [el("p", { textContent: labels.empty })]),
    add,
  );
});
send("ready");
