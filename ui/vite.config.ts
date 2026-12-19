import { defineConfig } from "vite";
import solid from "vite-plugin-solid";
import { transform } from "../scripts/i18n.cjs";
import { ribbonIndex, FILE as RIBBON } from "../scripts/ribbonindex.cjs";

export default defineConfig({
  // Languages: the window's English text goes through t() (scripts/i18n.cjs), so it shows in the chosen language.
  plugins: [{ name: "datum-i18n", enforce: "pre", transform: (code: string, id: string) => { const r = /[\\/]ui[\\/]src[\\/][^\\/]+\.tsx$/.test(id) ? transform(id, code) : null; return r ? { code: r, map: null } : null; } },
    // Tell Me's index of the ribbon (scripts/ribbonindex.cjs), read from ribbon.tsx when the window is built.
    { name: "datum-ribbon-index", resolveId: (id: string) => (id === "virtual:ribbon-index" ? "\0ribbon-index" : null),
      load(this: { addWatchFile: (f: string) => void }, id: string) { if (id !== "\0ribbon-index") return null; this.addWatchFile(RIBBON); return `export default ${JSON.stringify(ribbonIndex())};`; } },
    solid()],
  base: "./",
  // Flags stay separate files (loaded only when shown), never inlined into the scripts.
  build: { outDir: "dist", emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 900, assetsInlineLimit: (f: string) => (f.includes("flag-icons") ? false : undefined) },
});
