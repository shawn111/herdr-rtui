// Example herdr-app-style mod, running in herdr-rtui through
// the gpui-shell compatibility layer. Written the way a
// herdr-app mod is written (verified against herdrdev/herdr-app
// api/herdr.d.ts + api/gpui-kit.d.ts and defaults/mods/toast):
// subclass View, default-export it, render(cx) returns a fluent
// element chain, string children are text, pixel styles chain.
//
// In herdr-rtui: v_flex/h_flex/div fluent chains, .child(),
// .gap(px)/.px(px) pixel->cell mapping, .bg/.text_color hex
// colors, .font_semibold(), .flex_1(), .when(), .on_click(fn)
// with cx.notify() re-render, agents()/spaces()/theme()/
// platform() compat mappings all work. Hover, cursor, rounded
// corners etc. are no-ops in cells (see README compat section
// and the convert-mod report for the full list).
import { View, div } from "gpui-kit";
import { v_flex, h_flex, Button } from "gpui-base";
import { agents, spaces, theme, platform } from "herdr";

export default class CompatExample extends View {
  init(props, cx) {
    this.clicks = 0;
  }

  render(cx) {
    const t = theme();
    const rows = agents().map((a) =>
      h_flex()
        .gap(8)
        .items_center()
        .child(div().size(8).rounded(4).flex_none()
          .bg(a.status === "blocked" ? t.blocked : t.working))
        .child(div().flex_1().truncate()
          .text_color(t.foreground)
          .child(a.title))
        .child(div().text_size(12).text_color(t.muted).child(a.status)),
    );
    return v_flex()
      .p(16)
      .gap(12)
      .bg(t.background)
      .child(div().font_semibold().text_size(16)
        .text_color(t.foreground)
        .child("herdr-app style, in cells (" + platform() + ")"))
      .child(div().text_size(12).text_color(t.muted)
        .child(spaces().length + " space(s), " + agents().length
          + " agent(s), clicks: " + this.clicks))
      .children(rows)
      .when(rows.length === 0, (el) =>
        el.child(div().text_color(t.muted).child("no agents")))
      .child(
        Button.new("compat-count")
          .px(12)
          .py(6)
          .rounded(6)
          .bg(t.raised)
          .cursor_pointer()
          .hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.clicks++; cx.notify(); })
          .child("Count (click me)"),
      );
  }
}
