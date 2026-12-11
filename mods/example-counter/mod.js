// example-counter — View class click counter.
// Shows: herdr-app View subclass, init/render(cx), fluent
// .on_click(fn) handlers, cx.notify() re-render, state kept
// across host refreshes. Click +1 / -1 / reset.
// Run: cargo run -p herdr-rtui -- --mod mods/example-counter/mod.js
import { View, div } from "gpui-kit";
import { v_flex, h_flex, Button } from "gpui-base";
import { theme } from "herdr";

export default class CounterExample extends View {
  init(props, cx) {
    this.count = 0;
    this.clicks = 0;
  }

  bump(cx, delta) {
    this.count += delta;
    this.clicks++;
    cx.notify();
  }

  render(cx) {
    const t = theme();
    const btn = (id, label, delta) =>
      Button.new(id).px(12).py(6).bg(t.raised)
        .on_click((_e, cx) => this.bump(cx, delta))
        .child(label);
    return v_flex().p(16).gap(12).bg(t.background)
      .child(div().font_semibold().text_size(16)
        .text_color(t.foreground).child("counter"))
      .child(div().text_size(24)
        .text_color(this.count < 0 ? t.blocked : t.accent)
        .child(String(this.count)))
      .child(div().text_size(12).text_color(t.muted)
        .child(this.clicks + " click(s) this session"))
      .child(h_flex().gap(8)
        .child(btn("counter-dec", "-1", -1))
        .child(btn("counter-inc", "+1", 1))
        .child(Button.new("counter-reset").px(12).py(6).bg(t.raised)
          .on_click((_e, cx) => { this.count = 0; this.clicks++; cx.notify(); })
          .child("reset")));
  }
}
