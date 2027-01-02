// Draws Gaussian splats: soft ellipsoids that are blended from the far ones to the near ones. It is
// loaded with the first model that has them. crates/splats packs them the way the shader reads them.
import { ViewerError } from "./files.ts";
import { Order } from "./splat-order.ts";
import type { FromSorter, ToSorter } from "./splats.worker.ts";

export interface Splats {
  /** 8 numbers for every splat. See crates/splats/src/lib.rs */
  data: Uint32Array;
  /** How the color changes with the direction: 4, 12 or 16 numbers for every splat */
  shine: Uint32Array;
  /** Of the spherical harmonics in `shine`, from 0 to 3 */
  degree: number;
  /** The colors are blended as light, and not as the numbers of sRGB. */
  linear: boolean;
}

export interface SplatView {
  /** Matrices, column by column */
  view: Float32Array;
  projection: Float32Array;
  /** One for every part of the model that has splats */
  places: Float32Array;
  eye: readonly number[];
}

/** Of the textures, in texels. The same as in crates/splats */
const WIDTH = 4096;
/** The units after those of the maps and the joints in crates/core. The one after these is for its shadows. */
const UNIT = 6;

const VERTEX = `
layout(location = 0) in uint aIndex;
uniform highp usampler2D uData;
uniform highp usampler2D uShine;
uniform highp sampler2D uParts;
uniform mat4 uProjection;
uniform vec2 uSize;
flat out vec4 vColor;
out vec2 vAt;

// The three smaller parts of a quaternion in the order w, x, y, z, with 10 bits each
mat3 turn(uint bits) {
  vec3 v = (vec3(uvec3(bits >> 20, bits >> 10, bits) & 1023u) - 511.0) / 511.0 * 0.70710678;
  float most = sqrt(max(0.0, 1.0 - dot(v, v)));
  uint k = bits >> 30;
  // x, y, z, w
  vec4 q = k == 0u ? vec4(v, most) : k == 1u ? vec4(most, v.yzx)
    : k == 2u ? vec4(v.y, most, v.zx) : vec4(v.yz, most, v.x);
  vec3 a = q.xyz * 2.0;
  vec3 x = q.x * a, y = q.y * a, w = q.w * a;
  float zz = q.z * a.z;
  return mat3(
    1.0 - y.y - zz, x.y + w.z, x.z - w.y,
    x.y - w.z, 1.0 - x.x - zz, y.z + w.x,
    x.z + w.y, y.z - w.x, 1.0 - x.x - y.y);
}

#if DEGREE > 0
vec3 part(uint v) {
  return (vec3(v >> 21, (v >> 11) & 1023u, v & 2047u) - vec3(1023.0, 511.0, 1023.0))
    / vec3(1023.0, 511.0, 1023.0);
}
// The real spherical harmonics, as KHR_gaussian_splatting has them
vec3 shine(int i, vec3 d) {
  const int EACH = DEGREE == 1 ? 1 : DEGREE == 2 ? 3 : 4;
  const int ROW = ${WIDTH} / EACH;
  ivec2 at = ivec2(i % ROW * EACH, i / ROW);
  uvec4 a = texelFetch(uShine, at, 0);
  float x = d.x, y = d.y, z = d.z;
  vec3 c = 0.48860251 * (part(a.z) * z - part(a.y) * y - part(a.w) * x);
#if DEGREE > 1
  uvec4 b = texelFetch(uShine, at + ivec2(1, 0), 0);
  uvec4 e = texelFetch(uShine, at + ivec2(2, 0), 0);
  c += 1.09254843 * (part(b.x) * x * y - part(b.y) * y * z - part(b.w) * x * z)
    + part(b.z) * 0.31539157 * (2.0 * z * z - x * x - y * y)
    + part(e.x) * 0.54627422 * (x * x - y * y);
#endif
#if DEGREE > 2
  uvec4 f = texelFetch(uShine, at + ivec2(3, 0), 0);
  float five = 4.0 * z * z - x * x - y * y;
  c += part(e.y) * -0.59004359 * y * (3.0 * x * x - y * y)
    + part(e.z) * 2.89061144 * x * y * z
    + part(e.w) * -0.45704580 * y * five
    + part(f.x) * 0.37317633 * z * (2.0 * z * z - 3.0 * x * x - 3.0 * y * y)
    + part(f.y) * -0.45704580 * x * five
    + part(f.z) * 1.44530572 * z * (x * x - y * y)
    + part(f.w) * -0.59004359 * x * (x * x - 3.0 * y * y);
#endif
  return c * uintBitsToFloat(a.x);
}
#endif

void main() {
  gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
  int i = int(aIndex);
  ivec2 at = ivec2(i % ${WIDTH / 2} * 2, i / ${WIDTH / 2});
  uvec4 a = texelFetch(uData, at, 0);
  float alpha = float(a.w >> 16) / 65535.0;
  // Less than half a step of the canvas
  if (alpha < 0.002) return;
  uvec4 b = texelFetch(uData, at + ivec2(1, 0), 0);
  int row = int(a.w & 65535u);
  vec4 c0 = texelFetch(uParts, ivec2(0, row), 0);
  vec4 c1 = texelFetch(uParts, ivec2(1, row), 0);
  vec4 c2 = texelFetch(uParts, ivec2(2, row), 0);
  vec4 c3 = texelFetch(uParts, ivec2(3, row), 0);
  mat3 place = mat3(c0.xyz, c1.xyz, c2.xyz);
  vec3 own = uintBitsToFloat(a.xyz);
  vec3 p = place * own + c3.xyz;
  vec4 clip = uProjection * vec4(p, 1.0);
  if (clip.z < -clip.w || clip.z > clip.w) return;

  vec2 one = unpackHalf2x16(b.y), two = unpackHalf2x16(b.z), three = unpackHalf2x16(b.w);
  vec3 size = exp2(vec3(one, two.x));
  mat3 m = place * turn(b.x);
  m = transpose(mat3(m[0] * size.x, m[1] * size.y, m[2] * size.z));
  // The ellipsoid as an ellipse on the canvas, in pixels. Far outside of the view this is not true
  // any more, so it is taken from the edge, as in the program that the format comes from.
  vec2 lens = vec2(uProjection[0][0], uProjection[1][1]);
  vec2 slope = clamp(p.xy / -p.z, -1.3 / lens, 1.3 / lens);
  vec2 focal = lens * uSize * 0.5 / -p.z;
  vec3 u = focal.x * (m[0] + slope.x * m[2]);
  vec3 v = focal.y * (m[1] + slope.y * m[2]);
  // A little softer, also as in that program: thin ones would flicker.
  float A = dot(u, u) + 0.3, B = dot(u, v), D = dot(v, v) + 0.3;
  float middle = (A + D) * 0.5, apart = length(vec2((A - D) * 0.5, B));
  float large = middle + apart, small = max(middle - apart, 0.3);
  vec2 along = abs(B) > 1e-6 * large ? normalize(vec2(B, large - A))
    : A >= D ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
  // 3 is where the format cuts. Faint ones are gone before that.
  float reach = min(3.0, sqrt(2.0 * log(alpha * 510.0)));
  vAt = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
  vAt *= reach;
  vec2 off = along * vAt.x * sqrt(large) + vec2(-along.y, along.x) * vAt.y * sqrt(small);
  gl_Position = clip + vec4(off / uSize * 2.0 * clip.w, 0.0, 0.0);

  vec3 color = vec3(two.y, three);
#if DEGREE > 0
  color += shine(i, normalize(own - vec3(c0.w, c1.w, c2.w)));
#endif
  vColor = vec4(max(color, 0.0), alpha);
}`;
const FRAGMENT = `
precision highp float;
flat in vec4 vColor;
in vec2 vAt;
out vec4 oColor;
void main() {
  float r = dot(vAt, vAt);
  if (r > 9.0) discard;
  float a = vColor.a * exp(-0.5 * r);
  oColor = vec4(vColor.rgb * a, a);
}`;
const WHOLE = `
void main() {
  gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}`;
