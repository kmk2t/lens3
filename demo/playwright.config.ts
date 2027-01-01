import { defineConfig } from "@playwright/test";

const port = Number(process.env.MIRU3D_TEST_PORT ?? 5396);

export default defineConfig({
  testDir: "tests",
  outputDir: "../.artifacts/demo-tests",
  workers: 2,
  fullyParallel: true,
  // The first page of a browser may need half of it, before its first model is there.
  timeout: 60_000,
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
