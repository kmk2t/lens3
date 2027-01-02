// The side of the worker, the same for every importer. The first message is the model; for every
// file that it needs, the worker asks the page and gets one message back.
import type { FromWorker, ToWorker } from "../convert.ts";

/** What `importer!` in crates/glb-writer/src/import.rs exports */
interface Module {
  init(): Promise<unknown>;
  Import: new () => {
    /** Gives the names of the other files that this one needs. */
    add(name: string, bytes: Uint8Array): string[];
    convert(main: string): Uint8Array;
    format(): string;
    unit(): boolean;
    skipped(): string[];
  };
}

/** A name without its `.` and `..`: a file that names itself as `./a` is not read again and again. */
function plain(name: string): string {
  const out: string[] = [];
  for (const step of name.split("/")) {
    if (step === ".." && out.length && out.at(-1) !== "..") out.pop();
    else if (step && step !== ".") out.push(step);
  }
  return out.join("/");
}

export function run({ init, Import }: Module): void {
  const send = (message: FromWorker, transfer: Transferable[] = []) =>
    self.postMessage(message, { transfer });
  const waiting: string[] = [];
  const seen = new Set<string>();
  let model: { name: string; files: InstanceType<Module["Import"]> } | undefined;

  const receive = async ({ name, bytes }: ToWorker) => {
    if (!model) {
      await init().catch((e: unknown) => {
        throw new Error(`part: ${e instanceof Error ? e.message : e}`);
      });
      model = { name, files: new Import() };
      seen.add(plain(name));
    }
    if (bytes) {
      for (const file of model.files.add(name, bytes)) {
        if (!seen.has(plain(file))) waiting.push(file);
        seen.add(plain(file));
      }
    }
    const need = waiting.pop();
    if (need !== undefined) {
      send({ need });
      return;
    }
    const { files } = model;
    // Copied out of the memory of the WASM by wasm-bindgen, so it can be transferred.
    const glb = files.convert(model.name) as Uint8Array<ArrayBuffer>;
    const about = { format: files.format(), unit: files.unit(), skipped: files.skipped() };
    send({ glb, ...about }, [glb.buffer]);
  };

  self.onmessage = ({ data }: MessageEvent<ToWorker>) => {
    receive(data).catch((e: unknown) =>
      send({ error: e instanceof Error ? e.message : String(e) }),
    );
  };
}
