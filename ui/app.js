// Names on disk can be anything, so text only ever goes in as text, never as HTML.
const { invoke } = window.__TAURI__.core;

const TAGS = {
  clear: "Safe to clear",
  redownload: "Safe, but re-downloads",
  think: "Think first",
  keep: "Leave it",
  unknown: "Not sure",
};

const state = { summary: null, tab: "apps", path: "" };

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
  const go = el("button", { textContent: "Look at my Mac" });
  go.onclick = scan;
  document.body.replaceChildren(
    el(
      "div",
      { className: "center" },
      el("h1", { textContent: "What's eating your storage?" }),
      el("p", { className: "soft", textContent: "I'll look around and explain what I find. I can't delete anything." }),
      go,
    ),
  );
}

async function scan() {
  const count = el("p", { className: "soft", textContent: "Starting…" });
  document.body.replaceChildren(el("div", { className: "center" }, el("h1", { textContent: "Looking around…" }), count));
  const timer = setInterval(async () => {
    const [files, bytes] = await invoke("progress");
    count.textContent = `${files.toLocaleString()} files, ${size(bytes)} so far`;
  }, 300);
  try {
    state.summary = await invoke("start_scan");
    render();
  } catch (error) {
    count.textContent = `Something broke: ${error}`;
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
  system.title = "The system itself, its recovery copy and swap. Not yours to clean.";
  const hidden = stat("I couldn't see", unseen);
  hidden.title = "Folders macOS wouldn't let me open, plus backup snapshots.";

  let notice = null;
  if (!s.full_disk_access) {
    const open = el("button", { textContent: "Open the setting" });
    open.onclick = () => invoke("open_access_settings");
    notice = el("div", { className: "notice" }, "I can't see everything yet. Give me Full Disk Access and reopen me, and I'll see much more. ", open);
  }

  const again = el("button", { className: "button", textContent: "Scan again" });
  again.onclick = scan;

  const tabs = [["apps", "By app"], ["folders", "All folders"], ["wins", "Easy wins"]].map(([id, label]) => {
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
    el("h1", { textContent: `${size(s.free)} free of ${size(s.total)}` }),
    bar,
    el("div", { className: "legend" }, stat("your stuff and apps", s.measured), system, hidden, stat("free", s.free), again),
    notice,
    el("nav", {}, ...tabs),
  );
}

async function render() {
  const list = el("div", { className: "list" });
  const side = el("aside", {}, el("p", { className: "soft", textContent: "Click anything to find out what it is." }));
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
        side.replaceChildren(
          el("h2", { textContent: g.name }),
          el("p", { className: "soft", textContent: `${size(g.size)} in ${places}. Click one to see what it is.` }),
          ...g.parts.map((p) => row(short(p.path), "", p.size, g.parts[0].size, () => card(side, p.path))),
        );
      }),
    );
  }
}

const short = (path) => path.replace(/^\/Users\/[^/]+/, "~");

async function showFolders(list, side) {
  const folder = await invoke("folder", { path: state.path });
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
  const crumbs = ["This Mac", ...parts].map((name, i) => {
    const button = el("button", { textContent: name });
    button.onclick = () => go(parts.slice(0, i).map((p) => `/${p}`).join(""));
    return el("span", {}, i ? "› " : "", button);
  });
  list.append(el("div", { className: "crumbs" }, ...crumbs));

  const max = folder.items[0]?.size;
  for (const item of folder.items) {
    const sub = item.is_dir
      ? [tag(item.safety), ` · ${item.locked ? "macOS won't let me look inside" : item.title}`]
      : "File";
    const name = item.is_dir ? `📁 ${item.name}` : item.name;
    // Folders open; files just get a card.
    list.append(row(name, sub, item.size, max, () => (item.is_dir ? go(item.path) : card(side, item.path))));
  }
  if (folder.hidden_count) {
    list.append(el("p", { className: "soft crumbs", textContent: `Plus ${folder.hidden_count} smaller files, ${size(folder.hidden_size)} in total.` }));
  }
}

async function showWins(list, side) {
  const wins = await invoke("easy_wins");
  const total = wins.reduce((sum, w) => sum + w.size, 0);
  list.append(el("p", { className: "crumbs", textContent: `About ${size(total)} that can come back if you remove it.` }));
  for (const w of wins) {
    list.append(row(w.title, [tag(w.safety), ` · ${short(w.path)}`], w.size, wins[0].size, () => card(side, w.path)));
  }
}

async function card(side, path) {
  // If you click something else while this loads, the older answer is dropped.
  side.dataset.path = path;
  const d = await invoke("details", { path });
  if (side.dataset.path !== path) return;

  const how = {
    known: "I know this one.",
    app: "Matched to an app by its name.",
    inside: "Based on the folder around it.",
    guess: "Best guess from where it lives.",
    unknown: "I don't know this one.",
  }[d.info.source];

  const section = (title, text) => (text ? [el("h3", { textContent: title }), el("p", { textContent: text })] : []);
  const inUse = el("p", { textContent: "Checking…" });
  const show = el("button", { className: "button", textContent: "Show in Finder" });
  show.onclick = () => invoke("reveal", { path });
  const copy = el("button", { className: "button", textContent: "Copy path" });
  copy.onclick = () => navigator.clipboard.writeText(path);

  side.replaceChildren(
    el("h2", { textContent: d.info.title }),
    el("p", { className: "soft", textContent: short(path) }),
    el("p", {}, el("b", { textContent: `${size(d.size)} · ` }), tag(d.info.safety)),
    ...section("What it is", d.info.what),
    ...section("If you delete it", d.info.if_delete),
    ...section("Getting it back", d.info.get_back),
    ...section("Mostly made of", d.kinds.map(([ext, n]) => `${ext} (${size(n)})`).join(", ")),
    ...section("Last changed", d.newest ? new Date(d.newest * 1000).toLocaleDateString() : ""),
    el("h3", { textContent: "Open right now by" }),
    inUse,
    el("h3", { textContent: "How sure am I?" }),
    el("p", { textContent: how }),
    el("div", { className: "actions" }, show, copy),
  );

  const names = await invoke("in_use", { path });
  inUse.textContent = names.length ? names.join(", ") : "Nothing I can see.";
}

welcome();
