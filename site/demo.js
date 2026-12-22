// The "try one" demo. The answers match the app's own rules in engine/src/know.rs.
const folders = {
  office: ["UBF8T346G9.Office", "Microsoft Office data", "~/Library/Group Containers/UBF8T346G9.Office", "check first",
    "Shared Office files, including Outlook mail saved on this Mac.", "Local-only mail and settings can be lost.", "From your account, if it was synced."],
  backup: ["MobileSync", "iPhone and iPad backups", "~/Library/Application Support/MobileSync", "check first",
    "Full backups of your devices, made by Finder.", "If it's the only backup of an old phone, it's gone for good.", "Only by backing up the device again."],
  derived: ["DerivedData", "Xcode build leftovers", "~/Library/Developer/Xcode/DerivedData", "safe to clear",
    "Temporary build output.", "Next build is slower.", "Automatic."],
  docker: ["com.docker.docker", "Docker's virtual disk", "~/Library/Containers/com.docker.docker", "check first",
    "One big file holding all your images, containers and databases.", "Every container and database inside is gone.", "Only rebuild. Data is lost."],
  ollama: [".ollama", "Ollama AI models", "~/.ollama", "re-downloads",
    "AI models downloaded to run on your Mac. Each is several GB.", "Models stop working until downloaded again. Ones you built yourself are lost.", "ollama pull <name>"],
  temp: ["var/folders", "macOS temp files", "/private/var/folders", "leave it",
    "Scratch space for running apps. The random names are on purpose.", "Apps can misbehave. macOS cleans it itself.", "A restart clears much of it."],
  stranger: ["GHZXY", "Unrecognised", "~/Library/Application Support/GHZXY", "not sure",
    "No installed app matches this. It may be a leftover, or belong to a command-line tool.", "Unknown. Check the contents first.", "Only from a backup."],
};
// What each answer means, in the app's words.
const says = {
  "safe to clear": "It comes back by itself.",
  "re-downloads": "You'd have to download or install it again.",
  "check first": "It may hold your own files or settings.",
  "leave it": "Your Mac or your apps need it.",
  "not sure": "Void doesn't recognise it. Look inside before touching it.",
};
const byId = (id) => document.getElementById(id);
const still = matchMedia("(prefers-reduced-motion: reduce)");
let turn = 0;

// Letters settle from left to right, like a name being worked out.
function decode(text) {
  const mine = ++turn;
  const target = byId("name");
  if (still.matches) return (target.textContent = text);
  const glyphs = "#%&/\\<>[]{}01";
  const started = performance.now();
  const step = (now) => {
    if (mine !== turn) return;
    const done = Math.floor(((now - started) / 450) * text.length);
    target.textContent = [...text].map((c, i) => (i < done ? c : glyphs[Math.floor(Math.random() * glyphs.length)])).join("");
    if (done < text.length) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

byId("folders").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  const [name, title, path, tag, what, gone, back] = folders[button.dataset.id];
  const size = button.querySelector("b").textContent;
  for (const b of byId("folders").querySelectorAll("button")) b.setAttribute("aria-pressed", b === button);
  for (const [id, value] of Object.entries({ title, path, size, what, gone, back, tag, says: says[tag] })) byId(id).textContent = value;
  byId("verdict").dataset.answer = tag;
  decode(name);
});

decode(byId("name").textContent);
