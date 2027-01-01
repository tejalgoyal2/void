// Every app with everything it keeps around the Mac, and a way to remove all of it.
import { go, remove, render, row, state } from "./app.js";
import { ago, ask, button, chips, count, el, invoke, short, size, soft, total } from "./lib.js";

const KINDS = [["app", "The app"], ["data", "Settings and saved data"], ["temp", "Temporary files"], ["helper", "Background helpers"]];
const ORDER = {
  size: (a, b) => b.size - a.size,
  // Never opened, or not since macOS started counting, comes first.
  opened: (a, b) => (a.opened ?? 0) - (b.opened ?? 0) || b.size - a.size,
  name: (a, b) => a.name.localeCompare(b.name),
};

export function showUninstall(list, side) {
  const { apps } = state.survey;
  const { sort = "size", find = "" } = state.screen;
  const max = Math.max(1, ...apps.map((a) => a.size));
  const search = el("input", { type: "search", placeholder: "Find an app", value: find, autocomplete: "off", spellcheck: false });
  for (const name of ["autocorrect", "autocapitalize"]) search.setAttribute(name, "off");
  const rows = el("div");
  const fill = () => {
    state.screen.find = search.value;
    const wanted = search.value.trim().toLowerCase();
    const shown = apps.filter((a) => a.name.toLowerCase().includes(wanted)).sort(ORDER[sort]);
    rows.replaceChildren(...shown.map((a) => row({ name: a.name, sub: a.opened ? `opened ${ago(a.opened)}` : "no record of use", bytes: a.size, max, select: () => detail(side, a), activate: () => invoke("reveal", { path: a.path }) })));
    if (!shown.length) rows.append(soft("No app by that name.", "soft lead"));
  };
  search.oninput = fill;
  list.append(
    el("div", { className: "find" }, search, chips([["size", "Biggest"], ["opened", "Least used"], ["name", "A to Z"]], sort, (id) => {
      state.screen.sort = id;
      render();
    })),
    rows,
  );
  fill();
  side.replaceChildren(soft("Click an app to see everything it keeps on your Mac, then remove all of it."));
}

function detail(side, app) {
  const ticked = (p) => state.ticks.get(p.path) ?? p.sure;
  const act = button("", uninstall, "button danger");
  const chosen = () => app.pieces.filter(ticked);
  const withApp = () => chosen().some((p) => p.kind === "app");
  const update = () => {
    act.textContent = `${withApp() ? "Uninstall" : "Move to Trash"}, ${size(total(chosen()))}`;
    act.disabled = !chosen().length;
  };

  async function uninstall() {
    const things = chosen();
    const isOpen = await invoke("running", { path: app.path });
    const keeps = withApp() && app.pieces.some((p) => p.kind === "data" && p.sure && !ticked(p));
    const sure = await ask({
      title: withApp() ? `Uninstall ${app.name}?` : `Move ${size(total(things))} to the Trash?`,
      lines: [
        `${count(things.length, "thing")}, ${size(total(things))}. You can put it back until you empty the Trash.`,
        keeps ? "Its settings and data stay, ready if you install it again." : "",
        isOpen ? `${app.name} is open. Void will ask it to quit first.` : "",
        things.some((t) => t.admin) ? "macOS will ask for your password, because part of it belongs to the whole Mac." : "",
      ],
      yes: withApp() ? "Uninstall" : "Move to Trash",
    });
    if (!sure) return;
    act.disabled = true;
    if (isOpen) {
      act.textContent = "Waiting for it to quit…";
      if (!(await invoke("quit_app", { path: app.path }))) {
        Object.assign(state, { note: `${app.name} didn't quit, so nothing was removed. It may be asking you something.`, trashed: false });
        return render();
      }
    }
    remove("", things);
  }

  const group = ([kind, name]) => {
    const pieces = app.pieces.filter((p) => p.kind === kind);
    if (!pieces.length) return [];
    return [
      el("h3", { textContent: name }),
      ...pieces.map((p) => {
        const box = el("input", { type: "checkbox", checked: ticked(p) });
        box.onchange = () => {
          state.ticks.set(p.path, box.checked);
          update();
        };
        const warn = p.note || (p.size > 1e6 ? p.warning : "");
        return el("label", { className: "piece", title: p.path }, box, el("span", {}, short(p.path), warn ? el("em", { textContent: ` ${warn}` }) : ""), el("b", { textContent: size(p.size) }));
      }),
    ];
  };
  side.replaceChildren(
    el("h2", { textContent: app.name }),
    soft([app.version && `Version ${app.version}`, app.opened ? `opened ${ago(app.opened)}` : ""].filter(Boolean).join(", ")),
    el("div", { className: "actions" }, act, button("Look inside", () => go({ path: app.path }))),
    ...KINDS.flatMap(group),
  );
  update();
}
