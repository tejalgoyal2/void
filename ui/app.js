// The window: places on the left, a list in the middle, and what you clicked on the right.
import { ask, button, check, chips, count, day, el, invoke, nameOf, parentOf, short, size, soft, total } from "./lib.js";
import { showStats } from "./stats.js";
import { showUninstall } from "./uninstall.js";

// The one question that matters about anything: can I remove it?
const VERDICT = {
  clear: ["safe to clear", "It comes back by itself."],
  redownload: ["re-downloads", "You'd have to download or install it again."],
  think: ["check first", "It may hold your own files or settings."],
  keep: ["leave it", "Your Mac or your apps need it."],
  unknown: ["not sure", "Void doesn't recognise it. Look inside before touching it."],
};

const SLICES = {
  apps: ["Apps", "Each app with everything it keeps"],
  yours: ["Your files", "Desktop, documents, downloads, photos, music"],
  rest: ["Everything else", "Developer tools, caches and other data"],
  macos: ["macOS", "The system itself. Nothing for you to clean here"],
  hidden: ["Hidden from Void", "Places macOS won't let Void look"],
};

const TIPS = {
  temp: ["Temporary files", "Apps make these again when they need them."],
  projects: ["Build folders in code projects", "Downloads and build output. Your code stays."],
  again: ["Downloads you can get again", "Whatever uses them has to fetch them first."],
  installers: ["Installers", "Once an app is installed, its installer does nothing."],
  leftovers: ["Left behind by deleted apps", "Settings and files from apps that are gone."],
  phones: ["iPhone and iPad backups", "Check you don't need the old device's backup."],
  old: ["Big files not opened in a year", "Only you know if these matter."],
};

const KINDS = ["all", "videos", "photos", "audio", "zips", "installers", "documents", "other"];
const TITLES = { overview: "Overview", free: "Free up space", uninstall: "Uninstall apps", files: "Biggest files", stats: "Stats", settings: "Settings" };
/** These work without looking through a disk first. */
const NO_SCAN = ["stats", "settings"];

export const state = {
  version: "",
  settings: {},
  space: [0, 1], // the Mac's free and total
  drives: [],
  disks: {}, // what each scan found; "" is the Mac
  survey: null, // suggestions and apps, worked out from the Mac's scan
  scanning: new Set(),
  screen: { page: "overview", drive: "", path: "" },
  past: [],
  future: [],
  ticks: new Map(), // path -> ticked or not, where you changed it
  note: "",
  trashed: false, // shows "Put back" and "Empty Trash" beside the note
  reading: false, // Stats is switched on
  overlay: false,
};

const driveOf = (path) => state.drives.find((d) => d.path === path);
const diskName = (path) => driveOf(path)?.name ?? "This Mac";

/* Moving between screens */

export function go(change) {
  state.past.push(state.screen);
  state.future = [];
  state.screen = { page: "folders", drive: state.screen.drive, path: "", ...change };
  state.note = "";
  render();
}

function travel(from, to) {
  if (!from.length || document.querySelector(".shade")) return;
  to.push(state.screen);
  state.screen = from.pop();
  state.note = "";
  render();
}
const back = () => travel(state.past, state.future);
const forward = () => travel(state.future, state.past);
// main.rs calls these when a mouse's side buttons arrive as swipes.
Object.assign(window, { back, forward });

const openFolder = (path) => go({ path });
const up = () => state.screen.page === "folders" && state.screen.path !== state.screen.drive && openFolder(parentOf(state.screen.path));

/* Scanning */

let queue = Promise.resolve();

/** Look through a disk. One at a time, so a drive waits for the Mac. */
function scan(drive) {
  if (state.scanning.has(drive)) return;
  state.scanning.add(drive);
  state.note = "";
  queue = queue.then(async () => {
    try {
      state.disks[drive] = await invoke("start_scan", { drive });
      if (!drive) await refresh();
    } catch (error) {
      state.note = `The scan stopped. ${error}`;
    }
    state.scanning.delete(drive);
    if (!NO_SCAN.includes(state.screen.page) && state.screen.drive === drive) render();
  });
  render();
}

