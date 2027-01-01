import { defineConfig } from "@playwright/test";

// The built page, in a folder of its server as on GitHub Pages
const port = Number(process.env.MIRU3D_TEST_PORT ?? 5396);

export default defineConfig({
  testDir: "tests",
  outputDir: "../.artifacts/demo-tests",
  workers: 2,
  fullyParallel: true,
  timeout: 30_000,
  use: { baseURL: `http://localhost:${port}/miru3d/`, locale: "en-US" },
  projects: [
    {
      name: "chromium",
      use: {
        browserName: "chromium",
        launchOptions: { args: ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"] },
      },
    },
    { name: "webkit", use: { browserName: "webkit" } },
  ],
  webServer: {
    command: `bun run build --logLevel warn && bun run preview --base /miru3d/ --port ${port} --strictPort`,
    url: `http://localhost:${port}/miru3d/`,
    reuseExistingServer: false,
  },
});
