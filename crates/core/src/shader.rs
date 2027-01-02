//! GLSL. The formulas follow MeshStandardMaterial of three.js (MIT), and MeshPhysicalMaterial for the
//! clear coat and for glass.
//! WebGL2 only (GLSL 300 es).

pub const MAP: u32 = 1;
pub const MR_MAP: u32 = 2;
pub const NORMAL_MAP: u32 = 4;
pub const EMISSIVE_MAP: u32 = 8;
pub const AO_MAP: u32 = 16;
pub const COLORS: u32 = 32;
pub const DOUBLE_SIDED: u32 = 64;
pub const FLAT: u32 = 128;
pub const UNLIT: u32 = 256;
pub const MASK: u32 = 512;
pub const BLEND: u32 = 1024;
/// The older workflow: a specular color and glossiness
pub const SPECULAR: u32 = 2048;
pub const SKIN: u32 = 4096;
/// Some map is moved, scaled or turned, or uses the second set of coordinates.
pub const PLACED: u32 = 8192;
/// It reflects more than the 0.04 of most surfaces: metal, and what has a high index of refraction.
pub const METAL: u32 = 16384;
/// Only a number, for what is under the pointer and for the line around a part
pub const ID: u32 = 32768;
pub const COAT: u32 = 1 << 16;
pub const COAT_MAP: u32 = 1 << 17;
pub const COAT_ROUGH_MAP: u32 = 1 << 18;
pub const COAT_NORMAL_MAP: u32 = 1 << 19;
pub const GLASS: u32 = 1 << 20;
pub const GLASS_MAP: u32 = 1 << 21;
pub const THICK_MAP: u32 = 1 << 22;
/// Another index of refraction than 1.5
pub const IOR: u32 = 1 << 23;
/// Many parts in one call. Each has a matrix among those of the joints.
pub const PART: u32 = 1 << 24;

/// The joint matrices are in a texture of this width, 4 texels each.
pub const JOINTS_WIDTH: usize = 1024;
/// The texture unit of the joints, after the maps
pub const JOINTS_UNIT: u32 = 5;
/// The one of the shadows. packages/viewer/src/splats.ts has those in between.
pub const SHADOW_UNIT: u32 = 9;
/// The one of the light from around. Those of the coat and of glass come before it.
pub const AROUND_UNIT: u32 = 15;
/// The one of what is behind glass. Every GPU has 32, and lets a fragment shader use any 16 of them.
pub const BEHIND_UNIT: u32 = 16;
/// So many suns can shine at once.
pub const MAX_SUNS: usize = 4;

pub const FLAGS: [(u32, &str); 25] = [
    (MAP, "MAP"),
    (MR_MAP, "MR_MAP"),
    (NORMAL_MAP, "NORMAL_MAP"),
    (EMISSIVE_MAP, "EMISSIVE_MAP"),
    (AO_MAP, "AO_MAP"),
    (COLORS, "COLORS"),
    (DOUBLE_SIDED, "DOUBLE_SIDED"),
    (FLAT, "FLAT"),
    (UNLIT, "UNLIT"),
    (MASK, "MASK"),
    (BLEND, "BLEND"),
    (SPECULAR, "SPECULAR"),
    (SKIN, "SKIN"),
    (PLACED, "PLACED"),
    (METAL, "METAL"),
    (ID, "ID"),
    (COAT, "COAT"),
    (COAT_MAP, "COAT_MAP"),
    (COAT_ROUGH_MAP, "COAT_ROUGH_MAP"),
    (COAT_NORMAL_MAP, "COAT_NORMAL_MAP"),
    (GLASS, "GLASS"),
    (GLASS_MAP, "GLASS_MAP"),
    (THICK_MAP, "THICK_MAP"),
    (IOR, "IOR"),
    (PART, "PART"),
];

pub const HEADER: &str = "#version 300 es\nprecision highp float;\n";

