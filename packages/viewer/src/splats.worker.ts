// Sorts the splats away from the page, which goes on with the order before until this one is there.
import { Order } from "./splat-order.ts";

export type ToSorter =
  | { positions: Float32Array<ArrayBuffer>; parts: Uint16Array<ArrayBuffer> | undefined }
  | { eye: readonly number[]; places: Float32Array; order: Uint32Array<ArrayBuffer> };
export type FromSorter = Uint32Array<ArrayBuffer>;

let sorter: Order | undefined;
self.onmessage = ({ data }: MessageEvent<ToSorter>) => {
  if ("positions" in data) {
    sorter = new Order(data.positions, data.parts);
    return;
  }
  sorter?.sort(data.eye, data.places, data.order);
  const message: FromSorter = data.order;
  self.postMessage(message, { transfer: [data.order.buffer] });
};