const COPY = `
precision highp float;
uniform highp sampler2D uLayer;
out vec4 oColor;
void main() {
  oColor = texelFetch(uLayer, ivec2(gl_FragCoord.xy), 0);
#ifdef LINEAR
  if (oColor.a > 0.0) {
    vec3 c = clamp(oColor.rgb / oColor.a, 0.0, 1.0);
    c = mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
    oColor.rgb = c * oColor.a;
  }
#endif
}`;

function build(gl: WebGL2RenderingContext, defines: string, vertex: string, fragment: string) {
  const program = gl.createProgram();
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(kind);
    if (!shader) throw new ViewerError("gpu", "cannot make a shader");
    gl.shaderSource(shader, `#version 300 es\nprecision highp int;\n${defines}${source}`);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
    throw new ViewerError("gpu", `cannot build a shader: ${gl.getProgramInfoLog(program)}`);
  return program;
}

export class SplatLayer {
  readonly #gl: WebGL2RenderingContext;
  readonly #count: number;
  readonly #linear: boolean;
  readonly #program: WebGLProgram;
  readonly #copy: WebGLProgram;
  readonly #textures: WebGLTexture[] = [];
  readonly #parts: WebGLTexture;
  readonly #vao: WebGLVertexArrayObject;
  readonly #empty: WebGLVertexArrayObject;
  readonly #buffer: WebGLBuffer;
  // Splats are drawn here first: every pixel of the canvas has several samples, which are of no use
  // for soft shapes and make them several times slower.
  readonly #layer: WebGLFramebuffer;
  readonly #color: WebGLRenderbuffer | WebGLTexture;
  readonly #depth: WebGLRenderbuffer;
  #size = [0, 0];