pub const VERTEX: &str = "
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNormal;
layout(location=2) in vec2 aUv;
layout(location=3) in vec4 aColor;
layout(location=4) in vec4 aJoints;
layout(location=5) in vec4 aWeights;
layout(location=6) in vec2 aUv1;
uniform mat4 uModelView, uProj, uPlace;
uniform sampler2D uJoints;
uniform int uFirstJoint;
out vec3 vView;
out vec3 vNormal;
out vec2 vUv, vUv1;
out vec4 vColor;
#if defined(SKIN) || defined(PART)
mat4 joint(float i) {
  int at = (uFirstJoint + int(i)) * 4;
  ivec2 p = ivec2(at % 1024, at / 1024);
  return mat4(texelFetch(uJoints, p, 0), texelFetch(uJoints, p + ivec2(1, 0), 0),
    texelFetch(uJoints, p + ivec2(2, 0), 0), texelFetch(uJoints, p + ivec2(3, 0), 0));
}
#endif
void main() {
  // All shapes without bones get their place in the same way, whether they are drawn together or not.
  // Otherwise two surfaces in the same place would come out as not quite the same.
#if defined(PART)
  mat4 m = joint(aJoints.x);
#elif defined(SKIN)
  mat4 m = joint(aJoints.x) * aWeights.x + joint(aJoints.y) * aWeights.y
    + joint(aJoints.z) * aWeights.z + joint(aJoints.w) * aWeights.w;
#else
  mat4 m = uPlace;
#endif
  vec4 p = m * vec4(aPos, 1.0);
  // The cofactors turn normals the right way also when a joint is scaled unevenly.
  mat3 r = mat3(m);
  mat3 c = mat3(cross(r[1], r[2]), cross(r[2], r[0]), cross(r[0], r[1]));
  vec3 n = c * aNormal * (dot(r[0], c[0]) < 0.0 ? -1.0 : 1.0);
  p = uModelView * p;
  vView = -p.xyz;
  mat3 v = mat3(uModelView);
  mat3 d = mat3(cross(v[1], v[2]), cross(v[2], v[0]), cross(v[0], v[1]));
  vNormal = d * n * (dot(v[0], d[0]) < 0.0 ? -1.0 : 1.0);
  vUv = aUv;
  vUv1 = aUv1;
  vColor = aColor;
  gl_PointSize = 3.0;
  gl_Position = uProj * p;
}";