export async function refresh() {
  state.survey = await invoke("survey");
  state.space = await invoke("space");
}

/* The frame */

let leaving = [];
/** Something to stop when this screen goes away. */
export const until = (stop) => leaving.push(stop);

function sidebar() {
  const { drive, page } = state.screen;
  const place = (d, id) => button(id === "folders" ? "All folders" : TITLES[id], () => (d !== drive || id !== page || state.screen.path !== d) && go({ drive: d, page: id, path: d }), d === drive && id === page ? "place on" : "place");
  const disk = (name, free, all) => el("div", { className: "disk" }, el("b", { textContent: name }), el("span", { textContent: `${size(free)} free` }), bar([["used", all - free]], all));
  return el(
    "nav",
    {},
    el("p", { className: "brand", textContent: "VOID" }),
    disk("This Mac", ...state.space),
    ["overview", "free", "uninstall", "folders", "files"].map((id) => place("", id)),
    state.drives.map((d) => [disk(d.name, d.free, d.total), place(d.path, "folders"), place(d.path, "files")]),
    el("div", { className: "rest" }, ["stats", "settings"].map((id) => place("", id))),
  );
}

function bar(parts, all) {
  const node = el("div", { className: "bar" });
  for (const [name, bytes] of parts) {
    const part = el("i", { className: name });
    part.style.width = `${(100 * bytes) / all}%`;
    node.append(part);
  }
  return node;
}

function title() {
  const { drive, page, path } = state.screen;
  if (page !== "folders") return el("h1", { textContent: drive ? `${TITLES[page]} on ${diskName(drive)}` : TITLES[page] });
  const parts = path.slice(drive.length).split("/").filter(Boolean);
  const crumbs = [diskName(drive), ...parts].map((name, i) => {
    const to = drive + parts.slice(0, i).map((p) => `/${p}`).join("");
    return el("span", {}, i ? "› " : "", button(name, () => to !== path && openFolder(to), "crumb"));
  });
  return el("h1", {}, crumbs);
}

function toolbar() {
  const arrow = (label, hint, action, stack) => Object.assign(button(label, action, "arrow"), { title: hint, disabled: !stack.length });
  const { page, drive } = state.screen;
  const scans = !NO_SCAN.includes(page) && state.disks[drive] && !state.scanning.has(drive);
  return el("header", {}, arrow("‹", "Back (⌘[ or mouse back)", back, state.past), arrow("›", "Forward (⌘] or mouse forward)", forward, state.future), title(), scans ? button("Rescan", rescanHere) : "");
}

function noteBar() {
  if (!state.note) return "";
  return el("div", { className: "status" }, el("span", { textContent: state.note }), state.trashed ? el("span", { className: "pair" }, button("Put back", putBack), button("Empty Trash", emptyTrash, "button main-button")) : "");
}

export function render() {
  leaving.forEach((stop) => stop());
  leaving = [];
  const { page, drive } = state.screen;
  const list = el("div", { className: "list" });
  const side = el("aside", {}, soft("Click anything to see what it is. Double-click to look inside."));
  const top = el("div", { className: "tools" });
  document.body.replaceChildren(sidebar(), el("div", { className: "page" }, toolbar(), noteBar(), top, el("main", {}, list, side)));
  if (!NO_SCAN.includes(page)) {
    if (state.scanning.has(drive)) return showScanning(list, side, drive);
    if (!state.disks[drive]) return drive && !state.note ? scan(drive) : showStart(list, side, drive);
  }
  const pages = { overview: showOverview, free: showFree, uninstall: showUninstall, folders: showFolders, files: showFiles, stats: showStats, settings: showSettings };
  // A page that finishes late writes into a list that's no longer on screen.
  pages[page](list, side, top);
}

function showStart(list, side, drive) {
  side.remove();
  list.append(
    el(
      "div",
      { className: "center" },
      el("h2", { textContent: "See what's filling your Mac, and clear what you don't need" }),
      button(`Scan ${drive ? diskName(drive) : "this Mac"}`, () => scan(drive), "button main-button"),
      soft("macOS may ask a few times if Void can open your folders. It only reads names and sizes, and nothing leaves your Mac."),
    ),
  );
}

