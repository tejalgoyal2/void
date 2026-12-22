// Names on disk can be anything, so text only ever goes in as text, never as HTML.
const { invoke } = window.__TAURI__.core;

// The one question that matters about anything: can I remove it?
const VERDICT = {
  clear: ["safe to clear", "It comes back by itself."],
  redownload: ["re-downloads", "You'd have to download or install it again."],
  think: ["check first", "It may hold your own files or settings."],
  keep: ["leave it", "Your Mac or your apps need it."],
  unknown: ["not sure", "Void doesn't recognise it. Look inside before touching it."],
};

const SLICES = {
  apps: ["Apps and tools", "Each app with everything it keeps", "Your apps and developer tools, each added up with its data and caches."],
  data: ["Caches and other data", "Leftovers, caches and oddly named folders", "Space used by software that doesn't belong to one installed app. This is where the mystery folders are."],
  yours: ["Your files", "Desktop, documents, downloads, photos, music", "Things you made or saved. Only you know what can go."],
  macos: ["macOS", "The system itself", "macOS, its recovery copy and swap. There is nothing for you to clean here."],
  hidden: ["Hidden from Void", "Places macOS won't let Void look", "Folders Void isn't allowed to open, plus backup snapshots. Allowing Full Disk Access shows more of it."],
};

const KINDS = ["all", "videos", "photos", "audio", "zips", "installers", "documents", "other"];
const START = { drive: "", page: "overview", path: "", kind: "all", app: "" };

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
  trashed: false, // shows "Open Trash" beside the note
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

const short = (path) => path.replace(/^\/Users\/(?!Shared(\/|$))[^/]+/, "~");
const day = (seconds) => (seconds ? new Date(seconds * 1000).toLocaleDateString() : "");
const parentOf = (path) => path.slice(0, path.lastIndexOf("/"));
const nameOf = (path) => path.slice(path.lastIndexOf("/") + 1);
const driveName = (path) => state.drives.find((d) => d.path === path)?.name ?? "This Mac";

/* Moving between screens */

function clearNote() {
  state.note = "";
  state.trashed = false;
}

function go(change) {
  state.past.push(state.screen);
  state.future = [];
  state.screen = { ...state.screen, ...change };
  clearNote();
  render();
}

function travel(from, to) {
  if (state.view !== "main" || !from.length) return;
  to.push(state.screen);
  state.screen = from.pop();
  clearNote();
  render();
}
const back = () => travel(state.past, state.future);
const forward = () => travel(state.future, state.past);

const openFolder = (path) => go({ page: "folders", path });

function up() {
  const { page, path, drive } = state.screen;
  if (page === "folders" && path !== drive) openFolder(parentOf(path));
}

/** A place in the sidebar. Scans the disk first if it hasn't been. */
function visit(drive, page) {
  const screen = { ...START, drive, page, path: drive };
  if (!state.summaries[drive]) return scan(screen);
  const now = state.screen;
  if (now.drive === drive && now.page === page && now.path === drive) return;
  go(screen);
}

/* Start and scanning */

