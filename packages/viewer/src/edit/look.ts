// What can be changed of a material, and where that is in a glTF.
import { short, type Vec } from "./math.ts";

// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;

/** What a material does not have is left out. */
export interface Look {
  /** 0xRRGGBB */
  readonly color: number;
  /** From 0 to 1, like the next two */
  readonly opacity: number;
  /** Not in the older workflow (`KHR_materials_pbrSpecularGlossiness`) */
  readonly metal?: number;
  readonly roughness?: number;
  /** Whether the image with the colors is used */
  readonly image?: boolean;
}

const linear = (color: number) =>
  [16, 8, 0].map((shift) => {
    const c = ((color >> shift) & 255) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as unknown as Vec;
const hex = (rgb: readonly number[]) =>
  rgb.reduce((sum, c) => {
    const s = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
    return sum * 256 + Math.round(Math.min(1, Math.max(0, s)) * 255);
  }, 0);

const older = (m: Json): Json => m.extensions?.KHR_materials_pbrSpecularGlossiness;

/** A surface without a material looks like an empty one. */
export function lookOf(m: Json = {}): Look {
  const old = older(m);
  const pbr = m.pbrMetallicRoughness ?? {};
  const [r = 1, g = 1, b = 1, a = 1] = (old ? old.diffuseFactor : pbr.baseColorFactor) ?? [];
  const lit = !m.extensions?.KHR_materials_unlit;
  return {
    color: hex([r, g, b]),
    opacity: m.alphaMode === "BLEND" ? a : 1,
    ...(lit && !old && { metal: pbr.metallicFactor ?? 1 }),
    ...(lit && { roughness: old ? 1 - (old.glossinessFactor ?? 1) : (pbr.roughnessFactor ?? 1) }),
    ...((old ? old.diffuseTexture : pbr.baseColorTexture) && { image: true }),
  };
}

/** As the renderer takes it. NaN is for what stays as it is in the file. */
export function numbers({ color, opacity, metal, roughness, image }: Partial<Look>): Float32Array {
  const rgb = color === undefined ? [Number.NaN, Number.NaN, Number.NaN] : linear(color);
  const rest = [opacity, metal, roughness, image === undefined ? undefined : Number(image)];
  return new Float32Array([...rgb, ...rest.map((v) => v ?? Number.NaN)]);
}

/** Writes only what was changed into a material. It has to look like in `paint` of crates/core. */
export function change(m: Json, { color, opacity, metal, roughness, image }: Partial<Look>): void {
  const old = older(m);
  const pbr = { ...m.pbrMetallicRoughness };
  m.pbrMetallicRoughness = pbr;
  if (color !== undefined || opacity !== undefined) {
    const before = pbr.baseColorFactor;
    let alpha = (old ? old.diffuseFactor : before)?.[3] ?? 1;
    if (opacity !== undefined) {
      if (opacity < 1) {
        alpha = opacity;
        m.alphaMode = "BLEND";
        // It is only for the mode "MASK".
        delete m.alphaCutoff;
      } else if (m.alphaMode === "BLEND") alpha = 1;
    }
    // The two colors of the older kind can differ: bare metal is black in one of them.
    const now = ([r = 1, g = 1, b = 1]: readonly number[] = []) =>
      short([...(color === undefined ? [r, g, b] : linear(color)), alpha]);
    pbr.baseColorFactor = now(before);
    if (old) old.diffuseFactor = now(old.diffuseFactor);
  }
  if (metal !== undefined) pbr.metallicFactor = metal;
  if (roughness !== undefined) {
    pbr.roughnessFactor = roughness;
    if (old) old.glossinessFactor = short([1 - roughness])[0];
  }
  if (image === false) {
    delete pbr.baseColorTexture;
    delete old?.diffuseTexture;
  }
}
