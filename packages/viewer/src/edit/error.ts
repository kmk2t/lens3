/**
 * Why a model cannot be edited or saved:
 * - `no-model`  the viewer shows no model
 * - `splats`    Gaussian splats cannot be edited
 * - `read`      the file of the model cannot be read again
 * - `broken`    the contents of the file do not hold together
 * - `no-parts`  every part was deleted, so there is nothing to save
 * - `too-large` the model does not fit in a GLB, which holds 4 GB
 */
export type EditErrorCode = "no-model" | "splats" | "read" | "broken" | "no-parts" | "too-large";

/** What `miru3d/edit` throws */
export class EditError extends Error {
  readonly code: EditErrorCode;
  constructor(code: EditErrorCode, message: string) {
    super(message);
    this.name = "EditError";
    this.code = code;
  }
}
