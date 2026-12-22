import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { readdirSync, readFileSync } from "node:fs";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

// dist/ is kept in git. This records which sources it was built from; the Rust
// test `built_interface_is_current` computes the same number.
function sourceHash() {
  const files = readdirSync("src", { recursive: true, encoding: "utf8" })
    .map((name) => "src/" + name.replaceAll("\\", "/"))
    .filter((name) => /\.(tsx?|css)$/.test(name) && !name.endsWith(".test.ts"));
  files.push("index.html", "package-lock.json", "vite.config.ts");
  let hash = 0xcbf29ce484222325n;
  for (const name of files.sort()) {
    for (const byte of Buffer.concat([Buffer.from(name), readFileSync(name)])) {
      if (byte === 13) continue;
      hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
    }
  }
  return hash.toString(16).padStart(16, "0");
}
const recordSource: Plugin = {
  name: "record-source",
  apply: "build",
  generateBundle() {
    this.emitFile({ type: "asset", fileName: "source.txt", source: sourceHash() + "\n" });
  },
};

export default defineConfig({
  plugins: [react(), tailwindcss(), recordSource],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1" },
  build: { target: "safari16", chunkSizeWarningLimit: 1200 },
  test: { include: ["src/**/*.test.ts"] },
});
