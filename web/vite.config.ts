import { defineConfig } from "vite";
import pkg from "../package.json" with { type: "json" };
export default defineConfig({
  root: "web",
  define: { __VERSION__: JSON.stringify(pkg.version) },
  build: { assetsInlineLimit: 0 },
});