function welcome() {
  state.view = "welcome";
  document.body.replaceChildren(
    el(
      "div",
      { className: "center" },
      el("h1", { textContent: "VOID" }),
      el("p", { textContent: "See what's filling your Mac, what each thing is, and what's safe to remove." }),
      button("Scan this Mac", () => scan(START), "button main-button"),
      ...state.drives.map((d) => button(`Scan ${d.name}`, () => scan({ ...START, drive: d.path, path: d.path, page: "folders" }))),
      el("p", { className: "soft", textContent: "Nothing goes anywhere unless you say so, and then only to the Trash." }),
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
    if (before === "main" && JSON.stringify(state.screen) !== JSON.stringify(screen)) {
      state.past.push(state.screen);
      state.future = [];
    }
    state.screen = screen;
    state.view = "main";
    clearNote();
    render();
  } catch (error) {
    title.textContent = "SCAN FAILED";
    title.className = "";
    count.textContent = String(error);
    count.after(button("Back", () => (before === "main" ? ((state.view = "main"), render()) : welcome())));
  } finally {
    clearInterval(timer);
  }
}

/* The frame: places on the left, where you are on top */

function sidebar() {
  const { drive, page } = state.screen;
  const current = { app: "apps", yours: "overview", others: "overview" }[page] ?? page;
  const place = (d, id, label) => button(label, () => visit(d, id), d === drive && id === current ? "place on" : "place");
  return el(
    "nav",
    {},
    el("p", { className: "brand", textContent: "VOID" }),
    el("p", { className: "group", textContent: "This Mac" }),
    place("", "overview", "Overview"),
    place("", "apps", "Apps"),
    place("", "files", "Biggest files"),
    place("", "free", "Free up space"),
    place("", "folders", "All folders"),
    ...state.drives.flatMap((d) => [
      el("p", { className: "group", textContent: d.name }),
      place(d.path, "folders", "All folders"),
      place(d.path, "files", "Biggest files"),
    ]),
  );
}

function title() {
  const { drive, page, path, app } = state.screen;
  if (page !== "folders") {
    const names = { overview: "Overview", apps: "Apps", app, files: "Biggest files", free: "Free up space", yours: SLICES.yours[0], others: SLICES.data[0] };
    return el("h1", { textContent: names[page] });
  }
  const parts = path.slice(drive.length).split("/").filter(Boolean);
  const root = drive ? driveName(drive) : "This Mac";
  const crumbs = [root, ...parts].map((name, i) => {
    const to = drive + parts.slice(0, i).map((p) => `/${p}`).join("");
    return el("span", {}, i ? "› " : "", button(name, () => to !== path && openFolder(to), "crumb"));
  });
  return el("h1", { className: "crumbs" }, ...crumbs);
}

function toolbar() {
  const arrow = (label, hint, action, stack) => {
    const b = button(label, action, "arrow");
    b.title = hint;
    b.disabled = !stack.length;
    return b;
  };
  return el(
    "header",
    {},
    arrow("‹", "Back (⌘[ or mouse back)", back, state.past),
    arrow("›", "Forward (⌘] or mouse forward)", forward, state.future),
    title(),
    el("span", { className: "note" }),
    button("Rescan", rescanHere),
  );
}

function render() {
  if (state.view !== "main") return;
  asking = false;
  const list = el("div", { className: "list" });
  const side = el("aside", {}, el("p", { className: "soft", textContent: "Click anything to see what it is. Double-click to look inside." }));
  const status = state.note
    ? el("div", { className: "status" }, el("span", { textContent: state.note }), state.trashed ? button("Open Trash", () => invoke("open_trash")) : "")
    : "";
  document.body.replaceChildren(sidebar(), el("div", { className: "page" }, toolbar(), status, el("main", {}, list, side)));
  const pages = { overview: showOverview, apps: showApps, app: showApp, files: showFiles, free: showFree, yours: showYours, others: showOthers, folders: showFolders };
  // A page that finishes late writes into a list that's no longer on screen.
  pages[state.screen.page](list, side);
}

/* Rows: one click says what it is, two go inside */

function highlight(row) {
  for (const other of document.querySelectorAll(".list .row.on")) other.classList.remove("on");
  row.classList.add("on");
}

function row({ name, sub = "", safety, bytes, max, select, open, activate, swatch, path }) {
  const meter = el("div", { className: "meter" });
  meter.style.width = `${max ? (100 * bytes) / max : 0}%`;
  // "Check first" is the normal case, so only the answers that stand out get a badge.
  const badge = safety && safety !== "think" ? el("span", { className: `badge ${safety}`, textContent: VERDICT[safety][0] }) : el("span");
  const chevron = el("span", { className: "chevron", textContent: open ? "›" : "" });
  const node = el(
    "button",
    { className: "row" },
    el("i", { className: swatch ? `swatch ${swatch}` : "" }),
    el("div", { className: "text" }, el("div", { className: "name", textContent: name }), el("div", { className: "sub", textContent: sub })),
    badge,
    el("div", { className: "size", textContent: size(bytes) }),
    chevron,
    meter,
  );
  node.select = () => {
    highlight(node);
    select();
  };
  node.open = open;
  node.path = path;
  node.onclick = (event) => (open && event.target === chevron ? open() : node.select());
  node.ondblclick = () => (open ?? activate)?.();
  return node;
}

const empty = (text) => el("p", { className: "soft lead", textContent: text });

/** A folder: its plain name first, and what it's called on disk under it. */
function folderRow(item, max, side) {
  const raw = item.name;
  const t = item.title;
  const plain = t && t !== raw && t !== "Unrecognised" && !t.startsWith("Part of: ");
  const external = item.path.startsWith("/Volumes/");
  let second = plain ? raw : "";
  if (t?.startsWith("Part of: ")) second = t.replace("Part of: ", "part of ");
  if (item.locked) second = "no access";
  return row({
    name: plain ? t : raw,
    sub: second || "folder",
    safety: external ? undefined : item.safety,
    bytes: item.size,
    max,
    path: item.path,
    select: () => card(side, item.path, true),
    open: () => openFolder(item.path),
  });
}

/* Pages */

async function showOverview(list, side) {
  const summary = state.summaries[""];
  const data = await invoke("overview");
  if (!list.isConnected) return;

  const bar = el("div", { className: "bar" });
  for (const s of data.slices) {
    const part = el("i", { className: s.id, title: `${SLICES[s.id][0]}: ${size(s.size)}` });
    part.style.width = `${(100 * s.size) / summary.total}%`;
    bar.append(part);
  }

  const free = el(
    "div",
    { className: "callout" },
    el("div", {}, el("b", { textContent: `${size(data.can_free)} can be cleared safely` }), el("p", { textContent: "Caches and build leftovers that come back by themselves." })),
    button("Show me", () => go({ page: "free" }), "button main-button"),
  );

  const opens = { apps: "apps", data: "others", yours: "yours" };
  const max = Math.max(...data.slices.map((s) => s.size));
  const rows = data.slices.map((s) => {
    const [name, sub, about] = SLICES[s.id];
    return row({
      name,
      sub,
      swatch: s.id,
      bytes: s.size,
      max,
      open: opens[s.id] ? () => go({ page: opens[s.id] }) : undefined,
      select: () => {
        side.dataset.path = "";
        side.replaceChildren(
          el("h2", { textContent: name }),
          el("p", { className: "big", textContent: size(s.size) }),
          el("p", { className: "what", textContent: about }),
          el(
            "div",
            { className: "actions" },
            opens[s.id] ? button("Open", () => go({ page: opens[s.id] })) : null,
            s.id === "hidden" && !summary.full_disk_access ? button("Allow access", () => invoke("open_access_settings")) : null,
          ),
          s.id === "hidden" && !summary.full_disk_access ? el("p", { className: "soft", textContent: "Turn on Void in the list that opens, then quit and reopen it." }) : "",
        );
      },
    });
  });

  list.append(
    el("h2", { className: "headline", textContent: `${size(summary.free)} free of ${size(summary.total)}` }),
    bar,
    data.can_free ? free : "",
    el("h3", { textContent: "Where your space went" }),
    ...rows,
  );
}

async function showApps(list, side) {
  const groups = (await invoke("groups")).filter((g) => g.size >= 1e7);
  if (!list.isConnected) return;
  for (const g of groups) {
    const places = g.parts.length === 1 ? "1 folder" : `${g.parts.length} folders`;
    const open = () => go({ page: "app", app: g.name });
    const select = () => {
      side.dataset.path = "";
      side.replaceChildren(
        el("h2", { textContent: g.name }),
        el("p", { className: "big", textContent: size(g.size) }),
        el("p", { className: "what", textContent: `The app and what it keeps, in ${places}.` }),
        el("div", { className: "actions" }, button("Open", open), button("Rescan", () => rescan(g.parts.map((p) => p.path)))),
      );
    };
    list.append(row({ name: g.name, sub: places, bytes: g.size, max: groups[0].size, select, open }));
  }
}

async function showApp(list, side) {
  const group = (await invoke("groups")).find((g) => g.name === state.screen.app);
  if (!list.isConnected) return;
  if (!group) return list.append(empty("Nothing left of this app."));
  for (const p of group.parts) {
    list.append(
      row({
        name: p.title,
        sub: short(p.path),
        safety: p.safety,
        bytes: p.size,
        max: group.parts[0].size,
        path: p.path,
        select: () => card(side, p.path, true),
        open: () => openFolder(p.path),
      }),
    );
  }
}

async function showYours(list, side) {
  const items = await invoke("yours");
  if (!list.isConnected) return;
  for (const item of items) list.append(folderRow({ ...item, safety: undefined }, items[0].size, side));
}

async function showOthers(list, side) {
  const items = await invoke("others");
  if (!list.isConnected) return;
  list.append(empty("The biggest folders that aren't an app, your own files or macOS."));
  for (const item of items) {
    const one = folderRow(item, items[0].size, side);
    one.querySelector(".sub").textContent = short(item.path);
    list.append(one);
  }
}

async function showFree(list, side) {
  const wins = await invoke("easy_wins");
  if (!list.isConnected) return;
  const section = (safety, heading, about) => {
    const these = wins.filter((w) => w.safety === safety);
    if (!these.length) return [];
    const total = these.reduce((sum, w) => sum + w.size, 0);
    return [
      el("h2", { className: "section", textContent: `${heading}: ${size(total)}` }),
      empty(about),
      ...these.map((w) =>
        row({ name: w.title, sub: short(w.path), bytes: w.size, max: wins[0].size, path: w.path, select: () => card(side, w.path, true), open: () => openFolder(w.path) }),
      ),
    ];
  };
  list.append(
    empty("Click something, then Move to Trash. The space comes back when you empty the Trash."),
    ...section("clear", "Safe to clear", "Comes back by itself. Nothing to reinstall."),
    ...section("redownload", "Can go, if you don't mind downloading it again", "Whatever uses it stops working until you do."),
  );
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
  const max = folder.items[0]?.size;
  const add = (item) => {
    if (item.is_dir) return list.append(folderRow(item, max, side));
    const select = () => card(side, item.path, false);
    list.append(row({ name: item.name, sub: "file", bytes: item.size, max, path: item.path, select, activate: () => invoke("reveal", { path: item.path }) }));
  };
  // Specks under 1 MB are folded away, not dropped.
  const big = folder.items.filter((i) => i.size >= 1e6);
  const tiny = folder.items.filter((i) => i.size < 1e6);
  (big.length ? big : tiny).forEach(add);
  if (big.length && tiny.length) {
    const more = button(`Show ${tiny.length} tiny items`, () => {
      more.remove();
      tiny.forEach(add);
    }, "button tiny");
    list.append(more);
  }
  if (!folder.items.length) list.append(empty("Nothing in here."));
  if (folder.hidden_count) list.append(empty(`and ${folder.hidden_count} smaller files, ${size(folder.hidden_size)}`));
  // Say what the folder you're in is, without needing a click.
  if (path !== drive) card(side, path, true);
}

async function showFiles(list, side) {
  const { drive, kind } = state.screen;
  list.append(el("p", { className: "soft lead cursor", textContent: "sorting" }));
  const found = await invoke("files", { drive, kind, old: state.old, everything: state.everything });
  if (!list.isConnected) return;

  const chips = KINDS.filter((k) => k === "all" || k === kind || found.totals[k]).map((k) =>
    button(`${k} ${size(found.totals[k] ?? 0)}`, () => k !== kind && go({ kind: k }), k === kind ? "on" : ""),
  );
  const check = (label, key) => {
    const box = el("input", { type: "checkbox", checked: state[key] });
    box.onchange = () => {
      state[key] = box.checked;
      render();
    };
    return el("label", {}, box, ` ${label}`);
  };

  const shown = found.count > found.items.length ? `, biggest ${found.items.length} shown` : "";
  list.replaceChildren(
    el("div", { className: "chips" }, ...chips),
    el("div", { className: "checks" }, check("Not changed in a year", "old"), check("Include app and system files", "everything")),
    empty(`${found.count.toLocaleString()} files over 1 MB, ${size(found.size)}${shown}. Double-click to show one in Finder.`),
  );
  for (const f of found.items) {
    const where = short(parentOf(f.path).slice(drive.length)) || "top of the drive";
    list.append(
      row({
        name: f.name,
        sub: `${where}  ·  ${day(f.changed)}`,
        bytes: f.size,
        max: found.items[0].size,
        path: f.path,
        select: () => card(side, f.path, f.bundle),
        activate: () => invoke("reveal", { path: f.path }),
      }),
    );
  }
}

/* The side panel: what it is, and can I remove it? */

async function card(side, path, isDir) {
  const { drive, page } = state.screen;
  // If you click something else while this loads, the older answer is dropped.
  side.dataset.path = path;
  side.replaceChildren(el("p", { className: "soft cursor", textContent: "reading" }));
  const d = await invoke("details", { drive, path });
  if (side.dataset.path !== path) return;

  const external = d.info.source === "external";
  // "Part of: ..." says less than the name you clicked on.
  const heading = !isDir || d.info.title === "Unrecognised" || d.info.source === "inside" ? nameOf(path) : d.info.title;
  const kinds = d.sampled ? "" : d.kinds.slice(0, 3).map(([ext, n]) => `${ext} ${size(n)}`).join(", ");
  // For a mystery folder, what's inside is the best clue, so it isn't folded away.
  const mystery = isDir && ["unknown", "guess", "external"].includes(d.info.source);
  const [word, sentence] = VERDICT[d.info.safety];

  const fact = (label, text) => (text ? [el("h3", { textContent: label }), el("p", { textContent: text })] : []);
  const running = el("p", { textContent: "checking" });
  const more = el(
    "details",
    {},
    el("summary", { textContent: "More" }),
    ...(external || d.info.source === "unknown" ? [] : fact("If you delete it", `${d.info.if_delete} ${d.info.get_back ? `To get it back: ${d.info.get_back}` : ""}`)),
    ...fact("Inside", isDir && !mystery ? kinds : ""),
    ...fact("Last changed", day(d.newest)),
    el("h3", { textContent: "Open right now by" }),
    running,
    button("Copy path", () => navigator.clipboard.writeText(path), "button copy"),
  );
  let asked = false;
  more.ontoggle = async () => {
    if (asked || !more.open) return;
    asked = true;
    const names = await invoke("in_use", { path });
    running.textContent = names.length > 15 ? `${names.length} programs. This is a busy folder.` : names.join(", ") || "Nothing.";
  };

  const here = page === "folders" && path === state.screen.path;
  side.replaceChildren(
    el("h2", { textContent: heading }),
    el("p", { className: "soft", textContent: short(path) }),
    el("p", { className: "big", textContent: size(d.size) }),
    external ? "" : el("p", { className: "what", textContent: d.info.what }),
    external ? "" : el("div", { className: `verdict ${d.info.safety}` }, el("b", { textContent: word }), el("p", { textContent: sentence })),
    ...(mystery ? fact("Inside", kinds) : []),
    el(
      "div",
      { className: "actions" },
      isDir && !here ? button("Open", () => openFolder(path)) : null,
      !isDir && page !== "folders" ? button("Go to folder", () => openFolder(parentOf(path))) : null,
      button("Show in Finder", () => invoke("reveal", { path })),
      d.blocked ? null : button("Move to Trash", () => askToTrash(path), "button danger"),
      d.blocked?.startsWith("Already in the Trash") ? button("Open Trash", () => invoke("open_trash")) : null,
    ),
    d.blocked ? el("p", { className: "soft why", textContent: d.blocked }) : "",
    more,
  );
}

/* Move to the Trash: always asked first */

let asking = false;

async function askToTrash(path) {
  if (asking) return;
  asking = true;
  const { drive } = state.screen;
  const d = await invoke("details", { drive, path });
  if (d.blocked) {
    asking = false;
    state.note = d.blocked;
    return render();
  }
  const running = el("p", { className: "soft", textContent: "checking if anything is using it…" });
  const problem = el("p", { className: "problem" });
  const close = () => {
    asking = false;
    shade.remove();
  };
  const cancel = button("Cancel", close);
  const go_ahead = button("Move to Trash", async () => {
    go_ahead.disabled = cancel.disabled = true;
    try {
      await invoke("trash", { drive, path });
    } catch (error) {
      problem.textContent = `It didn't move: ${error}`;
      cancel.disabled = false;
      cancel.textContent = "Close";
      return;
    }
    close();
    state.summaries[drive] = await invoke("summary", { drive });
    // If you were inside what just left, step out.
    const here = state.screen.path;
    if (here === path || here.startsWith(`${path}/`)) state.screen = { ...state.screen, path: parentOf(path) };
    state.note = `In the Trash. Empty it to get ${size(d.size)} back.`;
    state.trashed = true;
    render();
  }, "button danger");
  const [word, sentence] = VERDICT[d.info.safety];
  const shade = el(
    "div",
    { className: "shade" },
    el(
      "div",
      { className: "ask", role: "alertdialog" },
      el("h2", { textContent: `Move “${nameOf(path)}” to the Trash?` }),
      el("p", { className: "soft", textContent: short(path) }),
      el("p", { className: "big", textContent: size(d.size) }),
      d.info.source === "external" ? "" : el("p", {}, el("b", { textContent: `${word}. ` }), sentence),
      running,
      el("p", { className: "soft", textContent: "You can put it back until you empty the Trash." }),
      problem,
      el("div", { className: "actions" }, cancel, go_ahead),
    ),
  );
  shade.onkeydown = (event) => event.key === "Escape" && !cancel.disabled && close();
  document.body.append(shade);
  cancel.focus();
  const names = await invoke("in_use", { path });
  running.className = names.length ? "problem" : "soft";
  running.textContent = !names.length
    ? "Nothing has it open."
    : names.length > 6
      ? `${names.length} programs have it open. Quit them first.`
      : `Open right now by ${names.join(", ")}. Quit first.`;
}

/* Rescan just a part */

let rescanning = false;

async function rescan(paths) {
  if (rescanning) return;
  rescanning = true;
  const { drive } = state.screen;
  const note = document.querySelector("header .note");
  if (note) note.textContent = "rescanning…";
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
    state.note = before === after ? `No change: ${size(after)}` : `${size(before)} is now ${size(after)}`;
  } catch (error) {
    state.note = `Rescan failed: ${error}`;
  } finally {
    rescanning = false;
  }
  render();
}

