import { defineConfig, type Project } from "@playwright/test";

// The built pages, with the policy of the app: code from text and other servers are refused.
const viewer = Number(process.env.LENS3_TEST_PORT ?? 5391);
const app = viewer + 1;
// A page with the package for npm, as Vite builds it. The one of `vite dev` is at the next port.
const pack = viewer + 2;
const preview = (config: string, port: number) => ({
  command: `vite build -c ${config} --logLevel warn && vite preview -c ${config} --port ${port} --strictPort`,
  port,
  reuseExistingServer: false,
});

const chromium: Project["use"] = {
  browserName: "chromium",
  launchOptions: { args: ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"] },
};
const webkit: Project["use"] = { browserName: "webkit" };

export default defineConfig({
  testDir: "tests",
  outputDir: ".artifacts/tests",
  workers: 2,
  fullyParallel: true,
  timeout: 20_000,
  // WebKit is what the Mac app shows the page with.
  projects: Object.entries({ chromium, webkit }).flatMap(([name, browser]) => [
    {
      name: `viewer ${name}`,
      testMatch: "viewer.spec.ts",
      use: { ...browser, baseURL: `http://localhost:${viewer}` },
    },
    {
      name: `app ${name}`,
      testMatch: ["app.spec.ts", "edit.spec.ts"],
      use: { ...browser, baseURL: `http://localhost:${app}` },
    },
    ...Object.entries({ package: pack, "package dev": pack + 1 }).map(([what, port]) => ({
      name: `${what} ${name}`,
      testMatch: "package.spec.ts",
      use: { ...browser, baseURL: `http://localhost:${port}` },
    })),
  ]),
  webServer: [
    preview("tests/viewer/vite.config.ts", viewer),
    preview("packages/app/vite.config.ts", app),
    {
      command: `node scripts/build-package.mjs --light && node scripts/try-package.mjs --light --serve ${pack}`,
      port: pack,
      reuseExistingServer: false,
      // So that it can delete its project
      gracefulShutdown: { signal: "SIGTERM", timeout: 5000 },
    },
  ],
});
