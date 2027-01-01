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

/** The workers with the Draco and KTX2 decoders. One starts when a job comes and all are busy. */
export class Decoder {
  /** So many workers at most. Each one has a decoder of its own in memory. */
  readonly most = Math.min(4, Math.max(1, (navigator.hardwareConcurrency || 2) - 1));
  readonly #workers: { worker: Worker; jobs: number }[] = [];
  #last = 0;
  readonly #waiting = new Map<number, PromiseWithResolvers<Answer>>();

  /** This takes `data` away. */
  async draco(data: Uint8Array<ArrayBuffer>, attributes: Uint32Array): Promise<Mesh> {
    return (await this.#ask({ kind: "draco", data, attributes }, [data.buffer])) as Mesh;
  }
  async ktx2(data: Uint8Array, max: number): Promise<Pixels> {
    return (await this.#ask({ kind: "ktx2", data, max })) as Pixels;
  }
  async readyForKtx2(): Promise<void> {
    await this.#ask({ kind: "ktx2-ready" });
  }

  /** Stops the work and gives the memory back. */
  close(): void {
    for (const { worker } of this.#workers.splice(0)) worker.terminate();
    this.#fail(new DOMException("closed", "AbortError"));
  }

  #fail(reason: unknown): void {
    for (const { reject } of this.#waiting.values()) reject(reason);
    this.#waiting.clear();
  }

  #start() {
    // Bundlers find the file only when it is written like this, in one expression.
    const worker = new Worker(new URL("./decoder.worker.ts", import.meta.url), {
      type: "module",
    });
    const own = { worker, jobs: 0 };
    worker.onmessage = ({ data }: MessageEvent<{ id: number; answer: Answer }>) => {
      own.jobs -= 1;
      this.#waiting.get(data.id)?.resolve(data.answer);
      this.#waiting.delete(data.id);
    };
    // The script itself could not be loaded, or it ran out of memory.
    worker.onerror = (e) => {
      e.preventDefault();
      this.#fail(new ViewerError("part", e.message || "the decoders could not be loaded"));
    };
    this.#workers.push(own);
    return own;
  }

  async #ask(job: Job, transfer: Transferable[] = []): Promise<Answer> {
    const jobs = Math.min(...this.#workers.map((w) => w.jobs));
    const free = this.#workers.find((w) => w.jobs === jobs);
    const to = free && (!jobs || this.#workers.length >= this.most) ? free : this.#start();
    to.jobs += 1;
    this.#last += 1;
    const waiting = Promise.withResolvers<Answer>();
    this.#waiting.set(this.#last, waiting);
    to.worker.postMessage({ id: this.#last, job }, transfer);
    const answer = await waiting.promise;
    if ("part" in answer && answer.part) throw new ViewerError("part", answer.part);
    if ("error" in answer && answer.error) throw new ViewerError("broken", answer.error);
    return answer;
  }
}