/** Inside a folder, only that folder. Anywhere else, the whole disk. */
function rescanHere() {
  const { drive, page, path } = state.screen;
  if (page === "folders" && path !== drive) rescan([path]);
  else scan(state.screen);
}

/* Keyboard and mouse */

function move(step) {
  const rows = [...document.querySelectorAll(".list .row")];
  if (!rows.length) return;
  const at = rows.findIndex((r) => r.classList.contains("on"));
  const next = rows[at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + step))];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
  next.select();
}

addEventListener("keydown", (event) => {
  // While the question is up, keys belong to it.
  if (state.view !== "main" || asking) return;
  const { key, metaKey } = event;
  const selected = document.querySelector(".list .row.on");
  const focused = document.activeElement;
  const onControl = ["BUTTON", "SUMMARY", "INPUT"].includes(focused?.tagName) && !focused.classList.contains("row");
  let action;
  if (metaKey) action = { "[": back, ArrowLeft: back, "]": forward, ArrowRight: forward, ArrowUp: up, ArrowDown: selected?.open, r: rescanHere, Backspace: selected?.path && (() => askToTrash(selected.path)) }[key];
  else if (key === "ArrowDown") action = () => move(1);
  else if (key === "ArrowUp") action = () => move(-1);
  else if (key === "ArrowLeft" || key === "Backspace") action = back;
  else if (key === "ArrowRight") action = selected?.open;
  else if (key === "Enter" && !onControl) action = selected?.open;
  if (!action) return;
  event.preventDefault();
  action();
});

// Side buttons on a mouse. Mouse tools that send a swipe instead are handled in main.rs.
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
  asking = false;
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