function showScanning(list, side, drive) {
  side.remove();
  const found = soft("starting");
  const hint = soft("");
  list.append(el("div", { className: "center" }, el("h2", { className: "cursor", textContent: `Scanning ${drive ? diskName(drive) : "this Mac"}` }), found, hint));
  let [seen, since] = [0, Date.now()];
  const timer = setInterval(async () => {
    const [files, bytes] = await invoke("progress");
    if (files !== seen) [seen, since] = [files, Date.now()];
    found.textContent = `${files.toLocaleString()} files, ${size(bytes)}`;
    hint.textContent = files && Date.now() - since > 2500 ? "Waiting. macOS may be asking if Void can open a folder. Look for its question and choose Allow." : "";
  }, 250);
  until(() => clearInterval(timer));
}

/* Rows: one click says what it is, two go inside */

export function row({ name, sub = "", safety, bytes, max, select, open, activate, swatch, path }) {
  const meter = el("div", { className: "meter" });
  meter.style.width = `${max ? (100 * bytes) / max : 0}%`;
  // "Check first" is the normal case, so only the answers that stand out get a badge.
  const badge = safety && safety !== "think" ? el("span", { className: `badge ${safety}`, textContent: VERDICT[safety][0] }) : el("span");
  const chevron = el("span", { className: "chevron", textContent: open ? "›" : "" });
  const node = el(
    "button",
    { type: "button", className: "row" },
    el("i", { className: swatch ? `swatch ${swatch}` : "" }),
    el("div", { className: "text" }, el("div", { className: "name", textContent: name }), el("div", { className: "sub", textContent: sub })),
    badge,
    el("div", { className: "size", textContent: size(bytes) }),
    chevron,
    meter,
  );
  node.select = () => {
    document.querySelector(".list .row.on")?.classList.remove("on");
    node.classList.add("on");
    select();
  };
  node.open = open;
  node.path = path;
  node.onclick = (event) => (open && event.target === chevron ? open() : node.select());
  node.ondblclick = () => (open ?? activate)?.();
  return node;
}

/** Add things to a list, folding away all but the first few. */
function addSome(list, things, make, shown) {
  list.append(...things.slice(0, shown).map(make));
  const rest = things.slice(shown);
  if (!rest.length) return;
  const more = button(`Show ${rest.length} more, ${size(total(rest))}`, () => more.replaceWith(...rest.map(make)), "button more");
  list.append(more);
}

/* Overview */

function showOverview(list, side) {
  const { slices, tips, summary, home } = state.survey;
  const [free, all] = state.space;
  const safe = total(tips.flatMap((t) => t.items).filter((i) => i.picked));
  const opens = { apps: { page: "uninstall" }, yours: { path: home }, rest: { path: "" }, hidden: summary.full_disk_access ? null : { page: "settings" } };
  const max = Math.max(...slices.map((s) => s.size));
  list.append(
    el("h2", { className: "headline", textContent: `${size(free)} free of ${size(all)}` }),
    bar(slices.map((s) => [s.id, s.size]), all),
    safe ? el("div", { className: "callout" }, el("div", {}, el("b", { textContent: `${size(safe)} is safe to clear` }), soft("Temporary files and build folders that come back by themselves.")), button("Show me", () => go({ page: "free" }), "button main-button")) : "",
    el("h3", { textContent: "Where your space went" }),
  );
  side.remove();
  for (const s of slices) {
    const open = opens[s.id] && (() => go(opens[s.id]));
    const line = row({ name: SLICES[s.id][0], sub: SLICES[s.id][1], swatch: s.id, bytes: s.size, max, open, select: () => {} });
    // There's nothing more to say about these, so one click goes straight in.
    line.onclick = open;
    line.ondblclick = null;
    line.disabled = !open;
    list.append(line);
  }
}

/* Free up space: tick, then move it all at once */

