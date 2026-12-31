import { Decoder } from "./decoder.ts";
import { parts } from "./parts.ts";

parts.decoder = () => new Decoder();
parts.splats = () => import("./splats.ts");

export * from "./viewer.ts";