pub const FRAGMENT: &str = "
in vec3 vView;
in vec3 vNormal;
in vec2 vUv, vUv1;
in vec4 vColor;
out vec4 outColor;
uniform vec4 uColor;
uniform vec4 uSpecular;
uniform vec4 uParams; // metalness, roughness, cutoff, strength of the AO
uniform vec4 uEmissive; // rgb, strength of the normal map
uniform vec3 uSky, uGround, uUp, uSun[SUNS], uSunDir[SUNS];
uniform sampler2D uMap, uMrMap, uNormalMap, uEmissiveMap, uAoMap;
#ifdef COAT
uniform vec3 uCoat;
uniform sampler2D uCoatMap, uCoatRoughMap, uCoatNormalMap;
#endif
#ifdef IOR
uniform float uF0;
#define F0 uF0
#else
#define F0 0.04
#endif
#ifdef AROUND
uniform highp samplerCube uAround;
uniform mat3 uToScene;
uniform float uAroundLight;
// The light that a surface as rough as this gets from around. With 1, all that arrives on a matt one
vec3 lightFrom(vec3 way, float rough) {
  return textureLod(uAround, uToScene * way, 6.0 * rough * (2.0 - rough)).rgb * uAroundLight;
}
#endif
#ifdef PLACED
// For every map: two columns of a matrix, then the offset and which coordinates it uses.
uniform vec4 uTurn[10], uMove[10];
vec2 place(int i) {
  vec4 t = uTurn[i], m = uMove[i];
  return mat2(t.xy, t.zw) * (m.z > 0.5 ? vUv1 : vUv) + m.xy;
}
#define UV(i) place(i)
#else
#define UV(i) vUv
#endif
const float PI = 3.141592653589793;
float sq(float x) { return x * x; }
float sat(float x) { return clamp(x, 0.0, 1.0); }
vec3 srgb(vec3 c) {
  return mix(pow(c, vec3(0.41666)) * 1.055 - 0.055, c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
}
#if TONE > 0
uniform float uExposure;
#endif
vec3 toned(vec3 c) {
#if TONE > 0
  c *= uExposure;
#endif
#if TONE == 2
  // The neutral tone mapping of Khronos, with the numbers of three.js
  float low = min(c.r, min(c.g, c.b));
  c -= low < 0.08 ? low - 6.25 * low * low : 0.04;
  float peak = max(c.r, max(c.g, c.b));
  if (peak >= 0.76) {
    float most = 1.0 - 0.0576 / (peak - 0.52);
    c = mix(c * most / peak, vec3(most), 1.0 - 1.0 / (0.15 * (peak - most) + 1.0));
  }
#endif
  return c;
}
// From light to what the canvas shows. All that shines and is reflected is added up before this.
vec3 shown(vec3 c) { return srgb(toned(c)); }
#ifdef GLASS
uniform mat4 uProj;
uniform sampler2D uBehind, uGlassMap, uThickMap;
uniform vec4 uGlass; // how much goes through, thickness, 1 / the way until uTint, index of refraction
uniform vec3 uTint;
// One size of the copy, with a cubic B-spline between its texels
vec4 copied(vec2 at, float level) {
  vec2 size = vec2(textureSize(uBehind, int(level)));
  vec2 p = at * size - 0.5, f = fract(p), g = 1.0 - f;
  vec2 first = g * g * g / 6.0, last = f * f * f / 6.0;
  vec2 low = first + (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
  vec2 a = (floor(p) + 0.5 - first / low) / size, b = (floor(p) + 1.5 + last / (1.0 - low)) / size;
  return mix(
    mix(textureLod(uBehind, b, level), textureLod(uBehind, vec2(a.x, b.y), level), low.x),
    mix(textureLod(uBehind, vec2(b.x, a.y), level), textureLod(uBehind, a, level), low.x), low.y);
}
// The light from behind, and how much of the canvas is covered there
vec4 behind(vec2 at, float blur) {
  vec2 size = vec2(textureSize(uBehind, 0));
  float level = min(log2(size.x) * blur, floor(log2(max(size.x, size.y))));
  return mix(copied(at, floor(level)), copied(at, ceil(level)), fract(level));
}
#endif
vec3 schlick(vec3 f0, float d) {
  float f = exp2((-5.55473 * d - 6.98316) * d);
  return f0 * (1.0 - f) + f;
}
// Share of reflection by roughness and angle. three.js has a 16x16 table; this is the approximation by Karis.
vec2 dfg(float rough, float nv) {
  vec4 r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
  float a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  return vec2(-1.04, 1.04) * a + r.zw;
}
float ggx(float nl, float nv, float nh, float rough) {
  float a2 = sq(sq(rough));
  return 0.5 / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-6)
    * a2 / (PI * sq(nh * nh * (a2 - 1.0) + 1.0));
}
#if defined(NORMAL_MAP) || defined(COAT_NORMAL_MAP)
// The tangents come from screen-space derivatives (TANGENT of glTF is
// not read).
vec3 bent(vec3 n, sampler2D map, vec2 st, float strength) {
  vec3 q0 = dFdx(-vView), q1 = dFdy(-vView);
  vec2 st0 = dFdx(st), st1 = dFdy(st);
  vec3 q1p = cross(q1, n), q0p = cross(n, q0);
  vec3 T = q1p * st0.x + q0p * st1.x, B = q1p * st0.y + q0p * st1.y;
  float det = max(dot(T, T), dot(B, B));
  float k = det == 0.0 ? 0.0 : inversesqrt(det);
#ifdef DOUBLE_SIDED
  if (!gl_FrontFacing) k = -k;
#endif
  vec3 m = texture(map, st).xyz * 2.0 - 1.0;
  // Green points up in glTF and the images are stored from the top, so B is flipped.
  m.xy *= vec2(strength, -strength);
  return normalize(mat3(T * k, B * k, n) * m);
}
#endif
#ifndef AROUND
// Without a room, what mirrors shows a bright sky, less bright at the horizon, and a dark ground. The
// rougher, the softer the line between them. (In three.js it is black without an image of a place.)
vec3 skyAndGround(vec3 way, float rough) {
  float up = dot(way, uUp), soft = mix(0.1, 2.0, rough * rough);
  return mix(uGround * 0.22, uSky * mix(0.62, 1.1, sat(up)), smoothstep(-soft, soft, up)) / PI;
}
#endif
void main() {
  vec4 color = uColor;
#ifdef MAP
  color *= texture(uMap, UV(0));
#endif
#ifdef COLORS
  color *= vColor;
#endif
#ifdef MASK
  if (color.a < uParams.z) discard;
#endif
#ifndef BLEND
  color.a = 1.0;
#endif
#ifdef ID
  outColor = vec4(uSpecular.rgb, 1.0);
#elif defined(UNLIT)
  outColor = vec4(shown(max(color.rgb, 0.0)), color.a);
#else
  float metal = uParams.x, rough = uParams.y;
#ifdef SPECULAR
  vec3 specular = uSpecular.rgb;
#ifdef MR_MAP
  vec4 sg = texture(uMrMap, UV(1));
  specular *= sg.rgb;
  rough *= sg.a;
#endif
  // Until here it was the glossiness.
  rough = 1.0 - rough;
#elif defined(MR_MAP)
  vec4 mr = texture(uMrMap, UV(1));
  metal *= mr.b;
  rough *= mr.g;
#endif
#ifdef FLAT
  vec3 n = normalize(cross(dFdx(-vView), dFdy(-vView)));
#else
  vec3 n = normalize(vNormal);
#ifdef DOUBLE_SIDED
  if (!gl_FrontFacing) n = -n;
#endif
#endif
#ifdef SHADOW
  vec3 at = (uShadow * vec4(-vView, 1.0)).xyz, across = mat3(uShadow) * n;
#endif
  vec3 dn = max(abs(dFdx(n)), abs(dFdy(n)));
#ifdef COAT
  float coat = uCoat.x, coatRough = uCoat.y;
  vec3 cn = n;
#ifdef COAT_MAP
  coat *= texture(uCoatMap, UV(5)).r;
#endif
  coat = sat(coat);
#ifdef COAT_ROUGH_MAP
  coatRough *= texture(uCoatRoughMap, UV(6)).g;
#endif
#ifdef COAT_NORMAL_MAP
  cn = bent(n, uCoatNormalMap, UV(7), uCoat.z);
#endif
  coatRough = min(max(coatRough, 0.045) + max(max(dn.x, dn.y), dn.z), 1.0);
#endif
#ifdef NORMAL_MAP
  n = bent(n, uNormalMap, UV(2), uEmissive.w);
#endif
  rough = min(max(rough, 0.045) + max(max(dn.x, dn.y), dn.z), 1.0);

  vec3 v = normalize(vView);
  vec3 base = color.rgb;
#ifdef SPECULAR
  vec3 f0 = specular;
  vec3 diffuse = base * (1.0 - max(max(f0.r, f0.g), f0.b));
#else
  vec3 diffuse = base * (1.0 - metal);
  vec3 f0 = mix(vec3(F0), base, metal);
#endif
  float nv = sat(dot(n, v));
  vec2 fab = dfg(rough, nv);
  float ess = fab.x + fab.y;

  // The suns (directional lights)
  vec3 outLight = vec3(0.0);
#ifdef GLASS
  // What comes back from the inside. The more light goes through, the less of it there is.
  vec3 inside = vec3(0.0);
#define INSIDE inside
#else
#define INSIDE outLight
#endif
#ifdef COAT
  float cv = sat(dot(cn, v));
  vec3 gloss = vec3(0.0);
#endif
  for (int i = 0; i < SUNS; i++) {
    vec3 l = uSunDir[i], h = normalize(l + v);
    float nl = sat(dot(n, l)), nh = sat(dot(n, h)), vh = sat(dot(v, h));
    float spread = ggx(nl, nv, nh, rough);
    vec3 light = nl * uSun[i];
    float cl = 0.0;
#ifdef COAT
    cl = sat(dot(cn, l));
#endif
    vec3 onCoat = cl * uSun[i];
#ifdef SHADOW
    if (i == 0 && max(nl, cl) > 0.0) {
      float sunny = 1.0 - uStrength * (1.0 - sunlight(at, across.xy / max(-across.z, 0.1 * length(across))));
      light *= sunny;
      onCoat *= sunny;
    }
#endif
    outLight += light * schlick(f0, vh) * spread * (1.0 + f0 * (1.0 / ess - 1.0));
    INSIDE += light * diffuse / PI * (1.0 - schlick(vec3(F0), vh));
#ifdef COAT
    gloss += onCoat * schlick(vec3(0.04), vh) * ggx(cl, cv, sat(dot(cn, h)), coatRough);
#endif
  }

  // Light from the sky and the ground
  vec3 irradiance = mix(uGround, uSky, 0.5 * dot(n, uUp) + 0.5) / PI;
#ifdef AROUND
  irradiance += lightFrom(n, 1.0);
#endif
  float ems = 1.0 - ess;
  float singleD = F0 * fab.x + fab.y;
  float avgD = F0 + (1.0 - F0) * 0.047619;
  float multiD = singleD * avgD / (1.0 - ems * avgD) * ems;
  vec3 indirect = irradiance * diffuse * (1.0 - singleD - multiD);
#ifdef AO_MAP
  float ao = (texture(uAoMap, UV(4)).r - 1.0) * uParams.w + 1.0;
  indirect *= ao;
#endif
  INSIDE += indirect;
#ifdef AROUND
  vec3 once = f0 * fab.x + fab.y, avg = f0 + (1.0 - f0) * 0.047619;
  vec3 mirrored = lightFrom(mix(reflect(-v, n), n, sq(sq(rough))), rough) * once / (1.0 - ems * avg);
#ifdef AO_MAP
  mirrored *= sat(pow(nv + ao, exp2(-16.0 * rough - 1.0)) - 1.0 + ao);
#endif
  outLight += mirrored;
#elif defined(METAL)
  vec3 around = skyAndGround(reflect(-v, n), rough);
#ifdef AO_MAP
  around *= ao;
#endif
  outLight += around * max(f0 - 0.04, 0.0) * (ess + f0 * ems);
#endif

  vec3 emissive = uEmissive.rgb;
#ifdef EMISSIVE_MAP
  emissive *= texture(uEmissiveMap, UV(3)).rgb;
#endif
  outLight += emissive;
#ifdef GLASS
  float glass = uGlass.x, thick = uGlass.y;
#ifdef GLASS_MAP
  glass *= texture(uGlassMap, UV(8)).r;
#endif
#ifdef THICK_MAP
  thick *= texture(uThickMap, UV(9)).g;
#endif
  glass = sat(glass);
  outLight += inside * (1.0 - glass);
  vec4 leaves = uProj * vec4(refract(-v, n, 1.0 / uGlass.w) * thick - vView, 1.0);
  vec4 back = behind(leaves.xy / leaves.w * 0.5 + 0.5, rough * sat(uGlass.w * 2.0 - 2.0));
  vec3 through = glass * diffuse * pow(uTint, vec3(thick * uGlass.z)) * (1.0 - f0 * fab.x - fab.y);
#endif
#ifdef COAT
  vec2 cab = dfg(coatRough, cv);
  vec3 way = reflect(-v, cn);
#ifdef AROUND
  vec3 seen = lightFrom(mix(way, cn, sq(sq(coatRough))), coatRough);
#else
  vec3 seen = skyAndGround(way, coatRough);
#endif
  // At a flat angle a rough coat mirrors more than `dfg` says. This brings it close to the table of
  // three.js, so that the coat gives back about as much as it takes from what is under it.
  seen *= 0.04 * cab.x + cab.y + 0.076 * sqrt(coatRough) * exp2(-8.25 * cv);
#ifdef AO_MAP
  seen *= ao;
#endif
  vec3 under = 1.0 - coat * schlick(vec3(0.04), cv);
  outLight = outLight * under + coat * (gloss + seen);
#ifdef GLASS
  through *= under;
#endif
#endif
#ifdef GLASS
  // What is behind comes from the canvas, so it went through `toned` already.
  outLight = toned(outLight) + through * back.rgb;
  // Where the canvas is empty, the page is seen. It can be made darker, but not be tinted, so the
  // tint is added as it looks on a white page.
  vec3 onBlack = min(srgb(outLight), 1.0);
  vec3 onWhite = min(srgb(outLight + through * (1.0 - back.a)), 1.0), page = onWhite - onBlack;
  float open = min(page.r, min(page.g, page.b));
  outColor = vec4(onWhite - open, 1.0 - open);
#ifdef BLEND
  outColor = vec4(outColor.rgb / max(outColor.a, 0.002), outColor.a * color.a);
#endif
#else
  outColor = vec4(shown(outLight), color.a);
#endif
#endif
}";

/// Goes in front of what a shadow can fall on.
pub const SUNLIGHT: &str = "
#ifdef SHADOW
uniform highp sampler2DShadow uShadowMap;
uniform mat4 uShadow; // from the camera to the map
uniform float uStrength;
vec4 weight(vec4 d) {
  d = max(1.0 - d * d / 16.0, 0.0);
  return d * d;
}
// How much of the sun gets to a place in the map: from 8 x 8 texels, which the GPU mixes by twos.
// The slope is that of the surface, so that it does not throw a shadow on itself.
float sunlight(vec3 at, vec2 slope) {
  float size = float(textureSize(uShadowMap, 0).x);
  vec2 t = at.xy * size - 0.5, f = fract(t);
  const vec4 K = vec4(-3.0, -1.0, 1.0, 3.0);
  vec4 bx = weight(K + 1.0 - f.x), by = weight(K + 1.0 - f.y);
  vec4 wx = weight(K - f.x) + bx, wy = weight(K - f.y) + by;
  vec4 x = (floor(t.x) + 0.5 + K + bx / wx) / size, y = (floor(t.y) + 0.5 + K + by / wy) / size;
  float near = at.z - (0.5 + abs(slope.x) + abs(slope.y)) / size, sum = 0.0;
  for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) {
    vec2 p = vec2(x[i], y[j]);
    sum += wx[i] * wy[j] * textureLod(uShadowMap, vec3(p, min(near + dot(slope, p - at.xy), 1.0)), 0.0);
  }
  return sum / (dot(wx, vec4(1.0)) * dot(wy, vec4(1.0)));
}
#endif
";

