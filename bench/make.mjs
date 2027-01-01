// A worker that writes one model: the large ones take seconds, and need not wait for each other.
import { renameSync, writeFileSync } from "node:fs";
import { workerData } from "node:worker_threads";
import { MODELS } from "./models.mjs";

const { name, times, path } = workerData;
// Under its own name only when it is whole
writeFileSync(`${path}.part`, await MODELS[name].make(times));
renameSync(`${path}.part`, path);
