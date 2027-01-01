// Stands in for an importer in the Mac app, which has Blender turn the file into a GLB. Ending this
// worker ends the request, and with it Blender.
import type { FromWorker, ToWorker } from "miru3d";
import { elsewhere } from "./files.ts";

async function convert(name: string): Promise<FromWorker> {
  const res = await fetch(`/blender/${encodeURIComponent(name)}`);
  if (res.status === 501) return { error: "format: there is no Blender" };
  if (res.status === 403) return { error: "format: not with this Blender" };
  if (res.status === 404) return { error: "read: the app has another file open" };
  if (!res.ok) return { error: `broken: ${await res.text()}` };
  const glb = new Uint8Array(await res.arrayBuffer());
  return { glb, format: "BLEND", unit: true, skipped: [], elsewhere: elsewhere(res) };
}

self.onmessage = ({ data }: MessageEvent<ToWorker>) => {
  const fail = (e: unknown): FromWorker => ({ error: `read: ${e}` });
  convert(data.name)
    .catch(fail)
    .then((answer) => self.postMessage(answer));
};
