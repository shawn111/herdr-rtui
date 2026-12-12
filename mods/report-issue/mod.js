// report-issue — press the button, file a useful bug report
// (issues #38, #49). [ Report issue ] copies the prefilled
// issue URL (diagnostics included) and opens it in your
// browser; [ Copy diagnostics ] copies just the markdown.
// Host bindings: herdr.reportIssue() {markdown, url},
// herdr.copyText() (OSC 52), herdr.openUrl() (https only).
// Nothing is sent automatically — you review and submit.
// Run: herdr-rtui --mod mods/report-issue/mod.js
// Layout: layouts/report-issue.json (mods/layout-report-issue)
// Hotkey: prefix+i (ctrl+b then i) in this mod / legacy-hotkeys.
import { source, live, terminals, changelog, action,
         copyText, openUrl, reportIssue } from "herdr";
import { v_flex, h_flex, div, text, paragraph, button } from "ratatui-shell";

export const hotkeys = { "prefix+i": "report_open" };

let status = "Nothing sent yet. Press [ Report issue ] when ready.";
let showPrivacy = false;

function report() {
  const r = reportIssue();
  return {
    markdown: r.markdown || "",
    url: r.url || "https://github.com/shawn111/herdr-rtui/issues/new",
  };
}

action("report_open", () => {
  const { url } = report();
  copyText(url);
  openUrl(url);
  status = "Copied prefilled issue URL + opening browser — review, add what happened, submit.";
});
action("report_copy_diagnostics", () => {
  copyText(report().markdown);
  status = "Diagnostics copied — paste into a new issue.";
});
action("report_toggle_privacy", () => { showPrivacy = !showPrivacy; });

function version() {
  const entries = changelog();
  const current = entries.find((e) => e.current) || entries[0];
  return current ? current.version : "unknown";
}

export default () => v_flex([
  text("Report an issue", { bold: true }),
  div([
    text("version:   herdr-rtui " + version()),
    text("status:    " + (live() ? "hc connected (real terminals)" : "demo (no live hc)")),
    text("source:    " + source()),
    text("terminals: " + terminals().length),
  ], { title: " this session ", padding: 0, weight: 3 }),
  h_flex([
    button("[ Report issue ]", "report_open"),
    button("[ Copy diagnostics ]", "report_copy_diagnostics"),
    button(showPrivacy ? "Hide privacy note" : "What is collected?", "report_toggle_privacy"),
  ], { gap: 2 }),
  paragraph(status, { bold: true }),
  paragraph("Or press prefix+i (ctrl+b, then i). CLI equivalent: herdr-rtui --report-issue"),
  showPrivacy
    ? paragraph("Diagnostics contain only: version, OS/arch, hc " +
        "connected-or-demo reason, socket candidates tried, " +
        "config summary, mod path, terminal count. No terminal " +
        "contents, no environment variables, no secrets. " +
        "Review before posting — you submit it yourself.")
    : paragraph("The button copies a prefilled issue URL and opens " +
        "it in your browser. Add what you did, expected, and saw, " +
        "then submit. A --snapshot frame helps for layout bugs."),
], { gap: 1 });