/// A floor that shows only the shadow on it. A corner is its place, and its depth in the map.
pub const SHADOW_FLOOR_VERTEX: &str = "
uniform mat4 uMvp, uCorners;
out vec3 vAt;
flat out vec2 vSlope;
void main() {
  vec4 p = uCorners[gl_VertexID];
  vAt = vec3(gl_VertexID % 2, gl_VertexID / 2, p.w);
  vSlope = vec2(uCorners[1].w, uCorners[2].w) - uCorners[0].w;
  gl_Position = uMvp * vec4(p.xyz, 1.0);
}";

pub const SHADOW_FLOOR_FRAGMENT: &str = "
in vec3 vAt;
flat in vec2 vSlope;
out vec4 outColor;
uniform vec4 uColor;
void main() { outColor = vec4(uColor.rgb, uColor.a * (1.0 - sunlight(vAt, vSlope))); }";

/// From what the canvas shows back to light. The texture that it goes to turns light into sRGB.
pub const BEHIND_FRAGMENT: &str = "
uniform sampler2D uCopy;
out vec4 outColor;
void main() {
  vec4 c = texelFetch(uCopy, ivec2(gl_FragCoord.xy), 0);
  vec3 s = c.rgb / max(c.a, 0.002);
  s = mix(pow((s + 0.055) / 1.055, vec3(2.4)), s / 12.92, vec3(lessThanEqual(s, vec3(0.04045))));
  outColor = vec4(s * c.a, c.a);
}";

