// Helper module for mods/example-imports/mod.js — imported via a
// relative path, and itself importing builders herdr-app style
// ("gpui-kit" is an alias for the ratatui-shell builders here).
import { text } from "gpui-kit";

export const heading = (s) => text("herdr-rtui imports — " + s);

export const terminalRows = (terminals) =>
  terminals.map((t) => [t.label, t.detail]);
