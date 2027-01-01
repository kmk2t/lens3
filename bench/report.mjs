// Writes the numbers of bench/run.mjs as tables. Each number is [median, lowest, highest].

export function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const half = sorted.length >> 1;
  return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2;
}

const ms = (v) => (v < 10 ? v.toFixed(1) : Math.round(v).toLocaleString("en-US"));
const mb = (v) => `${Math.round(v / 1e6).toLocaleString("en-US")} MB`;
const kb = (v) => `${Math.round(v / 1e3).toLocaleString("en-US")} KB`;
const whole = (v) => v.toLocaleString("en-US");

function table(head, rows) {
  const all = [head, head.map((_, i) => (i ? "---:" : "---")), ...rows];
  return all.map((row) => `| ${row.join(" | ")} |`).join("\n");
}

function nameOf(id, models) {
  const [, name, more] = /^(.*?)(-4x)?$/.exec(id);
  const { what, more: times } = models[name];
  return more ? `… ${times}` : what;
}

export function report(numbers, models) {
  const { first, ...rest } = numbers.models;
  const cells = (all, format, ...whats) =>
    whats.flatMap((what) =>
      ["miru3d", "three"].map((side) => (all[side] ? format(all[side][what][0]) : "–")),
    );
  const rows = (format, ...whats) =>
    Object.entries(rest).map(([id, all]) => [nameOf(id, models), ...cells(all, format, ...whats)]);
  const parts = [
    `${numbers.cpu}, ${numbers.browser.replace(/^/, "Chromium ")}, the median of ${numbers.runs} runs. The first number is miru3d, the second three.js.`,
  ];
  if (first) {
    parts.push(
      "**The first page**",
      table(
        ["", "miru3d", "three.js"],
        [
          ["until the model is there, ms", ...cells(first, ms, "open")],
          ["download, gzip", ...cells(first, kb, "size")],
        ],
      ),
    );
  }
  const open = rows(ms, "open", "blocked");
  const memory = rows(mb, "memory");
  parts.push(
    "**Opening a file**, in ms, and the memory after it",
    table(
      ["", "open", "three.js", "page stands still", "three.js", "memory", "three.js"],
      open.map((row, i) => [...row, ...memory[i].slice(1)]),
    ),
  );
  const frame = rows(ms, "whole", "page");
  const calls = rows(whole, "calls");
  parts.push(
    "**One frame** while the camera turns or the model moves, in ms",
    table(
      ["", "frame", "three.js", "of it the page", "three.js", "WebGL calls", "three.js"],
      frame.map((row, i) => [...row, ...calls[i].slice(1)]),
    ),
  );
  return parts.join("\n\n");
}

/** What changed by a tenth or more, and has no value within the range that was measured before */
export function compare(before, now) {
  const lines = [];
  for (const [id, { miru3d: all }] of Object.entries(now.models)) {
    for (const [what, [value, low, high]] of Object.entries(all)) {
      const old = before.models[id]?.miru3d[what];
      if (!old || (low <= old[2] && high >= old[1])) continue;
      const change = value / old[0] - 1;
      if (Math.abs(change) < 0.1) continue;
      const percent = `${change > 0 ? "+" : ""}${Math.round(change * 100)}%`;
      lines.push(`  ${id} ${what}: ${old[0]} → ${value} (${percent})`);
    }
  }
  return ["Since bench/results.json:", ...(lines.length ? lines : ["  nothing"])].join("\n");
}
