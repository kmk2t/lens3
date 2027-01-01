import { createViewer } from "miru3d";
import model from "../../src/dinos.glb?url";

const viewer = await createViewer(document.querySelector("canvas") as HTMLCanvasElement);
await viewer.load(model);