/// One triangle over a side of the cube. The sides are as GL has them, seen from the middle.
pub const ROOM_VERTEX: &str = "
uniform int uSide;
out vec3 vWay;
void main() {
  vec2 p = vec2(gl_VertexID % 2, gl_VertexID / 2) * 4.0 - 1.0;
  gl_Position = vec4(p, 0.0, 1.0);
  float s = uSide % 2 == 0 ? 1.0 : -1.0;
  vWay = uSide < 2 ? vec3(s, -p.y, -s * p.x) : uSide < 4 ? vec3(p.x, s, s * p.y) : vec3(s * p.x, -p.y, s);
}";

pub const ROOM_FRAGMENT: &str = "
in vec3 vWay;
uniform vec3 uWall;
uniform vec4 uPanels[16]; // for each its color and half of its width, then its place and half of its height
vec3 seen(vec3 way) {
  vec3 color = uWall;
  float near = 1e9;
  for (int i = 0; i < 8; i++) {
    vec4 a = uPanels[i], b = uPanels[i + 8];
    float far = length(b.xyz);
    if (far == 0.0) continue;
    vec3 n = b.xyz / far;
    vec3 x = abs(n.y) > 0.99999 ? vec3(1.0, 0.0, 0.0) : normalize(cross(vec3(0.0, 1.0, 0.0), n));
    float t = far / dot(way, n);
    vec3 p = way * t;
    if (t > 0.0 && t < near && abs(dot(p, x)) < a.w && abs(dot(p, cross(n, x))) < b.w) {
      color = a.rgb;
      near = t;
    }
  }
  return color;
}";