function showFree(list, side, top) {
  const { tips, leftovers } = state.survey;
  const groups = tips.filter((t) => TIPS[t.id]);
  const ticked = (i) => state.ticks.get(i.path) ?? i.picked;
  const chosen = () => groups.flatMap((t) => t.items.filter(ticked).map((i) => [t, i]));
  // A leftover stands for several places. Anything else is just itself.
  const places = (t, i) => (t.id === "leftovers" ? leftovers.find((l) => l.id === i.path)?.pieces ?? [] : [i]);

  const act = button("Move to Trash", clear, "button main-button");
  const sum = el("span");
  const update = () => {
    const now = chosen().map(([, i]) => i);
    sum.textContent = now.length ? `${count(now.length, "thing")} ticked, ${size(total(now))}` : "Tick what should go.";
    act.disabled = !now.length;
  };
  top.append(el("div", { className: "status" }, sum, act));
  update();

  async function clear() {
    const now = chosen();
    const things = now.flatMap(([t, i]) => places(t, i));
    const sure = await ask({
      title: `Move ${size(total(now.map(([, i]) => i)))} to the Trash?`,
      lines: ["You can put it back until you empty the Trash.", things.some((t) => t.admin) ? "macOS will ask for your password, because some of it belongs to the whole Mac." : ""],
      yes: "Move to Trash",
    });
    if (sure) remove("", things);
  }

  const max = Math.max(1, ...groups.flatMap((t) => t.items.map((i) => i.size)));
  for (const t of groups) {
    const line = (i) => {
      const box = el("input", { type: "checkbox", checked: ticked(i), title: "Tick to clear it" });
      box.onchange = () => {
        state.ticks.set(i.path, box.checked);
        update();
      };
      const pieces = t.id === "leftovers" && places(t, i);
      const opened = i.touched ? `${t.id === "projects" ? "changed" : "opened"} ${day(i.touched)}` : "";
      const select = () => (pieces ? showPieces(side, i, pieces) : card(side, i.path, i.is_dir));
      return el("div", { className: "tick" }, box, row({ name: i.name, sub: [i.note.replace(/\.$/, ""), opened].filter(Boolean).join(", "), bytes: i.size, max, path: pieces ? undefined : i.path, select, open: i.is_dir && !pieces ? () => openFolder(i.path) : undefined }));
    };
    list.append(el("h2", { className: "section", textContent: `${TIPS[t.id][0]}: ${size(t.size)}` }), soft(TIPS[t.id][1], "soft lead"));
    addSome(list, t.items, line, 8);
  }
  const unused = tips.find((t) => t.id === "apps");
  if (unused) list.append(el("h2", { className: "section", textContent: `Apps not opened in six months: ${size(unused.size)}` }), button("Show them", () => go({ page: "uninstall", sort: "opened" }), "button more"));
  if (!tips.length) list.append(soft("Nothing to clear. This Mac is tidy.", "soft lead"));
}

function showPieces(side, item, pieces) {
  side.dataset.path = "";
  side.replaceChildren(el("h2", { textContent: item.name }), el("p", { className: "big", textContent: size(item.size) }), soft("The app is gone. These stayed behind:"), ...pieces.map((p) => soft(`${short(p.path)}, ${size(p.size)}`, "path")));
}

/* Every folder, biggest first */

