// example-theme — theme/color palette showcase.
// Shows: herdr-app compat fluent style (gpui-kit/gpui-base),
// theme() tokens rendered as cell colors, pixel->cell mapping.
// Try: cargo run -p herdr-rtui -- --theme ink --mod mods/example-theme/mod.js
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, platform } from "herdr";

const TOKENS = ["background", "surface", "raised", "selected", "border",
  "foreground", "muted", "dim", "accent", "working", "blocked",
  "done", "idle"];

export default class ThemeExample extends View {
  render(cx) {
    const t = theme();
    const swatches = TOKENS.map((name) =>
      h_flex().gap(8).items_center()
        .child(div().size(16).bg(t[name]).child("  "))
        .child(div().flex_1().text_color(t.foreground).child(name))
        .child(div().text_size(12).text_color(t.muted).child(t[name])));
    return v_flex().p(16).gap(8).bg(t.background)
      .child(div().font_semibold().text_size(16)
        .text_color(t.foreground)
        .child("theme tokens (" + platform() + ")"))
      .child(div().text_size(12).text_color(t.muted)
        .child("same token names as herdr-app theme()"))
      .children(swatches)
      .child(div().text_color(t.accent)
        .child("accent text on background"));
  }
}
