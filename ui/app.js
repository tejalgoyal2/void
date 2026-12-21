// Names on disk can be anything, so text only ever goes in as text, never as HTML.
const { invoke } = window.__TAURI__.core;

const TAGS = { clear: "safe", redownload: "re-downloads", think: "careful", keep: "keep", unknown: "unknown" };
const KINDS = ["all", "videos", "photos", "audio", "zips", "installers", "documents", "other"];
const START = { drive: "", tab: "apps", path: "", kind: "all" };

const state = {
  view: "welcome", // welcome, scanning or main
  version: "",
  drives: [],
  summaries: {}, // one per scanned disk; "" is the Mac
  screen: START,
  past: [],
  future: [],
  old: false,
  everything: false,
  note: "",
};

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter((c) => c !== null && c !== ""));
  return node;
}

function button(label, onclick, className = "button") {
  return el("button", { textContent: label, onclick, className });
}

function size(bytes) {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(bytes ? 1 : 0, Math.round(bytes / 1e3))} KB`;
}

const short = (path) => path.replace(/^\/Users\/[^/]+/, "~");
const day = (seconds) => (seconds ? new Date(seconds * 1000).toLocaleDateString() : "");
const parentOf = (path) => path.slice(0, path.lastIndexOf("/"));
const driveName = (path) => state.drives.find((d) => d.path === path)?.name ?? "this Mac";
const tag = (safety) => el("span", { className: `tag ${safety}`, textContent: TAGS[safety] });
const external = () => state.screen.drive !== "";

/* Moving between screens */

function go(change) {
  state.past.push(state.screen);
  state.future = [];
  state.screen = { ...state.screen, ...change };
  state.note = "";
  render();
}

function travel(from, to) {
  if (state.view !== "main" || !from.length) return;
  to.push(state.screen);
  state.screen = from.pop();
  state.note = "";
  render();
}
const back = () => travel(state.past, state.future);
const forward = () => travel(state.future, state.past);

function up() {
  const { tab, path, drive } = state.screen;
  if (tab === "folders" && path !== drive) go({ path: parentOf(path) });
}

function openDrive(drive) {
  if (drive === state.screen.drive && state.view === "main") return;
  const screen = { drive, tab: drive ? "folders" : "apps", path: drive, kind: "all" };
  if (state.summaries[drive]) go(screen);
  else scan(screen);
}

/* Screens */

function driveButtons() {
  if (!state.drives.length) return null;
  const all = [{ path: "", name: "this Mac" }, ...state.drives];
  const on = (d) => state.view === "main" && d.path === state.screen.drive;
  return el("div", { className: "drives" }, ...all.map((d) => button(d.name, () => openDrive(d.path), on(d) ? "on" : "")));
}

function welcome() {
  state.view = "welcome";
  document.body.replaceChildren(
    el(
      "div",
      { className: "center" },
      el("h1", { className: "cursor", textContent: "VOID" }),
      el("p", { className: "soft", textContent: "See what is using your storage. Read-only: nothing gets deleted." }),
      button("scan this Mac", () => scan(START)),
      ...state.drives.map((d) => button(`scan ${d.name}`, () => openDrive(d.path))),
      el("p", { className: "soft version", textContent: state.version }),
    ),
  );
}

async function scan(screen) {
  const before = state.view;
  state.view = "scanning";
  const count = el("p", { className: "soft", textContent: "starting" });
  const title = el("h1", { className: "cursor", textContent: "SCANNING" });
  document.body.replaceChildren(el("div", { className: "center" }, title, el("p", { textContent: driveName(screen.drive) }), count));
  const timer = setInterval(async () => {
    const [files, bytes] = await invoke("progress");
    count.textContent = `${files.toLocaleString()} files, ${size(bytes)}`;
  }, 300);
  try {
    state.summaries[screen.drive] = await invoke("start_scan", { drive: screen.drive });
    if (before === "main" && state.screen.drive !== screen.drive) {
      state.past.push(state.screen);
      state.future = [];
    }
    state.screen = screen;
    state.view = "main";
    render();
  } catch (error) {
    title.textContent = "SCAN FAILED";
    count.textContent = String(error);
    count.after(button("back", () => (before === "main" ? render() : welcome())));
  } finally {
    clearInterval(timer);
  }
}

function header() {
  const { drive, tab } = state.screen;
  const s = state.summaries[drive];
  const unseen = Math.max(0, s.total - s.free - s.measured - s.system);
  const bar = el("div", { className: "bar" }, el("i"), el("i"), el("i"));
  [s.measured, s.system, unseen].forEach((bytes, i) => (bar.children[i].style.width = `${(100 * bytes) / s.total}%`));

  const stat = (label, value, hint = "") => el("span", { title: hint }, el("b", { textContent: size(value) }), ` ${label}`);

  let notice = null;
  if (!s.full_disk_access) {
    notice = el(
      "div",
      { className: "notice" },
      "Limited access. Turn on Full Disk Access for Void, then reopen it. ",
      button("open settings", () => invoke("open_access_settings")),
    );
  }

  const tabs = drive ? ["folders", "files"] : ["apps", "folders", "files", "reclaimable"];
  const arrow = (label, hint, action, stack) => {
    const b = button(label, action, "arrow");
    b.title = hint;
    b.disabled = !stack.length;
    return b;
  };

  return el(
    "header",
    {},
    el("div", { className: "top" }, el("h1", { textContent: `VOID :: ${size(s.free)} free of ${size(s.total)}` }), driveButtons()),
    bar,
    el(
      "div",
      { className: "legend" },
      stat("files and apps", s.measured),
      drive ? null : stat("macOS", s.system, "The system, its recovery copy and swap. Not something to clean."),
      stat("unreadable", unseen, "Folders macOS would not open, plus backup snapshots."),
      stat("free", s.free),
      el("span", { textContent: `${s.files.toLocaleString()} files in ${s.seconds.toFixed(0)}s` }),
      button("rescan all", () => scan(state.screen)),
      state.note ? el("span", { className: "note", textContent: state.note }) : null,
    ),
    notice,
    el(
      "nav",
      {},
      arrow("<", "Back (⌘[ or mouse back)", back, state.past),
      arrow(">", "Forward (⌘] or mouse forward)", forward, state.future),
      ...tabs.map((t) => button(t, () => t !== tab && go({ tab: t, path: drive }), t === tab ? "on" : "")),
    ),
  );
}

function render() {
  if (state.view !== "main") return;
  const list = el("div", { className: "list" });
  const side = el("aside", {}, el("p", { className: "soft", textContent: "Select an item to see what it is." }));
  const keys = "↑↓ select    enter open    ← back    ⌘↑ up a folder    ⌘R rescan";
  document.body.replaceChildren(header(), el("main", {}, list, side), el("footer", { textContent: keys }));
  // A view that finishes late writes into a list that's no longer on screen.
  ({ apps: showApps, folders: showFolders, files: showFiles, reclaimable: showWins })[state.screen.tab](list, side);
}

/* Lists */

function highlight(row) {
  for (const other of row.parentElement.querySelectorAll(".row.on")) other.classList.remove("on");
  row.classList.add("on");
}

/** `select` shows the card; `open`, if there is one, goes inside. */
function row({ name, sub = "", bytes, max, select, open }) {
  const meter = el("div", { className: "meter" });
  meter.style.width = `${max ? (100 * bytes) / max : 0}%`;
  const node = el(
    "button",
    { className: "row" },
    el("div", { className: "name", textContent: name }),
    el("div", { className: "size", textContent: size(bytes) }),
    el("div", { className: "sub" }, ...[].concat(sub)),
    meter,
  );
  node.select = () => {
    highlight(node);
    select();
  };
  node.open = open;
  node.onclick = () => (open ? open() : node.select());
  return node;
}

/** The plain name first, the name on disk second. */
function label(item) {
  const raw = `${item.name}/`;
  const t = item.title;
  if (!t || t === item.name) return [raw, ""];
  if (t === "Unrecognised") return [raw, "not recognised"];
  if (t.startsWith("Part of: ")) return [raw, t.replace("Part of: ", "part of ")];
  return [t, raw];
}

async function showApps(list, side) {
  const groups = await invoke("groups");
  const max = groups[0]?.size;
  for (const g of groups.filter((g) => g.size >= 1e7)) {
    const places = g.parts.length === 1 ? "1 place" : `${g.parts.length} places`;
    const select = () => {
      const parts = () => {
        side.dataset.path = "";
        side.replaceChildren(
          el("h2", { textContent: g.name }),
          el("p", { className: "soft", textContent: `${size(g.size)} in ${places}` }),
          el("div", { className: "actions" }, button("rescan", () => rescan(g.parts.map((p) => p.path)))),
          ...g.parts.map((p) => row({ name: short(p.path), bytes: p.size, max: g.parts[0].size, select: () => card(side, p.path, true, parts) })),
        );
      };
      parts();
    };
    list.append(row({ name: g.name, sub: places, bytes: g.size, max, select }));
  }
}

async function showFolders(list, side) {
  const { drive, path } = state.screen;
  const folder = await invoke("folder", { drive, path });
  if (!list.isConnected) return;
  // It was deleted or renamed since we looked.
  if (!folder) {
    state.screen = { ...state.screen, path: drive };
    return path === drive ? undefined : render();
  }

  const parts = folder.path.slice(drive.length).split("/").filter(Boolean);
  const crumbs = [drive ? driveName(drive) : "/", ...parts].map((name, i) => {
    const to = drive + parts.slice(0, i).map((p) => `/${p}`).join("");
    return el("span", {}, i > 1 ? "/ " : "", button(name, () => to !== path && go({ path: to }), "crumb"));
  });
  const again = button(path === drive ? "rescan all" : "rescan this folder", rescanHere);
  list.append(el("div", { className: "crumbs" }, ...crumbs, el("span", { className: "right" }, again)));

  const max = folder.items[0]?.size;
  for (const item of folder.items) {
    const select = () => card(side, item.path, item.is_dir);
    if (!item.is_dir) {
      list.append(row({ name: item.name, sub: "file", bytes: item.size, max, select }));
      continue;
    }
    const [name, second] = label(item);
    const words = item.locked ? "no access" : second;
    const sub = drive ? words || "folder" : [tag(item.safety), words ? `  ${words}` : ""];
    list.append(row({ name, sub, bytes: item.size, max, select, open: () => go({ path: item.path }) }));
  }
  if (folder.hidden_count) {
    list.append(el("p", { className: "soft crumbs", textContent: `+ ${folder.hidden_count} smaller files, ${size(folder.hidden_size)}` }));
  }
  // Say what the folder you're in is, without needing a click.
  if (path !== drive) card(side, path, true);
}

async function showFiles(list, side) {
  const { drive, kind } = state.screen;
  list.append(el("p", { className: "soft crumbs cursor", textContent: "sorting" }));
  const found = await invoke("files", { drive, kind, old: state.old, everything: state.everything });
  if (!list.isConnected) return;

  const chips = KINDS.filter((k) => k === "all" || k === kind || found.totals[k]).map((k) =>
    button(`${k} ${size(found.totals[k] ?? 0)}`, () => k !== kind && go({ kind: k }), k === kind ? "on" : ""),
  );
  const toggle = (name, key) =>
    button(`${state[key] ? "[x]" : "[ ]"} ${name}`, () => {
      state[key] = !state[key];
      render();
    }, "toggle");

  const shown = found.count > found.items.length ? `, biggest ${found.items.length} shown` : "";
  list.replaceChildren(
    el("div", { className: "chips" }, ...chips),
    el("div", { className: "crumbs" }, toggle("not changed in a year", "old"), toggle("include app and system files", "everything")),
    el("p", { className: "soft crumbs", textContent: `${found.count.toLocaleString()} files over 1 MB, ${size(found.size)}${shown}` }),
  );
  for (const f of found.items) {
    const where = short(parentOf(f.path).slice(drive.length)) || "top of the drive";
    list.append(
      row({
        name: f.name,
        sub: `${day(f.changed)}  ${where}`,
        bytes: f.size,
        max: found.items[0].size,
        select: () => card(side, f.path, f.bundle),
      }),
    );
  }
}

async function showWins(list, side) {
  const wins = await invoke("easy_wins");
  const total = wins.reduce((sum, w) => sum + w.size, 0);
  list.append(el("p", { className: "crumbs", textContent: `${size(total)} can be rebuilt or downloaded again if removed.` }));
  for (const w of wins) {
    list.append(row({ name: w.title, sub: [tag(w.safety), `  ${short(w.path)}`], bytes: w.size, max: wins[0].size, select: () => card(side, w.path, true) }));
  }
}

/* The side panel: what is this, in one look. The rest is folded away. */

async function card(side, path, isDir, goBack) {
  const { drive, tab } = state.screen;
  // If you click something else while this loads, the older answer is dropped.
  side.dataset.path = path;
  side.replaceChildren(el("p", { className: "soft cursor", textContent: "reading" }));
  const d = await invoke("details", { drive, path });
  if (side.dataset.path !== path) return;

  const name = path.slice(path.lastIndexOf("/") + 1);
  const known = !["unknown", "external"].includes(d.info.source);
  const title = !isDir || ["Unrecognised"].includes(d.info.title) ? name : d.info.title;
  const kinds = d.sampled ? "" : d.kinds.slice(0, 3).map(([ext, n]) => `${ext} ${size(n)}`).join(", ");
  // For a mystery folder, what's inside is the best clue, so it isn't folded away.
  const mystery = isDir && ["unknown", "guess", "external"].includes(d.info.source);

  const fact = (heading, text) => (text ? [el("h3", { textContent: heading }), el("p", { textContent: text })] : []);
  const running = el("p", { textContent: "checking" });
  const more = el(
    "details",
    {},
    el("summary", { textContent: "more" }),
    ...(known ? fact("if you delete it", `${d.info.if_delete} ${d.info.get_back ? `To get it back: ${d.info.get_back}` : ""}`) : []),
    ...fact("inside", isDir && !mystery ? kinds : ""),
    ...fact("last changed", day(d.newest)),
    el("h3", { textContent: "open right now by" }),
    running,
  );
  let asked = false;
  more.ontoggle = async () => {
    if (asked || !more.open) return;
    asked = true;
    const names = await invoke("in_use", { path });
    running.textContent = names.length > 15 ? `${names.length} programs. This is a busy folder.` : names.join(", ") || "Nothing.";
  };

  const here = tab === "folders" && path === state.screen.path;
  side.replaceChildren(
    goBack ? button("< back", goBack, "crumb") : "",
    el("h2", { textContent: title }),
    el("p", { className: "soft", textContent: short(path) }),
    el("p", {}, el("b", { textContent: `${size(d.size)}  ` }), drive ? "" : tag(d.info.safety)),
    d.info.source === "external" ? "" : el("p", { className: "what", textContent: d.info.what }),
    ...(mystery ? fact("inside", kinds) : []),
    el(
      "div",
      { className: "actions" },
      isDir && !here ? button("open", () => go({ tab: "folders", path })) : null,
      !isDir && tab !== "folders" ? button("go to folder", () => go({ tab: "folders", path: parentOf(path) })) : null,
      button("show in Finder", () => invoke("reveal", { path })),
      isDir && !here ? button("rescan", () => rescan([path])) : null,
      button("copy path", () => navigator.clipboard.writeText(path)),
    ),
    more,
  );
}

/* Rescan just a part */

let rescanning = false;

async function rescan(paths) {
  if (rescanning) return;
  rescanning = true;
  const { drive } = state.screen;
  const note = document.querySelector(".legend");
  note?.append(el("span", { className: "note cursor", textContent: "rescanning" }));
  try {
    let before = 0;
    let after = 0;
    for (const path of paths) {
      const r = await invoke("rescan", { drive, path });
      before += r.before;
      after += r.after;
      if (r.gone && state.screen.path === path) state.screen = { ...state.screen, path: parentOf(path) };
    }
    state.summaries[drive] = await invoke("summary", { drive });
    state.note = before === after ? `rescanned: still ${size(after)}` : `rescanned: ${size(before)} is now ${size(after)}`;
  } catch (error) {
    state.note = `rescan failed: ${error}`;
  } finally {
    rescanning = false;
  }
  render();
}

function rescanHere() {
  const { drive, tab, path } = state.screen;
  if (tab === "folders" && path !== drive) rescan([path]);
  else scan(state.screen);
}

/* Keyboard and mouse */

function move(step) {
  const rows = [...document.querySelectorAll(".list .row")];
  if (!rows.length) return;
  const at = rows.findIndex((r) => r.classList.contains("on"));
  const next = rows[Math.max(0, Math.min(rows.length - 1, at + step))];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
  next.select();
}

addEventListener("keydown", (event) => {
  if (state.view !== "main") return;
  const { key, metaKey } = event;
  const selected = document.querySelector(".list .row.on");
  const onButton = document.activeElement?.tagName === "BUTTON" || document.activeElement?.tagName === "SUMMARY";
  let action;
  if (metaKey) {
    const tabs = [...document.querySelectorAll("nav button:not(.arrow)")];
    action = { "[": back, ArrowLeft: back, "]": forward, ArrowRight: forward, ArrowUp: up, r: rescanHere }[key] ?? tabs[key - 1]?.onclick;
  } else if (key === "ArrowDown") action = () => move(1);
  else if (key === "ArrowUp") action = () => move(-1);
  else if (key === "ArrowLeft" || key === "Backspace") action = back;
  else if (key === "ArrowRight") action = selected?.open;
  else if (key === "Enter" && (!onButton || document.activeElement.classList.contains("row"))) action = selected?.open ?? selected?.select;
  if (!action) return;
  event.preventDefault();
  action();
});

// Side buttons on a mouse.
for (const type of ["mousedown", "mouseup"]) {
  addEventListener(type, (event) => {
    if (event.button !== 3 && event.button !== 4) return;
    event.preventDefault();
    if (type === "mouseup") (event.button === 3 ? back : forward)();
  });
}

/* Drives coming and going */

async function watchDrives() {
  const drives = await invoke("drives");
  const names = (list) => list.map((d) => d.path).join("\n");
  if (names(drives) === names(state.drives)) return;
  state.drives = drives;
  const here = (path) => !path || drives.some((d) => d.path === path);
  for (const path of Object.keys(state.summaries)) if (!here(path)) delete state.summaries[path];
  state.past = state.past.filter((s) => here(s.drive));
  state.future = state.future.filter((s) => here(s.drive));
  if (state.view === "welcome") welcome();
  if (state.view !== "main") return;
  if (!here(state.screen.drive)) {
    if (!state.summaries[""]) return welcome();
    state.screen = START;
  }
  render();
}

window.__TAURI__.app.getVersion().then(async (v) => {
  state.version = `v${v}`;
  welcome();
  await watchDrives();
  setInterval(watchDrives, 3000);
});
