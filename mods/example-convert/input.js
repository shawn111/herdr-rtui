// Fixture herdr-app-style mod for convert-mod: deliberately
// mixes supported, approximated, and not-supported APIs so the
// conversion report has something in every group. Convert with:
//   cargo run -p convert-mod -- mods/example-convert/input.js \
//     -o /tmp/converted.js   (exit code 2: unsupported findings)
// The converted output loads in herdr-rtui (--check), because
// unsupported calls are commented out / removed with
// TODO(convert-mod) markers, never silently dropped.
import { View, div, image } from "gpui-kit";
import { v_flex, Button } from "gpui-base";
import { agents, theme, exec, notify } from "herdr";

export default class ConvertFixture extends View {
  render(cx) {
    return v_flex()
      .p(16)
      .gap(12)
      .bg(theme().background)
      .child(div().font_semibold().text_color(theme().foreground)
        .child("agents: " + agents().length))
      .child(image("icons/agent.svg").w(18).h(18))
      .child(
        Button.new("go")
          .px(12)
          .py(6)
          .rounded(6)
          .cursor_pointer()
          .hover((s) => s.bg(theme().hover))
          .on_click(async (_e, cx) => {
            await exec("ls", []);
            notify({ title: "done" });
            cx.notify();
          })
          .child("Go"),
      );
  }
}