async function showFolders(list, side) {
  const { drive, path } = state.screen;
  const folder = await invoke("folder", { drive, path });
  if (!list.isConnected) return;
  // It was deleted or renamed since we looked.
  if (!folder) return path === drive ? undefined : ((state.screen = { ...state.screen, path: parentOf(path) }), render());
  const max = folder.items[0]?.size;
  const make = (i) => {
    const plain = i.title && i.title !== i.name && i.title !== "Unrecognised" && !i.title.startsWith("Part of: ");
    return row({
      name: plain ? i.title : i.name,
      sub: i.locked ? "no access" : plain ? i.name : i.is_dir ? "folder" : "file",
      safety: drive || !i.is_dir ? undefined : i.safety,
      bytes: i.size,
      max,
      path: i.path,
      select: () => card(side, i.path, i.is_dir),
      open: i.is_dir ? () => openFolder(i.path) : undefined,
      activate: () => invoke("reveal", { path: i.path }),
    });
  };
  // Specks under 1 MB are folded away, not dropped.
  addSome(list, folder.items, make, Math.max(10, folder.items.filter((i) => i.size >= 1e6).length));
  if (!folder.items.length) list.append(soft("Nothing in here.", "soft lead"));
  if (folder.hidden_count) list.append(soft(`and ${folder.hidden_count} smaller files, ${size(folder.hidden_size)}`, "soft lead"));
  // Say what the place you're in is, without needing a click.
  const d = driveOf(drive);
  if (path !== drive) card(side, path, true);
  else if (d) side.replaceChildren(el("h2", { textContent: d.name }), el("p", { className: "big", textContent: `${size(d.free)} free` }), soft(`${d.kind}, ${size(d.total)}. Its files are never counted with your Mac's.`));
}

/* Biggest files */

async function showFiles(list, side) {
  const { drive, kind = "all", old = false, everything = false } = state.screen;
  const found = await invoke("files", { drive, kind, old, everything });
  if (!list.isConnected) return;
  const again = (change) => {
    state.screen = { ...state.screen, ...change };
    render();
  };
  list.append(
    chips(KINDS.filter((k) => k === "all" || k === kind || found.totals[k]).map((k) => [k, `${k} ${size(found.totals[k] ?? 0)}`]), kind, (k) => again({ kind: k })),
    el("div", { className: "checks" }, check("Not changed in a year", old, (on) => again({ old: on })), drive ? "" : check("Include app and system files", everything, (on) => again({ everything: on }))),
    soft(`${count(found.count, "file")} over 1 MB, ${size(found.size)}${found.count > found.items.length ? `, biggest ${found.items.length} shown` : ""}.`, "soft lead"),
  );
  for (const f of found.items) {
    const where = short(parentOf(f.path).slice(drive.length)) || "top of the drive";
    list.append(row({ name: f.name, sub: `${where}, changed ${day(f.changed)}`, bytes: f.size, max: found.items[0].size, path: f.path, select: () => card(side, f.path, f.bundle), activate: () => invoke("reveal", { path: f.path }) }));
  }
}

/* The side panel: what it is, and can I remove it? */

async function card(side, path, isDir) {
  const { drive, page } = state.screen;
  // If you click something else while this loads, the older answer is dropped.
  side.dataset.path = path;
  const d = await invoke("details", { drive, path });
  if (side.dataset.path !== path) return;
  const { info } = d;
  // "Part of: ..." says less than the name you clicked on.
  const heading = !isDir || ["Unrecognised"].includes(info.title) || ["inside", "external"].includes(info.source) ? nameOf(path) : info.title;
  const mystery = isDir && !d.sampled && ["unknown", "guess", "external", "inside"].includes(info.source);
  const kinds = d.kinds.slice(0, 3).map(([ext, n]) => `${ext} ${size(n)}`).join(", ");
  const [word, sentence] = VERDICT[info.safety];
  const fact = (label, text) => (text ? [el("h3", { textContent: label }), el("p", { textContent: text })] : []);
  side.replaceChildren(
    el("h2", { textContent: heading }),
    soft(short(path), "soft path"),
    el("p", { className: "big", textContent: size(d.size) }),
    drive ? "" : el("p", { textContent: info.what }),
    drive ? "" : el("div", { className: `verdict ${info.safety}` }, el("b", { textContent: word }), el("p", { textContent: sentence })),
    ...(drive || info.source === "unknown" || info.safety === "keep" ? [] : fact("If you remove it", `${info.if_delete} ${info.get_back ? `To get it back: ${info.get_back}` : ""}`)),
    ...(mystery ? fact("Inside", kinds) : []),
    ...fact("Last changed", day(d.newest)),
    el(
      "div",
      { className: "actions" },
      isDir && !(page === "folders" && path === state.screen.path) ? button("Open", () => openFolder(path)) : "",
      !isDir && page !== "folders" ? button("Go to folder", () => openFolder(parentOf(path))) : "",
      button("Show in Finder", () => invoke("reveal", { path })),
      d.blocked ? "" : button("Move to Trash", () => askToTrash(path), "button danger"),
    ),
    d.blocked ? soft(d.blocked) : "",
  );
}