pub const PICTURE_FRAGMENT: &str = "
in vec3 vWay;
uniform highp sampler2D uPicture;
vec3 seen(vec3 way) {
  vec3 n = normalize(way);
  ivec2 size = textureSize(uPicture, 0);
  vec2 at = vec2(atan(n.z, n.x) / 6.283185307 + 0.5, acos(clamp(n.y, -1.0, 1.0)) / 3.141592654);
  vec4 c = texelFetch(uPicture, min(ivec2(at * vec2(size)), size - 1), 0);
  return c.a > 0.0 ? c.rgb * 255.0 * exp2(c.a * 255.0 - 136.0) : vec3(0.0);
}";

pub const AROUND_MAIN: &str = "
out vec4 outColor;
void main() {
  // 16 places in every texel, for smooth edges. More light than this does not fit.
  vec3 sum = vec3(0.0), x = dFdx(vWay) / 4.0, y = dFdy(vWay) / 4.0;
  for (int i = 0; i < 16; i++)
    sum += min(seen(vWay + x * (float(i % 4) - 1.5) + y * (float(i / 4) - 1.5)), 6e4);
  outColor = vec4(sum / 16.0, 1.0);
}";

pub const ROOM_BLUR: &str = "
in vec3 vWay;
out vec4 outColor;
uniform highp samplerCube uSource;
uniform int uLevel;
void main() {
  vec3 n = normalize(vWay);
  if (uLevel == 0) {
    outColor = textureLod(uSource, n, 0.0);
    return;
  }
  vec3 x = normalize(cross(abs(n.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0), n)), y = cross(n, x);
  // The other way round than in `lightFrom`
  float rough = 1.0 - sqrt(max(1.0 - float(uLevel) / 6.0, 0.0)), a2 = rough * rough * rough * rough;
  vec4 sum = vec4(0.0);
  for (int i = 0; i < 256; i++) {
    float u = (float(i) + 0.5) / 256.0, r = float(i) * 2.39996323;
    float c2 = (1.0 - u) / (1.0 + (a2 - 1.0) * u), c = sqrt(c2);
    vec3 h = (x * cos(r) + y * sin(r)) * sqrt(max(1.0 - c2, 0.0)) + n * c;
    // Seen from straight above, as three.js does it too
    vec3 l = 2.0 * c * h - n;
    float nl = dot(n, l), k = c2 * (a2 - 1.0) + 1.0;
    if (nl <= 0.0) continue;
    // The less likely a way is, the more of the 6 * 256 * 256 texels it stands for.
    float level = 0.5 * log2(6.0 * 256.0 * k * k / a2) + 0.5;
    sum += vec4(textureLod(uSource, l, max(level, 0.0)).rgb, 1.0) * nl;
  }
  outColor = sum / sum.a;
}";

