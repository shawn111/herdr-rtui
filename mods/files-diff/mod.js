// files-diff — file browser + git diff for the selected
// terminal's working directory (click a terminal in herdr-app
// and you see its files/diff; here the sidebar selection does
// the same). Shows: herdr.workdir() (selected terminal cwd,
// or process cwd labelled as such; demo fixture in --demo),
// herdr.files() / readFile() (read-only, path-guarded, capped),
// herdr.gitStatus() / gitDiff() (+/- coloured), named actions
// for click select, preview/diff toggle.
// Click a file or directory; prefix+d toggles diff, prefix+u
// goes up a directory (prefix is ctrl+b by default).
// Run: cargo run -p herdr-rtui -- --mod mods/files-diff/mod.js
import { workdir, files, readFile, gitStatus, gitDiff, action, theme, selected, live } from "herdr";
import { v_flex, h_flex, div, text, paragraph, button } from "ratatui-shell";

let dir = ".";          // directory being listed, workdir-relative
let picked = null;      // selected file path, workdir-relative
let mode = "diff";      // "diff" | "preview"
let error = "";

action("files_toggle", () => { mode = mode === "diff" ? "preview" : "diff"; });
action("files_up", () => {
  const parts = dir.split("/").filter((p) => p && p !== ".");
  parts.pop();
  dir = parts.length ? parts.join("/") : ".";
});
export const hotkeys = {
  "prefix+d": "files_toggle",
  "prefix+u": "files_up",
};

function tryCall(fn, fallback) {
  try { error = ""; return fn(); }
  catch (e) { error = String(e && e.message || e); return fallback; }
}

export default function render() {
  const t = theme();
  const wd = tryCall(() => workdir(), { path: "?", source: "?", demo: false });
  const status = tryCall(() => gitStatus(), { branch: null, entries: [] });
  const entries = tryCall(() => files(dir), []);
  const changed = new Map((status.entries || []).map((e) => [e.path, e.status]));

  // Default pick: first changed file, else first file listed.
  if (!picked) {
    const firstChanged = (status.entries || []).find((e) => e.status !== "??");
    const firstFile = entries.find((e) => !e.is_dir);
    picked = (firstChanged && firstChanged.path)
      || (firstFile && firstFile.path) || null;
    if (!firstChanged) mode = "preview";
  }

  // (Re)register click actions for the current listing.
  for (const e of entries) {
    action("files_pick:" + e.path, () => {
      if (e.is_dir) { dir = e.path; }
      else { picked = e.path; }
    });
  }

  const fileButtons = entries.slice(0, 18).map((e) => {
    const mark = changed.has(e.path) ? changed.get(e.path).trim() || "M" : "";
    const label = (e.path === picked ? ">" : " ")
      + (mark ? mark + " " : "") + e.name + (e.is_dir ? "/" : "");
    return button(label, "files_pick:" + e.path, { weight: 1 });
  });
  if (!fileButtons.length) fileButtons.push(text("(no files)", { fg: t.muted }));

  let right;
  if (!picked) {
    right = [paragraph("pick a file", { fg: t.muted })];
  } else if (mode === "diff") {
    const diff = tryCall(() => gitDiff(picked), { lines: [] });
    if (!diff.lines.length) {
      right = [paragraph(
        "no unstaged diff for " + picked
        + (changed.get(picked) === "??" ? " (untracked)" : "")
        + " — toggle to preview", { fg: t.muted })];
    } else {
      const color = { add: t.working, del: t.blocked, hunk: t.done,
                      meta: t.muted, context: t.foreground };
      right = diff.lines.slice(0, 24).map((l) =>
        text(l.text || " ", { fg: color[l.kind] || t.foreground }));
      if (diff.truncated) right.push(text("… truncated", { fg: t.muted }));
    }
  } else {
    const file = tryCall(() => readFile(picked), { text: "", truncated: false });
    right = [paragraph(file.text || "(empty)")];
    if (file.truncated) right.push(text("… truncated at 64 KiB", { fg: t.muted }));
  }

  const branch = status.branch ? "git: " + status.branch : "git: (no repo)";
  const changedCount = (status.entries || []).length;
  return v_flex([
    text("files + git diff · " + branch + " · " + changedCount + " changed"
      + (status.error ? " · " + status.error : ""),
      { bold: true, fg: t.accent }),
    paragraph(
      (selected() ? selected() + " · " : "")
      + wd.path + " (" + wd.source + ")"
      + (live() ? "" : " · DEMO"), { fg: t.muted }),
    h_flex([
      div(fileButtons, {
        title: " " + (dir === "." ? wd.path : dir) + " ",
        padding: 1, weight: 3,
      }),
      div(right, {
        title: " " + (picked || "—") + " · " + mode + " ",
        padding: 1, weight: 5,
      }),
    ], { gap: 1, weight: 24 }),
    h_flex([
      button(mode === "diff" ? "[diff] preview" : "diff [preview]",
        "files_toggle"),
      button("up (prefix+u)", "files_up"),
      button("Refresh (r)", "refresh"),
    ], { gap: 2 }),
    text(error ? "error: " + error
      : "click file/dir · prefix+d diff/preview · prefix+u up",
      { fg: error ? t.blocked : t.muted }),
  ], { gap: 1 });
}