/* Removing: always asked first, and always to the Trash */

async function askToTrash(path) {
  if (document.querySelector(".shade")) return;
  const { drive } = state.screen;
  const d = await invoke("details", { drive, path });
  if (d.blocked) {
    state.note = d.blocked;
    return render();
  }
  const using = soft("checking if anything is using it…");
  invoke("in_use", { path }).then((names) => {
    using.className = names.length ? "problem" : "soft";
    using.textContent = !names.length ? "Nothing has it open." : names.length > 6 ? `${names.length} programs have it open. Quit them first.` : `Open right now in ${names.join(", ")}. Quit first.`;
  });
  const [word, sentence] = VERDICT[d.info.safety];
  const lines = [soft(short(path)), el("p", { className: "big", textContent: size(d.size) }), drive ? "" : el("p", {}, el("b", { textContent: `${word}. ` }), sentence), using, "You can put it back until you empty the Trash."];
  if (await ask({ title: `Move “${nameOf(path)}” to the Trash?`, lines, yes: "Move to Trash" })) remove(drive, [{ path, size: d.size }]);
}

/** Move things to the Trash, then say what happened. True if anything moved. */
export async function remove(drive, things) {
  const working = el("span", { textContent: `Moving ${size(total(things))} to the Trash…` });
  document.querySelector(".page").children[0].after(el("div", { className: "status" }, working));
  state.trashed = false;
  let moved = [];
  try {
    const outcome = await invoke("remove", { drive, paths: things.map((t) => t.path) });
    moved = things.filter((t) => outcome.moved.includes(t.path));
    const [first, ...others] = outcome.failed;
    const stayed = first ? `“${nameOf(first.path)}”${others.length ? ` and ${others.length} more` : ""} stayed. ${first.why}` : "";
    state.note = [moved.length ? `${size(total(moved))} is in the Trash. Empty it to get the space back.` : "", stayed].filter(Boolean).join(" ");
    state.trashed = moved.length > 0;
  } catch (error) {
    state.note = `Nothing moved. ${error}`;
  }
  for (const t of moved) state.ticks.delete(t.path);
  if (!drive && state.survey) await refresh();
  // If you were inside what just left, step out.
  const here = state.screen.path;
  const gone = moved.find((t) => here === t.path || here?.startsWith(`${t.path}/`));
  if (gone) state.screen = { ...state.screen, path: parentOf(gone.path) };
  render();
  return moved.length > 0;
}

async function putBack() {
  const stuck = await invoke("put_back");
  state.note = stuck ? `${count(stuck, "thing")} couldn't go back. Look in the Trash.` : "Everything is back where it was.";
  state.trashed = false;
  if (state.survey) await refresh();
  render();
}

async function emptyTrash() {
  const lines = ["Everything in the Trash goes for good, including anything you put there yourself.", "macOS may ask if Void can control Finder. That's how it empties the Trash."];
  if (!(await ask({ title: "Empty the Trash?", lines, yes: "Empty Trash" }))) return;
  const [before] = await invoke("space");
  try {
    await invoke("empty_trash");
    if (state.survey) await refresh();
    state.space = await invoke("space");
    const gained = state.space[0] - before;
    // macOS hands space back in its own time, so only claim what's really there.
    state.note = gained > 5e7 ? `Done. You got ${size(gained)} back.` : "Done. The Trash is empty. macOS can take a minute to show the space.";
    state.trashed = false;
  } catch (error) {
    state.note = `The Trash wasn't emptied. ${error}`;
  }
  render();
}

/* Rescan: inside a folder, only that folder. Anywhere else, the whole disk. */