/// One triangle over the whole canvas
pub const CANVAS_VERTEX: &str = "
void main() {
  gl_Position = vec4(vec2(gl_VertexID % 2, gl_VertexID / 2) * 4.0 - 1.0, 0.0, 1.0);
}";

/// Colors what is next to the shapes in the mask. The width of the line is in the alpha.
pub const OUTLINE_FRAGMENT: &str = "
out vec4 outColor;
uniform sampler2D uMask;
uniform vec4 uLine;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy), last = textureSize(uMask, 0) - 1;
  if (texelFetch(uMask, p, 0).a > 0.5) discard;
  int r = int(uLine.a);
  for (int x = -r; x <= r; x++) for (int y = -r; y <= r; y++)
    if (x * x + y * y <= r * r + 1
      && texelFetch(uMask, clamp(p + ivec2(x, y), ivec2(0), last), 0).a > 0.5) {
      outColor = vec4(uLine.rgb, 1.0);
      return;
    }
  discard;
}";

/// The lines on the floor.
pub const FLOOR_VERTEX: &str = "
layout(location=0) in vec3 aPos;
layout(location=3) in vec4 aColor;
uniform mat4 uMvp;
out vec4 vColor;
void main() { vColor = aColor; gl_Position = uMvp * vec4(aPos, 1.0); }";

pub const FLOOR_FRAGMENT: &str = "
in vec4 vColor;
out vec4 outColor;
uniform vec4 uColor;
void main() { outColor = vec4(vColor.rgb, vColor.a * uColor.a); }";
