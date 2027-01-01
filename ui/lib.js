// Small helpers every page uses.
export const { invoke } = window.__TAURI__.core;

/** Names on disk can be anything, so text only ever goes in as text, never as HTML. */
export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.flat(Infinity).filter((c) => c !== null && c !== undefined && c !== ""));
  return node;
}

export const button = (label, onclick, className = "button") => el("button", { type: "button", textContent: label, onclick, className });

export function size(bytes) {
  if (bytes >= 9.995e11) return `${(bytes / 1e12).toFixed(1)} TB`;
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(bytes ? 1 : 0, Math.round(bytes / 1e3))} KB`;
}

export const total = (things) => things.reduce((sum, t) => sum + t.size, 0);
export const count = (n, one) => `${n.toLocaleString()} ${one}${n === 1 ? "" : "s"}`;
export const short = (path) => path.replace(/^\/Users\/(?!Shared(\/|$))[^/]+/, "~");
export const day = (seconds) => (seconds ? new Date(seconds * 1000).toLocaleDateString() : "");
export const parentOf = (path) => path.slice(0, path.lastIndexOf("/"));
export const nameOf = (path) => path.slice(path.lastIndexOf("/") + 1);

export function ago(seconds) {
  const days = Math.floor((Date.now() / 1000 - seconds) / 86400);
  if (days < 1) return "today";
  if (days < 2) return "yesterday";
  if (days < 61) return `${days} days ago`;
  return days < 730 ? `${Math.floor(days / 30.4)} months ago` : `${Math.floor(days / 365)} years ago`;
}

export const soft = (text, className = "soft") => el("p", { className, textContent: text });

/** A tick box with words beside it. */
export function check(label, on, onchange) {
  const box = el("input", { type: "checkbox", checked: on });
  box.onchange = () => onchange(box.checked);
  return el("label", {}, box, ` ${label}`);
}

/** Pick one of a few. `options` is [value, label] pairs. */
export function chips(options, chosen, onpick) {
  return el("div", { className: "chips" }, options.map(([value, label]) => button(label, () => value !== chosen && onpick(value), value === chosen ? "on" : "")));
}

/** Names on the left, values on the right. */
export const facts = (rows) => el("dl", {}, rows.flatMap(([name, value]) => [el("dt", { textContent: name }), el("dd", { textContent: value })]));

/** Ask before doing something. `lines` are text or nodes. Resolves true or false. */
export function ask({ title, lines, yes }) {
  return new Promise((answer) => {
    const close = (result) => {
      shade.remove();
      answer(result);
    };
    const cancel = button("Cancel", () => close(false));
    const box = el("div", { className: "ask" }, el("h2", { textContent: title }), lines.map((l) => (typeof l === "string" && l ? soft(l) : l)), el("div", { className: "actions" }, cancel, button(yes, () => close(true), "button danger")));
    box.setAttribute("role", "alertdialog");
    const shade = el("div", { className: "shade" }, box);
    shade.onkeydown = (event) => event.key === "Escape" && close(false);
    document.body.append(shade);
    cancel.focus();
  });
}