async function rescanHere() {
  const { drive, page, path } = state.screen;
  if (page !== "folders" || path === drive) return scan(drive);
  const r = await invoke("rescan", { drive, path });
  if (r.gone) state.screen = { ...state.screen, path: parentOf(path) };
  state.note = r.before === r.after ? `No change: ${size(r.after)}` : `${size(r.before)} is now ${size(r.after)}`;
  state.trashed = false;
  if (!drive) await refresh();
  render();
}

/* Settings */

const THEMES = [["terminal", "Terminal"], ["black", "Black"], ["light", "Light"]];
const theme = () => (THEMES.some(([id]) => id === state.settings.theme) ? state.settings.theme : "terminal");

export function save(change) {
  Object.assign(state.settings, change);
  document.documentElement.dataset.theme = theme();
  return invoke("set_settings", { settings: state.settings });
}

function showSettings(list, side) {
  side.remove();
  const access = state.survey?.summary.full_disk_access;
  const repaint = (change) => save(change).then(render);
  list.append(
    el("h2", { className: "section", textContent: "Colours" }),
    chips(THEMES, theme(), (id) => repaint({ theme: id })),
    soft("Black is the darkest, for night.", "soft lead"),
    el("h2", { className: "section", textContent: "Menu bar" }),
    el("div", { className: "checks" }, check("Keep Void in the menu bar", state.settings.menu_bar, (on) => save({ menu_bar: on }))),
    soft("It does nothing there until you open its menu.", "soft lead"),
    el("h2", { className: "section", textContent: "Full Disk Access" }),
    soft(access ? "On. Void can see everything macOS allows." : "Without it, macOS hides some folders from Void. After you turn it on, quit and reopen Void.", "soft lead"),
    access ? "" : button("Open the setting", () => invoke("open_access_settings"), "button more"),
    soft(`Void ${state.version}. Nothing leaves your Mac.`, "soft lead foot"),
  );
}

/* Keyboard and mouse */

function move(step) {
  const rows = [...document.querySelectorAll(".list .row:not(:disabled)")];
  if (!rows.length) return;
  const at = rows.findIndex((r) => r.classList.contains("on"));
  const next = rows[at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + step))];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
  next.select();
}

addEventListener("keydown", (event) => {
  // While a question is up, or you're typing, keys belong to that.
  if (document.querySelector(".shade") || event.target.type === "search") return;
  const { key, metaKey } = event;
  const selected = document.querySelector(".list .row.on");
  const focused = document.activeElement;
  const onControl = ["BUTTON", "INPUT"].includes(focused?.tagName) && !focused.classList.contains("row");
  let action;
  if (metaKey) action = { "[": back, ArrowLeft: back, "]": forward, ArrowRight: forward, ArrowUp: up, ArrowDown: selected?.open, r: () => document.querySelector("header > .button")?.click(), Backspace: selected?.path && (() => askToTrash(selected.path)) }[key];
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
  if (document.hidden) return;
  const drives = await invoke("drives");
  const list = (all) => all.map((d) => `${d.path} ${Math.round(d.free / 1e8)}`).join("\n");
  if (list(drives) === list(state.drives)) return;
  state.drives = drives;
  const here = (screen) => !screen.drive || driveOf(screen.drive);
  for (const path of Object.keys(state.disks)) if (path && !driveOf(path)) delete state.disks[path];
  state.past = state.past.filter(here);
  state.future = state.future.filter(here);
  if (here(state.screen)) return document.querySelector("nav").replaceWith(sidebar());
  document.querySelector(".shade")?.remove();
  state.screen = { page: "overview", drive: "", path: "" };
  render();
}

/* Start */

Promise.all([invoke("get_settings"), invoke("space"), invoke("drives"), invoke("live_now"), window.__TAURI__.app.getVersion()]).then(([settings, space, drives, live, version]) => {
  Object.assign(state, { settings, space, drives, overlay: live.overlay, version });
  document.documentElement.dataset.theme = theme();
  window.__TAURI__.event.listen("overlay", ({ payload }) => (state.overlay = payload));
  // The first scan makes macOS ask questions, so that one waits for a click.
  if (settings.scanned) scan("");
  else render();
  setInterval(watchDrives, 3000);
});
