// What the switches stand for, as options of the viewer, and the code that has the same options.
import type { ViewerOptions } from "miru3d";

export type Light = "day" | "studio" | "evening" | "plain";
export interface Look {
  light: Light;
  shadows: boolean;
  tone: boolean;
  exposure: number;
}

/** The light of each place. Its shadows are there only while their switch is on. */
const PLACES: Record<Light, Pick<ViewerOptions, "environment" | "lights" | "shadows">> = {
  // A high sun at the right, and the blue of the sky from everywhere else
  day: {
    environment: { intensity: 0.5 },
    lights: {
      sky: { color: 0xd9eeff, intensity: 1.2 },
      ground: { color: 0xffe2b8, intensity: 1.2 },
      suns: [
        { color: 0xfff0d4, intensity: 2.4, from: [3, 7, 4.5] },
        { color: 0xcfe4ff, intensity: 0.45, from: [-4, 3, 6] },
      ],
    },
    shadows: { blur: 0.03 },
  },
  // Large soft lamps above and at the left
  studio: {
    environment: {
      color: 0xb0acaa,
      panels: [
        { at: [0, 6, 1], size: [7, 5], intensity: 4 },
        { at: [-6, 2, 3], size: [3, 6], intensity: 3 },
      ],
    },
    lights: { suns: [{ intensity: 0.9, from: [-1, 7, 1.5] }] },
    shadows: { blur: 0.09, floor: { opacity: 0.35 } },
  },
  // A low sun from behind at the left
  evening: {
    environment: {
      color: 0x8f86b8,
      panels: [
        { at: [-5, 2.5, -4], size: [5, 4], color: 0xffa25e, intensity: 7 },
        { at: [5, 3, 4], size: [5, 4], color: 0xc4ccff, intensity: 3 },
      ],
    },
    lights: {
      suns: [
        { color: 0xffab66, intensity: 2.6, from: [-4.5, 3.5, -1.5] },
        { color: 0xffe6d6, intensity: 0.9, from: [2, 3, 6] },
      ],
    },
    shadows: { blur: 0.03 },
  },
  plain: { shadows: {} },
};

/** Only what is not the default, so that the code is as short as it can be */
export function optionsOf({ light, shadows, tone, exposure }: Look): ViewerOptions {
  const { shadows: shadow, ...place } = PLACES[light];
  return {
    ...place,
    ...(shadows && { shadows: shadow }),
    ...(tone && { toneMapping: exposure === 1 ? {} : { exposure } }),
  };
}

/** What the importers of miru3d are called, by the end of the name of a file */
const IMPORTERS: [RegExp, string][] = [
  [/\.(obj|stl|ply)$/i, "mesh"],
  [/\.(splat|spz)$/i, "splat"],
  [/\.fbx$/i, "fbx"],
  [/\.usd[acz]?$/i, "usd"],
  [/\.dae$/i, "dae"],
  [/\.3mf$/i, "3mf"],
  [/\.3ds$/i, "3ds"],
  [/\.bvh$/i, "bvh"],
  [/\.vox$/i, "vox"],
  [/\.pm[xd]$/i, "mmd"],
  [/\.(pcd|xyz)$/i, "points"],
  [/\.off$/i, "off"],
  [/\.amf$/i, "amf"],
  [/\.(wrl|wrz|vrml|x3dv?z?)$/i, "x3d"],
  [/\.abc$/i, "abc"],
];

/** A value as it is written in code. Numbers with the name `color` are colors. */
function write(value: unknown, indent: string, key = ""): string {
  if (typeof value === "number")
    return key === "color" ? `0x${value.toString(16).padStart(6, "0")}` : `${value}`;
  const list = Array.isArray(value);
  const parts = Object.entries(value as object).map(([name, v]) =>
    list ? write(v, `${indent}  `) : `${name}: ${write(v, `${indent}  `, name)}`,
  );
  const [start, end] = list ? "[]" : "{}";
  const space = list || parts.length === 0 ? "" : " ";
  const line = `${start}${space}${parts.join(", ")}${space}${end}`;
  if (indent.length + key.length + line.length < 48) return line;
  return `${start}\n${parts.map((part) => `${indent}  ${part},\n`).join("")}${indent}${end}`;
}

/** The code of a page that shows this model in this way */
export function codeOf(look: Look, file: string, splats: boolean): string {
  const found = IMPORTERS.find(([end]) => end.test(file))?.[1];
  const importer = found === "mesh" && splats ? "splat" : found;
  // A name cannot start with a number.
  const name = importer?.replace(/^(\d)(.*)/, "$2$1");
  const options = Object.entries(optionsOf(look)).map(
    ([key, value]) => `  ${key}: ${write(value, "  ", key)},\n`,
  );
  if (name) options.unshift(`  importers: [${name}],\n`);
  const canvas = 'document.querySelector("canvas")';
  return [
    'import { createViewer } from "miru3d";\n',
    ...(name ? [`import ${name} from "miru3d/importers/${importer}";\n`] : []),
    "\n",
    options.length
      ? `const canvas = ${canvas};\nconst viewer = await createViewer(canvas, {\n${options.join("")}});\n`
      : `const viewer = await createViewer(${canvas});\n`,
    `await viewer.load(${JSON.stringify(file)});`,
  ].join("");
}

/** Puts code on the page, with its words in colors. Lines that were not there before get `new`. */
export function showCode(to: HTMLElement, code: string) {
  const before = new Set([...to.children].map((line) => line.textContent));
  const first = before.size === 0;
  to.replaceChildren(
    ...code.split("\n").map((text) => {
      const line = document.createElement("span");
      line.className = first || !text || before.has(`${text}\n`) ? "line" : "line new";
      for (const part of text.split(
        /("(?:[^"\\]|\\.)*"|\b(?:import|from|const|await)\b(?!:)|\b\d[\w.]*)/,
      )) {
        const kind = /^"/.test(part) ? "string" : /^\d/.test(part) ? "number" : "word";
        if (!/^("|\d|(import|from|const|await)$)/.test(part)) line.append(part);
        else
          line.append(
            Object.assign(document.createElement("i"), { className: kind, textContent: part }),
          );
      }
      line.append("\n");
      return line;
    }),
  );
}
