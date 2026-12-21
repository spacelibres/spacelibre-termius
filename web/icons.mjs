import { writeFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";
import { brand, presets } from "../scripts/brand.mjs";
presets.forEach(({ colors }, i) => {
  for (const dark of [false, true]) {
    for (const file of ["icon", "horizontal"]) {
      writeFileSync(
        "web/dist/" + file + "-" + i + "-" + (dark ? "dark" : "light") + ".svg",
        brand(file, dark, colors),
      );
    }
    const image = new Resvg(brand("icon", dark, colors), {
      fitTo: { mode: "width", value: 64 },
      background: dark ? colors.deep : colors.card,
    });
    writeFileSync(
      "web/dist/icon-" + i + "-" + (dark ? "dark" : "light") + ".png",
      image.render().asPng(),
    );
  }
});
const { colors } = presets[0];
const svg = brand("icon", false);
const icons = [192, 512].map((width) => {
  const src = "/app-" + width + ".png";
  writeFileSync(
    "web/dist" + src,
    new Resvg(svg, {
      fitTo: { mode: "width", value: width },
      background: colors.card,
    })
      .render()
      .asPng(),
  );
  return { src, sizes: width + "x" + width, type: "image/png" };
});
writeFileSync(
  "web/dist/app.webmanifest",
  JSON.stringify({
    name: "spacelibre SSH Web",
    short_name: "spacelibre SSH",
    id: "/",
    start_url: "/",
    display: "standalone",
    theme_color: colors.deep,
    background_color: colors.surface,
    icons,
  }),
);
