import { ViewerError } from "./files.ts";

export type Job =
  | { kind: "draco"; data: Uint8Array; attributes: Uint32Array }
  | { kind: "ktx2"; data: Uint8Array; max: number }
  /** Only loads the decoder, to know that it is there */
  | { kind: "ktx2-ready" };

export interface Mesh {
  points: number;
  indices: Uint32Array;
  values: Float32Array;
}
export interface Pixels {
  /** Of the image in the file */
  width: number;
  height: number;
  /** Width and height of `pixels`, which can be a smaller version */
  at: readonly [number, number];
  pixels: Uint8Array;
}
/** `part` says that a decoder could not be loaded. */
export type Answer = Mesh | Pixels | { error: string } | { part: string } | Record<string, never>;

/** The worker with the Draco and KTX2 decoders. It starts with the first job. */
export class Decoder {
  #worker: Worker | undefined;
  #last = 0;
  readonly #waiting = new Map<number, PromiseWithResolvers<Answer>>();

  async draco(data: Uint8Array, attributes: Uint32Array): Promise<Mesh> {
    return (await this.#ask({ kind: "draco", data, attributes })) as Mesh;
  }
  async ktx2(data: Uint8Array, max: number): Promise<Pixels> {
    return (await this.#ask({ kind: "ktx2", data, max })) as Pixels;
  }
  async readyForKtx2(): Promise<void> {
    await this.#ask({ kind: "ktx2-ready" });
  }

  /** Stops the work and gives the memory back. */
  close(): void {
    this.#worker?.terminate();
    this.#fail(new DOMException("closed", "AbortError"));
  }

  #fail(reason: unknown): void {
    for (const { reject } of this.#waiting.values()) reject(reason);
    this.#waiting.clear();
  }

  async #ask(job: Job): Promise<Answer> {
    if (!this.#worker) {
      // Bundlers find the file only when it is written like this, in one expression.
      this.#worker = new Worker(new URL("./decoder.worker.ts", import.meta.url), {
        type: "module",
      });
      this.#worker.onmessage = ({ data }: MessageEvent<{ id: number; answer: Answer }>) => {
        this.#waiting.get(data.id)?.resolve(data.answer);
        this.#waiting.delete(data.id);
      };
      // The script itself could not be loaded, or it ran out of memory.
      this.#worker.onerror = (e) => {
        e.preventDefault();
        this.#fail(new ViewerError("part", e.message || "the decoders could not be loaded"));
      };
    }
    this.#last += 1;
    const waiting = Promise.withResolvers<Answer>();
    this.#waiting.set(this.#last, waiting);
    this.#worker.postMessage({ id: this.#last, job });
    const answer = await waiting.promise;
    if ("part" in answer && answer.part) throw new ViewerError("part", answer.part);
    if ("error" in answer && answer.error) throw new ViewerError("broken", answer.error);
    return answer;
  }
}
