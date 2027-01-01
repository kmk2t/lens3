import { createViewer, modelFiles } from "miru3d";
import importers from "miru3d/importers/all";

// The same model, written by other programs in each of the formats
const FILES = import.meta.glob<string>(
  ["../../../fixtures/tube.*", "!../../../fixtures/tube.{blend,usdc}"],
  { query: "?url", import: "default", eager: true },
);

const get = <E extends HTMLElement>(selector: string) => document.querySelector(selector) as E;
const form = get<HTMLFormElement>("form");
const viewer = await createViewer(get<HTMLCanvasElement>("canvas"), {
  importers,
  shadows: {},
  camera: { yaw: 0.5, pitch: 0.3 },
});

const fetched = async (name: string) => {
  const response = await fetch(FILES[`../../../fixtures/${name}`] ?? "");
  return new File([await response.blob()], name);
};

async function show(): Promise<void> {
  const chosen = form.querySelector<HTMLInputElement>(":checked");
  if (!chosen) return;
  const name = chosen.value;
  // Some of them have their colors in an image, and the OBJ has them in an MTL.
  const files = [name, "tube.mtl", "tube.png"].map(fetched);
  const model = modelFiles(await Promise.all(files), { main: name });
  if (!chosen.checked) return;
  const info = await viewer.load(model);

  get("#file").textContent = name;
  get("#format").textContent = info.format;
  get("#importer").textContent = chosen.dataset.importer ?? "";
  get("#size").textContent = `${(info.size / 1024).toFixed(1)} KB`;
  get("#shape").textContent = `${info.triangles} / ${info.points} / ${info.bones}`;
}

// A choice that comes while a model loads ends that load.
const ended = (error: Error) => {
  if (error.name !== "AbortError") throw error;
};
form.onchange = () => show().catch(ended);
await show().catch(ended);
