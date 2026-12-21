// Names on disk can be anything, so text only ever goes in as text, never as HTML.
const { invoke } = window.__TAURI__.core;

const TAGS = {
  clear: "safe",
  redownload: "re-downloads",
  think: "careful",
  keep: "keep",
  unknown: "unknown",
};

const state = { summary: null, tab: "apps", path: "", version: "" };

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter((c) => c !== null && c !== ""));
  return node;
}

function size(bytes) {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(bytes ? 1 : 0, Math.round(bytes / 1e3))} KB`;
}

const tag = (safety) => el("span", { className: `tag ${safety}`, textContent: TAGS[safety] });

function row(name, sub, bytes, max, onClick) {
  const button = el(
    "button",
    { className: "row" },
    el("div", { className: "name", textContent: name }),
    el("div", { className: "size", textContent: size(bytes) }),
    el("div", { className: "sub" }, ...[].concat(sub)),
    el("div", { className: "meter" }),
  );
  button.lastChild.style.width = `${max ? (100 * bytes) / max : 0}%`;
  button.onclick = () => {
    document.querySelector(".row.on")?.classList.remove("on");
    button.classList.add("on");
    onClick();
  };
  return button;
}

function welcome() {
  const go = el("button", { className: "button", textContent: "scan" });
  go.onclick = scan;
  document.body.replaceChildren(
    el(
      "div",
      { className: "center" },
      el("h1", { className: "cursor", textContent: "VOID" }),
      el("p", { className: "soft", textContent: "See what is using your storage. Read-only: nothing gets deleted." }),
      go,
      el("p", { className: "soft", textContent: state.version }),
    ),
  );
}

async function scan() {
  const count = el("p", { className: "soft", textContent: "starting" });
  document.body.replaceChildren(el("div", { className: "center" }, el("h1", { className: "cursor", textContent: "SCANNING" }), count));
  const timer = setInterval(async () => {
    const [files, bytes] = await invoke("progress");
    count.textContent = `${files.toLocaleString()} files · ${size(bytes)}`;
  }, 300);
  try {
    state.summary = await invoke("start_scan");
    render();
  } catch (error) {
    count.textContent = `Scan failed: ${error}`;
  } finally {
    clearInterval(timer);
  }
}

function header() {
  const s = state.summary;
  const used = s.total - s.free;
  const unseen = Math.max(0, used - s.measured - s.system);
  const bar = el("div", { className: "bar" }, el("i"), el("i"), el("i"));
  [s.measured, s.system, unseen].forEach((bytes, i) => (bar.children[i].style.width = `${(100 * bytes) / s.total}%`));

  const stat = (label, value) => el("span", {}, el("b", { textContent: size(value) }), ` ${label}`);
  const system = stat("macOS", s.system);
  system.title = "The system, its recovery copy and swap. Not something to clean.";
  const hidden = stat("unreadable", unseen);
  hidden.title = "Folders macOS would not open, plus backup snapshots.";

  let notice = null;
  if (!s.full_disk_access) {
    const open = el("button", { className: "button", textContent: "open settings" });
    open.onclick = () => invoke("open_access_settings");
    notice = el("div", { className: "notice" }, "Limited access. Turn on Full Disk Access for Void, then reopen it. ", open);
  }

  const again = el("button", { className: "button", textContent: "rescan" });
  const took = el("span", { textContent: `${s.files.toLocaleString()} files in ${s.seconds.toFixed(0)}s` });
  again.onclick = scan;

  const tabs = [["apps", "apps"], ["folders", "folders"], ["wins", "reclaimable"]].map(([id, label]) => {
    const button = el("button", { textContent: label, className: state.tab === id ? "on" : "" });
    button.onclick = () => {
      state.tab = id;
      render();
    };
    return button;
  });

  return el(
    "header",
    {},
    el("h1", { textContent: `VOID :: ${size(s.free)} free of ${size(s.total)}` }),
    bar,
    el("div", { className: "legend" }, stat("files and apps", s.measured), system, hidden, stat("free", s.free), took, again),
    notice,
    el("nav", {}, ...tabs),
  );
}

async function render() {
  const list = el("div", { className: "list" });
  const side = el("aside", {}, el("p", { className: "soft", textContent: "Select an item to see what it is." }));
  document.body.replaceChildren(header(), el("main", {}, list, side));
  const views = { apps: showApps, folders: showFolders, wins: showWins };
  await views[state.tab](list, side);
}

async function showApps(list, side) {
  const groups = await invoke("groups");
  const max = groups[0]?.size;
  for (const g of groups.filter((g) => g.size >= 1e7)) {
    const places = g.parts.length === 1 ? "1 place" : `${g.parts.length} places`;
    list.append(
      row(g.name, places, g.size, max, () => {
        side.dataset.path = "";
        side.replaceChildren(
          el("h2", { textContent: g.name }),
          el("p", { className: "soft", textContent: `${size(g.size)} in ${places}` }),
          ...g.parts.map((p) => row(short(p.path), "", p.size, g.parts[0].size, () => card(side, p.path))),
        );
      }),
    );
  }
}

const short = (path) => path.replace(/^\/Users\/[^/]+/, "~");

let latest = 0;

async function showFolders(list, side) {
  const turn = ++latest;
  const folder = await invoke("folder", { path: state.path });
  // A newer click already took over.
  if (turn !== latest) return;
  if (!folder) {
    state.path = "";
    return showFolders(list, side);
  }
  const go = (path) => {
    state.path = path;
    list.replaceChildren();
    list.scrollTop = 0;
    showFolders(list, side);
    if (path) card(side, path);
  };

  const parts = folder.path.split("/").filter(Boolean);
  const crumbs = ["/", ...parts].map((name, i) => {
    const button = el("button", { textContent: name });
    button.onclick = () => go(parts.slice(0, i).map((p) => `/${p}`).join(""));
    return el("span", {}, i > 1 ? "/ " : "", button);
  });
  list.append(el("div", { className: "crumbs" }, ...crumbs));

  const max = folder.items[0]?.size;
  for (const item of folder.items) {
    const sub = item.is_dir
      ? [tag(item.safety), ` · ${item.locked ? "no access" : item.title}`]
      : "file";
    const name = item.is_dir ? `${item.name}/` : item.name;
    // Folders open; files just get a card.
    list.append(row(name, sub, item.size, max, () => (item.is_dir ? go(item.path) : card(side, item.path))));
  }
  if (folder.hidden_count) {
    list.append(el("p", { className: "soft crumbs", textContent: `+ ${folder.hidden_count} smaller files, ${size(folder.hidden_size)}` }));
  }
}

async function showWins(list, side) {
  const wins = await invoke("easy_wins");
  const total = wins.reduce((sum, w) => sum + w.size, 0);
  list.append(el("p", { className: "crumbs", textContent: `${size(total)} can be rebuilt or downloaded again if removed.` }));
  for (const w of wins) {
    list.append(row(w.title, [tag(w.safety), ` · ${short(w.path)}`], w.size, wins[0].size, () => card(side, w.path)));
  }
}

async function card(side, path) {
  // If you click something else while this loads, the older answer is dropped.
  side.dataset.path = path;
  side.replaceChildren(el("p", { className: "soft cursor", textContent: "reading" }));
  const d = await invoke("details", { path });
  if (side.dataset.path !== path) return;

  const how = {
    known: "Known folder.",
    app: "Matched to an app by name.",
    inside: "Taken from the parent folder.",
    guess: "Guess based on its location.",
    unknown: "Not identified.",
  }[d.info.source];

  const section = (title, text) => (text ? [el("h3", { textContent: title }), el("p", { textContent: text })] : []);
  const inUse = el("p", { textContent: "checking" });
  const show = el("button", { className: "button", textContent: "show in Finder" });
  show.onclick = () => invoke("reveal", { path });
  const copy = el("button", { className: "button", textContent: "copy path" });
  copy.onclick = () => navigator.clipboard.writeText(path);

  side.replaceChildren(
    el("h2", { textContent: d.info.title }),
    el("p", { className: "soft", textContent: short(path) }),
    el("p", {}, el("b", { textContent: `${size(d.size)} · ` }), tag(d.info.safety)),
    ...section("what it is", d.info.what),
    ...section("if deleted", d.info.if_delete),
    ...section("to get it back", d.info.get_back),
    ...section("contents", d.sampled ? "Too many files to summarise. Open it to look inside." : d.kinds.map(([ext, n]) => `${ext} (${size(n)})`).join(", ")),
    ...section("last changed", d.newest ? new Date(d.newest * 1000).toLocaleDateString() : ""),
    el("h3", { textContent: "in use by" }),
    inUse,
    el("h3", { textContent: "match" }),
    el("p", { textContent: how }),
    el("div", { className: "actions" }, show, copy),
  );

  const names = await invoke("in_use", { path });
  inUse.textContent =
    names.length > 15 ? `${names.length} programs. This is a busy folder.` : names.join(", ") || "Nothing detected.";
}

window.__TAURI__.app.getVersion().then((v) => {
  state.version = `v${v}`;
  welcome();
});
