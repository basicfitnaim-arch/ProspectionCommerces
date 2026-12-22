import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  base: "./",
  clearScreen: false,
  server: { fs: { allow: [".."] }, host: "127.0.0.1", port: 5173, strictPort: true },
  // WebView2 et WKWebView récents seulement : `linear()`, `:has()`, `inert`.
  build: { target: ["chrome120", "safari17.2"], assetsInlineLimit: 0, reportCompressedSize: false },
});
