// A pretend Mac, so the app's real screens can run on the web page. Nothing here
// is anyone's data, and the app itself doesn't include this file.
(() => {
  const asked = new URLSearchParams(location.search);
  const GB = 1e9;
  const now = Date.now() / 1000;
  const days = (n) => now - n * 86400;
  const total = 494.4 * GB;
  let trash = 0;
  let free = 61.3 * GB;

  const piece = (path, gb, kind = "data", extra = {}) => ({ path, size: gb * GB, is_dir: !path.endsWith(".plist"), kind, sure: true, note: "", warning: "", admin: path.startsWith("/Library"), ...extra });
  const app = (name, id, version, opened, own, pieces) => {
    const path = `/Applications/${name}.app`;
    const all = [piece(path, own, "app"), ...pieces];
    return { id, name, path, version, opened: opened === null ? null : days(opened), app_size: own * GB, pieces: all, size: all.filter((p) => p.sure).reduce((s, p) => s + p.size, 0) };
  };
  const L = "/Users/you/Library";
  let apps = [
    app("Starfall Odyssey", "com.example.starfall", "1.8.2", 2, 38.2, [piece(`${L}/Application Support/Starfall Odyssey`, 3.4), piece(`${L}/Caches/com.example.starfall`, 1.9, "temp"), piece(`${L}/Preferences/com.example.starfall.plist`, 0.00001)]),
    app("Reel Studio", "com.example.reel", "11.0", 9, 4.1, [piece(`${L}/Application Support/Reel Studio`, 12.6), piece(`${L}/Caches/com.example.reel`, 8.3, "temp"), piece(`${L}/Group Containers/A1B2C3D4E5.example.media`, 0.4, "data", { sure: false, note: "Tone Studio uses this too." }), piece("/Library/LaunchDaemons/com.example.reel.helper.plist", 0.00001, "helper"), piece("/Library/PrivilegedHelperTools/com.example.reel.helper", 0.002, "helper")]),
    app("Boxyard", "com.example.boxyard", "4.31", 1, 2.3, [piece(`${L}/Containers/com.example.boxyard`, 14.8, "data", { warning: "Every container and database inside is gone." }), piece(`${L}/Caches/com.example.boxyard`, 0.6, "temp")]),
    app("Tone Studio", "com.example.tone", "7.2", 240, 1.2, [piece("/Library/Application Support/Tone Studio", 9.7), piece(`${L}/Preferences/com.example.tone.plist`, 0.00001)]),
    app("Chatter", "com.example.chatter", "6.4.1", 0, 0.5, [piece(`${L}/Application Support/Chatter`, 2.2), piece(`${L}/Caches/com.example.chatter`, 1.4, "temp"), piece(`${L}/LaunchAgents/com.example.chatter.plist`, 0.00001, "helper")]),
    app("Paperboy", "com.example.paperboy", "2.0", 412, 0.3, [piece(`${L}/Containers/com.example.paperboy`, 1.1)]),
    app("Sketchpad", "com.example.sketchpad", "3.9", 31, 0.4, [piece(`${L}/Application Support/Sketchpad`, 0.2)]),
    app("Weatherglass", "com.example.weatherglass", "1.1", 590, 0.1, [piece(`${L}/Containers/com.example.weatherglass`, 0.02)]),
  ];

  const thing = (name, note, path, gb, picked = false, touched = null) => ({ name, note, path, size: gb * GB, is_dir: true, picked, touched });
  let tips = [
    ["temp", [thing("Reel Studio temporary files", "Belongs to Reel Studio, which is installed.", `${L}/Caches/com.example.reel`, 8.3, true), thing("Starfall Odyssey temporary files", "Belongs to Starfall Odyssey, which is installed.", `${L}/Caches/com.example.starfall`, 1.9, true), thing("Chatter temporary files", "Belongs to Chatter, which is installed.", `${L}/Caches/com.example.chatter`, 1.4, true), thing("Homebrew downloads", "Installers brew already used.", `${L}/Caches/Homebrew`, 0.9, true)]],
    ["old", [thing("Graduation raw footage.mov", "In ~/Movies", "/Users/you/Movies/Graduation raw footage.mov", 21.4, false, days(803)), thing("Old laptop backup.zip", "In ~/Documents", "/Users/you/Documents/Old laptop backup.zip", 11.2, false, days(1104)), thing("Flat tour.mp4", "In ~/Downloads", "/Users/you/Downloads/Flat tour.mp4", 1.3, false, days(466))]],
    ["again", [thing("Aerial wallpaper videos", "The moving wallpapers macOS downloads.", `${L}/Application Support/com.apple.wallpaper`, 6.1), thing("Ollama AI models", "AI models downloaded to run on your Mac.", "/Users/you/.ollama", 14.0)]],
    ["phones", [thing("iPhone or iPad backup", "If that device is gone, this may be the only copy.", `${L}/Application Support/MobileSync/Backup/0000`, 17.8, false, days(390))]],
    ["projects", [thing("JavaScript packages in portfolio", "Libraries this project downloaded.", "/Users/you/code/portfolio/node_modules", 1.2, true, days(301)), thing("Rust build output in toy-engine", "Compiled files. Often huge.", "/Users/you/code/toy-engine/target", 3.3, true, days(140))]],
    ["installers", [thing("ReelStudio-10.9.dmg", "In Downloads", "/Users/you/Downloads/ReelStudio-10.9.dmg", 3.9, false, days(210)), thing("Sketchpad.dmg", "In Downloads", "/Users/you/Downloads/Sketchpad.dmg", 0.3, false, days(95))]],
    ["leftovers", [thing("Photon Editor", "com.example.photon in 4 places", "com.example.photon", 2.1), thing("Mailbird", "com.example.mailbird in 2 places", "com.example.mailbird", 0.4)]],
  ].map(([id, items]) => ({ id, items }));
  const leftovers = [["com.example.photon", "Photon Editor", 2.1], ["com.example.mailbird", "Mailbird", 0.4]].map(([id, name, gb]) => ({ id, name, size: gb * GB, pieces: [piece(`${L}/Application Support/${name}`, gb)] }));

  const dir = (name, title, safety, gb) => ({ name, title, safety, size: gb * GB, is_dir: true, locked: false });
  const file = (name, gb) => ({ name, title: "", safety: "unknown", size: gb * GB, is_dir: false, locked: false });
  const folders = {
    "": [dir("Users", "People", "keep", 214), dir("Applications", "Your apps", "think", 62), dir("System", "macOS downloads", "keep", 24), dir("Library", "Mac-wide app data", "keep", 18), dir("private", "macOS internals", "keep", 9), dir("opt", "Add-on tools", "think", 6)],
    "/Users": [dir("you", "Your home folder", "think", 213), dir("Shared", "Shared folder", "think", 1)],
    "/Users/you": [dir("Library", "Your app data", "think", 82), dir("Movies", "Movies", "think", 46), dir("Pictures", "Pictures", "think", 31), dir("Documents", "Documents", "think", 19), dir(".ollama", "Ollama AI models", "redownload", 14), dir("code", "Unrecognised", "unknown", 9.6), dir("Downloads", "Downloads", "think", 8.1), dir("Music", "Music", "think", 3.2)],
    "/Users/you/Library": [dir("Application Support", "App data", "think", 37), dir("Containers", "Sandboxed app data", "think", 17), dir("Caches", "Caches", "clear", 14.2), dir("Group Containers", "Shared app data", "think", 6), dir("Messages", "Messages", "think", 4.4), dir("Mail", "Mail", "think", 2.9), dir("Logs", "Logs", "clear", 0.4)],
  };
  Object.assign(folders, {
    "/Volumes/Travel SSD": [dir("Film projects", "", "think", 342), dir("Photo library", "", "think", 181), dir("Game installs", "", "think", 64), dir("Old backups", "", "think", 21), file("Interview take 3.mov", 3.4)],
    "/Volumes/Travel SSD/Film projects": [dir("Coast road", "", "think", 210), dir("Night market", "", "think", 97), dir("Exports", "", "think", 35)],
  });
  const info = {
    People: "One folder for each person who uses this Mac.", "Your apps": "The apps installed on this Mac.", "macOS downloads": "Things macOS added after it was installed.", "Mac-wide app data": "Like your Library, but for everyone on this Mac.",
    "Your home folder": "Everything that's yours: files, settings, and lots of hidden app stuff.", "Your app data": "Where apps keep their settings, caches and saved stuff. Normally hidden by macOS.", Caches: "Temporary copies apps keep so they open faster.",
    "Ollama AI models": "AI models downloaded to run on your Mac. Each is several GB.", Movies: "Your videos.", Pictures: "Your photos, including the Photos library.", Documents: "Your files.", Downloads: "Stuff you downloaded. Often full of old installers.", Messages: "Your message history and attachments.",
  };

  const sum = (items) => items.reduce((s, i) => s + i.size, 0);
  const survey = () => ({
    home: "/Users/you",
    summary: { total, free, full_disk_access: true },
    slices: [["apps", sum(apps)], ["yours", 104 * GB], ["rest", 92 * GB - trash], ["macos", 58 * GB], ["hidden", 9 * GB]].map(([id, size]) => ({ id, size })),
    tips: tips.filter((t) => t.items.length).map((t) => ({ ...t, size: sum(t.items), picked: sum(t.items.filter((i) => i.picked)) })).sort((a, b) => b.picked - a.picked || b.size - a.size),
    apps,
    leftovers,
  });

  /* Stats: a game that's working hard, on the bigger of two screens */
  const handlers = {};
  const emit = (name, payload) => (handlers[name] ?? []).forEach((h) => h({ payload }));
  let [overlay, page, t, game, history] = [false, false, 0, null, []];
  function reading() {
    t++;
    const wave = (slow, size) => Math.sin(t / slow) * size + (Math.random() - 0.5) * size;
    return {
      fps: { 1: Math.max(1, 3 + wave(5, 2)), 2: Math.min(144, 118 + wave(9, 12) - (t % 47 > 42 ? 34 : 0)) }, cpu: 46 + wave(7, 9), gpu: Math.min(99, 88 + wave(11, 7)), gpu_memory: (6.2 + wave(25, 0.3)) * 2 ** 30,
      memory_used: (17.4 + wave(30, 0.5)) * 2 ** 30, memory_total: 24 * 2 ** 30, swap: 0, pressure: 1, temperature: 76 + wave(20, 4), fans: [2410, 2390], watts: 41 + wave(8, 5),
      battery: { percent: 64, plugged: true, charging: true, watts: 38.4 + wave(13, 1.5), charger: 96, minutes: 52, temperature: 33 }, brightness: 72, down: 2.1e6 + Math.random() * 9e5, up: 1.4e5 + Math.random() * 5e4,
    };
  }
  const tick = () => {
    const busy = [["Starfall Odyssey", 31.2, 9.8], ["WindowServer", 4.1, 0.9], ["Chatter", 1.3, 0.8], ["Browser", 0.9, 2.6], ["Void", 0.1, 0.06]];
    emit("live", { reading: reading(), busy: busy.map(([name, cpu, gb]) => ({ name, cpu: cpu + Math.random() * 0.4, memory: gb * GB })) });
  };
  setInterval(() => page && tick(), 1000);

  let before = null;
  let scan = 0;
  const calls = {
    get_settings: () => ({ theme: asked.get("theme") ?? "terminal", menu_bar: true, overlay: ["fps", "cpu", "gpu", "memory", "gpu_memory", "battery"], corner: "top-right", screen: "", scanned: !asked.has("first") }),
    set_settings: () => null,
    space: () => [free, total],
    drives: () => [{ name: "Travel SSD", path: "/Volumes/Travel SSD", kind: "External SSD", total: 1000 * GB, free: 388 * GB }],
    progress: () => [Math.round((1.3e6 * (performance.now() - scan)) / 1400), (total - free) * ((performance.now() - scan) / 1400)],
    start_scan: () => ((scan = performance.now()), new Promise((done) => setTimeout(() => done(survey().summary), 1400))),
    survey,
    folder: ({ path }) => (folders[path] ? { path, size: sum(folders[path]), items: folders[path].map((i) => ({ ...i, path: `${path}/${i.name}` })), hidden_count: 0 } : { path, size: 0, hidden_count: 12, items: [file("Part 1.bin", 1.2), file("Part 2.bin", 0.7), file("Notes.pdf", 0.1)].map((i) => ({ ...i, path: `${path}/${i.name}` })) }),
    files: ({ drive, kind }) => {
      const all = drive
        ? [["Coast road master.mov", "videos", 88.1], ["Night market cut 4.mov", "videos", 41.7], ["Library 2024.zip", "zips", 19.2], ["Interview take 3.mov", "videos", 3.4]]
        : [["Graduation raw footage.mov", "videos", 21.4, "Movies"], ["Old laptop backup.zip", "zips", 11.2, "Documents"], ["Photos Library.photoslibrary", "photos", 9.8, "Pictures"], ["ReelStudio-10.9.dmg", "installers", 3.9, "Downloads"], ["Flat tour.mp4", "videos", 1.3, "Downloads"]];
      const items = all.map(([name, k, gb, where], i) => ({ name, kind: k, size: gb * GB, changed: days(200 + i * 190), bundle: false, path: `${drive || "/Users/you"}/${where ? `${where}/` : ""}${name}` }));
      const totals = { all: sum(items) };
      for (const f of items) totals[f.kind] = (totals[f.kind] ?? 0) + f.size;
      const shown = items.filter((f) => kind === "all" || f.kind === kind);
      return { totals, count: shown.length, size: sum(shown), items: shown };
    },
    details: ({ path }) => {
      const name = path.split("/").pop();
      const item = Object.values(folders).flat().find((i) => i.name === name) ?? tips.flatMap((x) => x.items.map((i) => ({ ...i, title: i.name, safety: { temp: "clear", projects: "clear", again: "redownload" }[x.id] ?? "think" }))).find((i) => i.path === path);
      const title = item?.title || name || "This Mac";
      const keep = item?.safety === "keep" || !path;
      return { info: { title, what: info[title] ?? "Files on this pretend Mac.", safety: path ? item?.safety ?? "think" : "keep", if_delete: "It has to be downloaded or made again.", get_back: "", source: item && title !== "Unrecognised" ? "known" : "unknown" }, size: item?.size ?? sum(folders[path] ?? []), newest: now, kinds: [[".mov", 3 * GB], [".json", 1 * GB]], sampled: false, blocked: keep ? "This belongs to macOS or to the whole Mac, so Void leaves it alone." : null };
    },
    running: () => false,
    in_use: () => [],
    remove: ({ paths }) => {
      before = { apps, tips, trash };
      const gone = new Set(paths);
      const all = [...apps.flatMap((a) => a.pieces), ...tips.flatMap((x) => x.items), ...leftovers.flatMap((l) => l.pieces)];
      trash += sum([...new Map(all.filter((p) => gone.has(p.path)).map((p) => [p.path, p])).values()]);
      apps = apps.filter((a) => !gone.has(a.path)).map((a) => ({ ...a, pieces: a.pieces.filter((p) => !gone.has(p.path)) })).map((a) => ({ ...a, size: sum(a.pieces.filter((p) => p.sure)) }));
      const taken = new Set(leftovers.filter((l) => l.pieces.some((p) => gone.has(p.path))).map((l) => l.id));
      tips = tips.map((x) => ({ ...x, items: x.items.filter((i) => !gone.has(i.path) && !taken.has(i.path)) }));
      return { moved: paths, failed: [] };
    },
    put_back: () => (({ apps, tips, trash } = before), 0),
    empty_trash: () => ((free += trash), (trash = 0), null),
    live_now: () => ({ overlay, game }),
    screens: () => [{ id: 1, name: "Built-in display", built_in: true, width: 3024, height: 1964, refresh: 120 }, { id: 2, name: "Studio 27", built_in: false, width: 2560, height: 1440, refresh: 144 }],
    facts: () => ({ chip: "Apple M4 Pro", cores: 14, memory: 24 * 2 ** 30, health: { percent: 93, cycles: 214, holds: 5812, held: 6249 } }),
    watch: ({ page: on }) => {
      if (on && !page) setTimeout(tick, 60);
      page = on;
      return null;
    },
    switch_overlay: ({ on }) => {
      overlay = on;
      const range = (low, average, high) => ({ low, average, high, count: 9 });
      if (!on) game = { playing: false, seconds: 2530, fps: range(61, 112, 131), cpu: range(20, 47, 71), gpu: range(60, 89, 99), temperature: range(60, 77, 88), battery: [41, 64] };
      emit("overlay", on);
      return null;
    },
  };
  window.__TAURI__ = {
    core: { invoke: async (name, args = {}) => calls[name]?.(args) ?? null },
    event: {
      listen: async (name, handler) => {
        (handlers[name] ??= []).push(handler);
        return () => (handlers[name] = handlers[name].filter((h) => h !== handler));
      },
    },
    app: { getVersion: async () => "demo" },
  };
})();
