// How the Mac is doing. Nothing is read until you press Start, and it stops
// by itself when you leave.
import { render, save, state, until } from "./app.js";
import { button, check, chips, count, el, facts, invoke, size, soft } from "./lib.js";

const gib = (bytes) => `${(bytes / 2 ** 30).toFixed(1)} GB`;
const time = (m) => (m >= 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m} min`);
const watts = (v) => `${v < 0 ? "−" : ""}${Math.abs(v).toFixed(0)} W`;
const nameOf = (screen) => screen.name.replace(/ (Retina )?display$/i, "");

/** What the overlay can show. */
const CHOICES = [["fps", "Frame rate"], ["cpu", "CPU"], ["gpu", "GPU"], ["memory", "RAM"], ["gpu_memory", "GPU RAM"], ["battery", "Charging"]];

function battery({ percent, plugged, charging, watts: w, minutes }) {
  const left = minutes ? `, ${charging ? `full in ${time(minutes)}` : `${time(minutes)} left`}` : "";
  return `${percent}%${left}${plugged && !charging ? ", plugged in" : ""}${Math.abs(w) >= 0.5 ? `, ${watts(w)}` : ""}`;
}

/** One line: [text, how full its bar is, running hot]. Nothing if this Mac can't say. */
function read(r, screens) {
  const out = [["CPU", `${Math.round(r.cpu)}%`, r.cpu / 100, r.cpu >= 90]];
  if (r.gpu != null) out.push(["GPU", `${Math.round(r.gpu)}%`, r.gpu / 100, r.gpu >= 97]);
  out.push(["RAM", `${gib(r.memory_used)} of ${Math.round(r.memory_total / 2 ** 30)}`, r.memory_used / r.memory_total, r.pressure > 1]);
  if (r.gpu_memory != null) out.push(["GPU RAM", gib(r.gpu_memory), r.gpu_memory / r.memory_total]);
  for (const s of screens) if (r.fps[s.id] != null) out.push([`${nameOf(s)} screen`, `${Math.round(r.fps[s.id])} of ${s.refresh} fps`, r.fps[s.id] / s.refresh]);
  if (r.battery) out.push([r.battery.charging ? "Charging" : "Battery", battery(r.battery), r.battery.percent / 100, !r.battery.plugged && r.battery.percent <= 10]);
  if (r.temperature != null) out.push(["Chip heat", `${Math.round(r.temperature)}°C${r.fans.length ? (Math.max(...r.fans) ? `, fans ${Math.max(...r.fans).toLocaleString()} rpm` : ", fans off") : ""}`, r.temperature / 110, r.temperature >= 95]);
  if (r.watts != null) out.push(["Power", watts(r.watts)]);
  return out;
}

export async function showStats(list, side, top) {
  const [now, about, screens] = await Promise.all([invoke("live_now"), (state.facts ??= invoke("facts")), invoke("screens")]);
  if (!list.isConnected || side.dataset.ready) return;
  side.dataset.ready = true;
  const flip = () => {
    state.reading = !state.reading;
    render();
  };
  top.append(el("div", { className: "status" }, el("span", { textContent: state.reading ? "Reading once a second. Stops when you leave this page." : "Off. Nothing is being read." }), button(state.reading ? "Stop" : "Start", flip, state.reading ? "button" : "button main-button")));
  overlaySide(side, screens);

  const rows = el("div", { className: "stats" });
  const busy = el("div");
  list.append(rows, busy, ...lastGame(now.game), el("h3", { textContent: "This Mac" }), facts(mac(about, screens)));
  if (!state.reading) return;

  const line = (i) => {
    const fill = el("i");
    const [name, bar, value] = [el("span"), el("div", { className: "bar" }, fill), el("b")];
    rows.append(el("div", { className: "stat" }, name, bar, value));
    return ([label, text, share, high]) => {
      if (name.textContent !== label) name.textContent = label;
      if (value.textContent !== text) value.textContent = text;
      const wide = `${Math.round(Math.min(100, 100 * (share ?? 0)))}%`;
      if (fill.style.width !== wide) fill.style.width = wide;
      bar.hidden = share == null;
      rows.children[i].classList.toggle("high", Boolean(high));
    };
  };
  const lines = [];
  let shown = "";
  // Only what changed is drawn again, so watching costs as little as it can.
  const show = ({ reading, busy: apps }) => {
    const now = read(reading, screens);
    now.forEach((values, i) => (lines[i] ??= line(i))(values));
    while (lines.length > now.length) lines.pop() && rows.lastChild.remove();
    const top = apps.slice(0, 5).map((a) => [a.name, `${a.cpu.toFixed(1)}% CPU, ${size(a.memory)}`]);
    if (shown === (shown = top.join())) return;
    busy.replaceChildren(el("h3", { textContent: "Busiest apps" }), facts(top));
  };
  const watch = () => invoke("watch", { page: !document.hidden });
  const stop = await window.__TAURI__.event.listen("live", (e) => show(e.payload));
  const leave = () => {
    stop();
    document.removeEventListener("visibilitychange", watch);
    invoke("watch", { page: false });
  };
  if (!list.isConnected) return leave();
  until(leave);
  document.addEventListener("visibilitychange", watch);
  watch();
}

function mac({ chip, memory, health: h }, screens) {
  const out = [["Chip", chip], ["RAM", `${Math.round(memory / 2 ** 30)} GB${chip.startsWith("Apple") ? ", shared with the GPU" : ""}`]];
  if (h?.percent) out.push(["Battery health", `${h.percent}%${h.cycles != null ? `, ${count(h.cycles, "charge")}` : ""}`]);
  for (const s of screens) out.push([`${nameOf(s)} screen`, `${s.width} × ${s.height}, ${s.refresh} Hz`]);
  return out;
}

function lastGame(game) {
  if (!game || game.playing || game.seconds < 30 || !game.fps.count) return [];
  const rows = [["Frame rate", `${Math.round(game.fps.average)} average, ${Math.round(game.fps.low)} lowest`], ["CPU", `${Math.round(game.cpu.average)}%`]];
  if (game.gpu.count) rows.push(["GPU", `${Math.round(game.gpu.average)}%`]);
  if (game.temperature.count) rows.push(["Hottest", `${Math.round(game.temperature.high)}°C`]);
  if (game.battery) rows.push(["Battery", `${game.battery[0]}% to ${game.battery[1]}%`]);
  return [el("h3", { textContent: `Last time the overlay was on, ${time(Math.max(1, Math.round(game.seconds / 60)))}` }), facts(rows)];
}

/* The overlay: on or off, what it shows, and where */

function overlaySide(side, screens) {
  const { settings } = state;
  const again = (change) => save(change).then(() => overlaySide(side, screens));
  const flip = () => {
    state.overlay = !state.overlay;
    invoke("switch_overlay", { on: state.overlay });
    overlaySide(side, screens);
  };
  const where = [["", "The one in use"], ...screens.map((s) => [s.built_in ? "built-in" : s.name, nameOf(s)]), ["all", "All"]];
  const pick = ([id, name]) =>
    check(name, settings.overlay.includes(id), (on) => {
      const wanted = new Set(settings.overlay);
      on ? wanted.add(id) : wanted.delete(id);
      // Always in the same order, whatever order they were ticked in.
      save({ overlay: CHOICES.map(([i]) => i).filter((i) => wanted.has(i)) });
    });
  side.replaceChildren(
    el("h2", { textContent: "Game overlay" }),
    soft("A small box that stays on top of every app, full-screen games too. Clicks go through it."),
    el("div", { className: "actions" }, button(state.overlay ? "Turn off" : "Turn on", flip, state.overlay ? "button" : "button main-button")),
    soft("or press ⌃⌥V anywhere"),
    el("h3", { textContent: "Show" }),
    el("div", { className: "stack" }, CHOICES.map(pick)),
    el("h3", { textContent: "Corner" }),
    chips([["top-left", "Top left"], ["top-right", "Top right"], ["bottom-left", "Bottom left"], ["bottom-right", "Bottom right"]], settings.corner, (corner) => again({ corner })),
    ...(screens.length > 1 ? [el("h3", { textContent: "Screen" }), chips(where, where.some(([id]) => id === settings.screen) ? settings.screen : "", (screen) => again({ screen }))] : []),
  );
}
