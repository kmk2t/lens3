// The same as `miru3d`, but it cannot show Draco, KTX2 and Gaussian splats. So a bundler leaves out their
// workers and WASM. Such a model is a `ViewerError` with the code `part`.
export * from "./viewer.ts";
