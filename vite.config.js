import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig, lazyPlugins } from "vite-plus";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  envPrefix: ["VITE_", "IS_"],
  plugins: lazyPlugins(() => [sveltekit(), tailwindcss()]),
  build: {
    sourcemap: false,
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
    proxy: {
      "^/(auth|audit-logs|connections|folders|queues|tabs|users|roles|workspaces|health)(/|\\?|$)": {
        target: "http://127.0.0.1:3000",
        changeOrigin: true,
      },
    },
  },
}));
