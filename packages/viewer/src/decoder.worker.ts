// Runs the two decoders that few models need. Each one is loaded when the first job for it comes.
import initDraco, { decode } from "../pkg/miru3d_draco.js";
import BASIS, { type Basis } from "../vendor/basis/basis_transcoder.js";
import type { Answer, Job } from "./decoder.ts";

const basisWasm = new URL("../vendor/basis/basis_transcoder.wasm", import.meta.url);
const RGBA32 = 13;

let draco: Promise<unknown> | undefined;
let basis: Promise<Basis> | undefined;

async function loadBasis(): Promise<Basis> {
  const res = await fetch(basisWasm);
  if (!res.ok) throw new Error(`${res.status}`);
  const module = await BASIS({ wasmBinary: await res.arrayBuffer() });
  module.initializeBasis();
  return module;
}

async function run(job: Job): Promise<Answer> {
  try {
    if (job.kind === "draco") draco ??= initDraco();
    else basis ??= loadBasis();
    await draco;
    await basis;
  } catch (e) {
    const name = job.kind === "draco" ? "Draco" : "KTX2";
    return { part: `${name}: ${e instanceof Error ? e.message : e}` };
  }
  if (job.kind === "draco") {
    const mesh = decode(job.data, job.attributes);
    const { points } = mesh;
    const [indices, values] = [mesh.take_indices(), mesh.take_values()];
    mesh.free();
    return { points, indices, values };
  }
  return job.kind === "ktx2" && basis ? transcode(await basis, job.data, job.max) : {};
}

function transcode({ KTX2File }: Basis, data: Uint8Array, max: number): Answer {
  const file = new KTX2File(data);
  try {
    if (!file.isValid()) throw new Error("this is not a KTX2 image");
    const [width, height] = [file.getWidth(), file.getHeight()];
    // The largest of the sizes in the file that the GPU takes
    let level = 0;
    while (Math.max(width, height) >> level > max) level += 1;
    if (level >= Math.max(1, file.getLevels())) throw new Error("the image is too large");
    if (!file.startTranscoding()) throw new Error("the image cannot be decoded");
    const pixels = new Uint8Array(file.getImageTranscodedSizeInBytes(level, 0, 0, RGBA32));
    if (!file.transcodeImage(pixels, level, 0, 0, RGBA32, 0, -1, -1)) {
      throw new Error("the image cannot be decoded");
    }
    const at = [Math.max(1, width >> level), Math.max(1, height >> level)] as const;
    return { width, height, at, pixels };
  } finally {
    file.close();
    file.delete();
  }
}

self.onmessage = async ({ data }: MessageEvent<{ id: number; job: Job }>) => {
  const answer = await run(data.job).catch(
    (e: unknown): Answer => ({ error: e instanceof Error ? e.message : String(e) }),
  );
  const transfer = Object.values(answer).filter((v) => ArrayBuffer.isView(v));
  self.postMessage({ id: data.id, answer }, { transfer: transfer.map((v) => v.buffer) });
};
