// The same page with three.js, lit in about the same way, with the loaders that come with it.
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { FOV, run } from "./bench.ts";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x808080);
const sun = new THREE.DirectionalLight(0xffffff, 0.8);
sun.position.set(3, 5, 4);
scene.add(new THREE.HemisphereLight(0xffffff, 0xd8cfc0, 2.4), sun);
const camera = new THREE.PerspectiveCamera(FOV, canvas.width / canvas.height);

let mixer: THREE.AnimationMixer | undefined;
let clip: THREE.AnimationClip | undefined;
const box = new THREE.Box3();

const surface = (geometry: THREE.BufferGeometry) => {
  if (!geometry.hasAttribute("normal")) geometry.computeVertexNormals();
  return new THREE.Mesh(geometry, new THREE.MeshStandardMaterial());
};
const text = (file: Uint8Array) => new TextDecoder().decode(file);

async function gltf(file: ArrayBuffer) {
  const loader = new GLTFLoader();
  const [{ DRACOLoader }, { MeshoptDecoder }] = await Promise.all([
    import("three/addons/loaders/DRACOLoader.js"),
    import("three/addons/libs/meshopt_decoder.module.js"),
  ]);
  const draco = new DRACOLoader();
  loader.setDRACOLoader(draco).setMeshoptDecoder(MeshoptDecoder);
  const { scene, animations } = await loader.parseAsync(file, "");
  clip = animations[0];
  return scene;
}

async function read(file: Uint8Array<ArrayBuffer>, name: string): Promise<THREE.Object3D> {
  const { buffer } = file;
  switch (name.split(".").at(-1)) {
    case "obj": {
      const { OBJLoader } = await import("three/addons/loaders/OBJLoader.js");
      return new OBJLoader().parse(text(file));
    }
    case "stl": {
      const { STLLoader } = await import("three/addons/loaders/STLLoader.js");
      return surface(new STLLoader().parse(buffer));
    }
    case "ply": {
      const { PLYLoader } = await import("three/addons/loaders/PLYLoader.js");
      return surface(new PLYLoader().parse(buffer));
    }
    case "fbx": {
      const { FBXLoader } = await import("three/addons/loaders/FBXLoader.js");
      return new FBXLoader().parse(buffer, "");
    }
    case "dae": {
      const { ColladaLoader } = await import("three/addons/loaders/ColladaLoader.js");
      const made = new ColladaLoader().parse(text(file), "");
      if (!made) throw new Error("no scene");
      return made.scene;
    }
    case "3mf": {
      const { ThreeMFLoader } = await import("three/addons/loaders/3MFLoader.js");
      return new ThreeMFLoader().parse(buffer);
    }
    case "usda": {
      const { USDLoader } = await import("three/addons/loaders/USDLoader.js");
      return new USDLoader().parse(text(file));
    }
    default:
      return gltf(buffer);
  }
}

await run({
  gl: renderer.getContext() as WebGL2RenderingContext,
  async load(file, name) {
    const model = await read(file, name);
    scene.add(model);
    box.setFromObject(model);
    if (clip) {
      mixer = new THREE.AnimationMixer(model);
      mixer.clipAction(clip).play();
    }
    const [size, middle] = [box.getSize(new THREE.Vector3()), box.getCenter(new THREE.Vector3())];
    const away = size.length() / 2 / Math.sin((FOV / 2) * (Math.PI / 180));
    camera.position.copy(middle).add(new THREE.Vector3(0.5, 0.44, 0.75).multiplyScalar(away));
    camera.lookAt(middle);
    [camera.near, camera.far] = [away / 100, away * 3];
    camera.updateProjectionMatrix();
  },
  box: () => [box.min.toArray(), box.max.toArray()],
  look(eye, target, near, far) {
    camera.position.fromArray(eye);
    camera.lookAt(new THREE.Vector3().fromArray(target));
    [camera.near, camera.far] = [near, far];
    camera.updateProjectionMatrix();
  },
  duration: () => clip?.duration ?? 0,
  seek: (time) => mixer?.setTime(time),
  draw: () => renderer.render(scene, camera),
});