  readonly #positions: Float32Array<ArrayBuffer>;
  readonly #partOf: Uint16Array<ArrayBuffer> | undefined;
  readonly #worker: Worker;
  readonly #sorted: () => void;
  /** For images that cannot wait for the worker */
  #own: Order | undefined;
  /** What the order on the GPU was made for */
  #seen = "";
  /** What the worker sorts for now */
  #asked: string | undefined;
  #spare: Uint32Array<ArrayBuffer> | undefined;

  /** `sorted` is called when it should be drawn again. */
  constructor(gl: WebGL2RenderingContext, splats: Splats, parts: number, sorted: () => void) {
    this.#gl = gl;
    this.#count = splats.data.length / 8;
    this.#linear = splats.linear;
    this.#sorted = sorted;
    const defines = `#define DEGREE ${splats.degree}\n`;
    this.#program = build(gl, defines, VERTEX, FRAGMENT);
    this.#copy = build(gl, splats.linear ? "#define LINEAR\n" : "", WHOLE, COPY);
    gl.useProgram(this.#copy);
    gl.uniform1i(gl.getUniformLocation(this.#copy, "uLayer"), UNIT);
    gl.useProgram(this.#program);
    for (const [i, name] of ["uData", "uShine", "uParts"].entries())
      gl.uniform1i(gl.getUniformLocation(this.#program, name), UNIT + i);
    this.#textures.push(this.#table(splats.data, 0));
    if (splats.degree) this.#textures.push(this.#table(splats.shine, 1));
    this.#parts = this.#texture(2);

    this.#empty = gl.createVertexArray();
    this.#vao = gl.createVertexArray();
    this.#buffer = gl.createBuffer();
    gl.bindVertexArray(this.#vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.#buffer);
    gl.bufferData(gl.ARRAY_BUFFER, this.#count * 4, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribIPointer(0, 1, gl.UNSIGNED_INT, 0, 0);
    gl.vertexAttribDivisor(0, 1);
    gl.bindVertexArray(null);

    this.#layer = gl.createFramebuffer();
    this.#color = this.#texture(0);
    this.#depth = gl.createRenderbuffer();

    const { data } = splats;
    // Local ones, because a field of the class is slow to reach for every number. The bits are copied.
    const positions = new Uint32Array(this.#count * 3);
    for (let to = 0, from = 0; to < positions.length; to += 3, from += 8) {
      positions[to] = data[from] as number;
      positions[to + 1] = data[from + 1] as number;
      positions[to + 2] = data[from + 2] as number;
    }
    this.#positions = new Float32Array(positions.buffer);
    const partOf = parts > 1 ? new Uint16Array(this.#count) : undefined;
    if (partOf) for (let i = 0; i < partOf.length; i++) partOf[i] = data[i * 8 + 3] as number;
    this.#partOf = partOf;
    this.#worker = new Worker(new URL("./splats.worker.ts", import.meta.url), { type: "module" });
    this.#worker.onmessage = ({ data }: MessageEvent<FromSorter>) => {
      this.#take(data, this.#asked ?? "");
      this.#spare = data;
      this.#asked = undefined;
      this.#sorted();
    };
    this.#send({ positions: this.#positions.slice(), parts: this.#partOf?.slice() });
    this.#spare = new Uint32Array(this.#count);
  }

  /** `scene` draws the rest of the model, for its depth. With `exact`, the order is up to date. */
  draw(at: SplatView, exact: boolean, scene: () => void): void {
    const gl = this.#gl;
    const seen = [...at.eye, ...at.places].join();
    if (seen !== this.#seen) {
      if (exact || !this.#seen) {
        this.#own ??= new Order(this.#positions, this.#partOf);
        const order = new Uint32Array(this.#count);
        this.#own.sort(at.eye, at.places, order);
        this.#take(order, seen);
        if (!exact) this.#own = undefined;
      } else if (this.#spare && !this.#asked) {
        this.#asked = seen;
        const order = this.#spare;
        this.#spare = undefined;
        this.#send({ eye: at.eye, places: at.places, order }, [order.buffer]);
      }
    }
    const [width, height] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.#layer);
    this.#resize(width, height);
    scene();
    gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 0]);

    gl.useProgram(this.#program);
    this.#place(at);
    const own = (name: string) => gl.getUniformLocation(this.#program, name);
    gl.uniformMatrix4fv(own("uProjection"), false, at.projection);
    gl.uniform2f(own("uSize"), width, height);
    for (const [i, texture] of this.#textures.entries()) this.#bind(texture, i);
    gl.bindVertexArray(this.#vao);
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(false);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.#count);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.disable(gl.DEPTH_TEST);
    gl.useProgram(this.#copy);
    this.#bind(this.#color, 0);
    gl.bindVertexArray(this.#empty);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);
    this.#bind(null, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.depthMask(true);
  }

  dispose(): void {
    const gl = this.#gl;
    this.#worker.terminate();
    for (const t of [...this.#textures, this.#parts, this.#color]) gl.deleteTexture(t);
    gl.deleteBuffer(this.#buffer);
    gl.deleteFramebuffer(this.#layer);
    gl.deleteRenderbuffer(this.#depth);
    for (const vao of [this.#vao, this.#empty]) gl.deleteVertexArray(vao);
    for (const program of [this.#program, this.#copy]) gl.deleteProgram(program);
  }

  #send(message: ToSorter, transfer?: Transferable[]): void {
    this.#worker.postMessage(message, {
      transfer:
        transfer ??
        ("positions" in message
          ? [message.positions.buffer, ...(message.parts ? [message.parts.buffer] : [])]
          : []),
    });
  }

  #take(order: Uint32Array<ArrayBuffer>, seen: string): void {
    const gl = this.#gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.#buffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, order);
    this.#seen = seen;
  }

  /** Where the parts are for the camera, and where the camera is for them */
  #place({ view, places, eye }: SplatView): void {
    const gl = this.#gl;
    const out = new Float32Array(places.length);
    for (let o = 0; o < places.length; o += 16) {
      const m = places.subarray(o, o + 16);
      for (let column = 0; column < 4; column++) {
        for (let row = 0; row < 3; row++) {
          let sum = column === 3 ? (view[12 + row] as number) : 0;
          for (let k = 0; k < 3; k++)
            sum += (view[k * 4 + row] as number) * (m[column * 4 + k] as number);
          out[o + column * 4 + row] = sum;
        }
      }
      const inside = invert(m, eye);
      for (let k = 0; k < 3; k++) out[o + k * 4 + 3] = inside[k] as number;
    }
    this.#bind(this.#parts, 2);
    const rows = places.length / 16;
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 4, rows, 0, gl.RGBA, gl.FLOAT, out);
  }

  #resize(width: number, height: number): void {
    if (this.#size[0] === width && this.#size[1] === height) return;
    this.#size = [width, height];
    const gl = this.#gl;
    this.#bind(this.#color, 0);
    // sRGB is blended as light, and read back as light.
    const format = this.#linear ? gl.SRGB8_ALPHA8 : gl.RGBA8;
    gl.texImage2D(
      ...([gl.TEXTURE_2D, 0, format, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE] as const),
      null,
    );
    gl.bindRenderbuffer(gl.RENDERBUFFER, this.#depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, width, height);
    const [target, color, depth] = [gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.DEPTH_ATTACHMENT];
    gl.framebufferTexture2D(target, color, gl.TEXTURE_2D, this.#color, 0);
    gl.framebufferRenderbuffer(target, depth, gl.RENDERBUFFER, this.#depth);
  }

  #bind(texture: WebGLTexture | null, unit: number): void {
    this.#gl.activeTexture(this.#gl.TEXTURE0 + UNIT + unit);
    this.#gl.bindTexture(this.#gl.TEXTURE_2D, texture);
  }

  #texture(unit: number): WebGLTexture {
    const gl = this.#gl;
    const texture = gl.createTexture();
    this.#bind(texture, unit);
    for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
      gl.texParameteri(gl.TEXTURE_2D, key, gl.NEAREST);
    for (const key of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
      gl.texParameteri(gl.TEXTURE_2D, key, gl.CLAMP_TO_EDGE);
    return texture;
  }

  /** Numbers in a texture, row after row. The last row may be shorter. */
  #table(numbers: Uint32Array, unit: number): WebGLTexture {
    const gl = this.#gl;
    const texels = numbers.length / 4;
    const rows = Math.ceil(texels / WIDTH);
    const texture = this.#texture(unit);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32UI, WIDTH, rows);
    const send = (row: number, width: number, height: number) =>
      gl.texSubImage2D(
        ...([gl.TEXTURE_2D, 0, 0, row, width, height, gl.RGBA_INTEGER, gl.UNSIGNED_INT] as const),
        numbers.subarray(row * WIDTH * 4, (row * WIDTH + width * height) * 4),
      );
    const whole = Math.floor(texels / WIDTH);
    if (whole) send(0, WIDTH, whole);
    if (rows > whole) send(whole, texels - whole * WIDTH, 1);
    return texture;
  }
}

/** The place in a part that the matrix of the part brings to `to` */
function invert(m: Float32Array, to: readonly number[]): number[] {
  const [a = 0, b = 0, c = 0, , d = 0, e = 0, f = 0, , g = 0, h = 0, i = 0, , x = 0, y = 0, z = 0] =
    m;
  const [p, q, r] = [(to[0] ?? 0) - x, (to[1] ?? 0) - y, (to[2] ?? 0) - z];
  const [A, B, C] = [e * i - f * h, f * g - d * i, d * h - e * g];
  const all = a * A + b * B + c * C || 1;
  return [
    (p * A + q * B + r * C) / all,
    (p * (h * c - i * b) + q * (i * a - g * c) + r * (g * b - h * a)) / all,
    (p * (b * f - c * e) + q * (c * d - a * f) + r * (a * e - b * d)) / all,
  ];
}
