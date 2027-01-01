import type { WebViewer } from "../pkg/miru3d_web.js";
import type { Kept } from "./files.ts";

/** What `miru3d/edit` needs of a viewer, for the one model that is shown. Not for pages. */
export interface Host {
  /** Calls the renderer, a new one after the GPU context was lost. Ends the viewer if it crashes. */
  run<T>(work: (core: WebViewer) => T): T;
  readonly files: Kept;
  /** Not while the GPU context is lost, and never again after another model was opened */
  readonly ready: boolean;
  /** Puts the model where it is now, and draws it. */
  pose(): void;
  requestRender(): void;
  /** Called when the model was built again, before it is drawn */
  onRebuilt: (() => void) | undefined;
}

export const HOST: unique symbol = Symbol("host");
