import { defineConfig } from "vite";
import pkg from "./package.json" with { type: "json" };
export default defineConfig({
  define: { __VERSION__: JSON.stringify(pkg.version) },
  build: {
    modulePreload: { polyfill: false },
    assetsInlineLimit: 0,
    rolldownOptions: {
      output: {
        entryFileNames: "app.js",
        assetFileNames: "app[extname]",
        chunkFileNames: "locales/[name].js",
      },
    },
  },
});
