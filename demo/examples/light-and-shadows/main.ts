import { createViewer } from "miru3d";
import model from "../../src/dinos.glb?url";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const form = document.querySelector("form") as HTMLFormElement;
const viewer = await createViewer(canvas, { toneMapping: {} });

function light() {
  const data = new FormData(form);
  const number = (name: string) => Number(data.get(name));
  const around = (number("around") * Math.PI) / 180;
  const color = Number.parseInt(String(data.get("color")).slice(1), 16);

  viewer.setLights({
    sky: { intensity: 1 },
    ground: { intensity: 1 },
    // The first sun throws the shadows.
    suns: [{ color, intensity: 2, from: [Math.sin(around), number("height"), Math.cos(around)] }],
  });
  viewer.setShadows({
    blur: number("blur"),
    strength: number("dark"),
    floor: { opacity: number("dark") * 0.4 },
  });
}

form.oninput = light;
light();
await viewer.load(model, { autoplay: false, camera: { yaw: -0.1, pitch: 0.3 } });
