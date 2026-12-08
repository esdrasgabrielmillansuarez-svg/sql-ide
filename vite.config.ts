import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  worker: {
    format: "es",
  },
  build: {
    // Monaco se empaqueta con la app y se carga desde disco (no por red),
    // así que su tamaño no penaliza el arranque como en una web.
    chunkSizeWarningLimit: 4000,
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
