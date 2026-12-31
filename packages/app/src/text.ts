// Every sentence of the page, in both languages. A key that only one of them has is a type error.
import type { Closed, ErrorCode, Skipped } from "lens3";

export type Language = "en" | "ja";

/** What the numbers of a file can stand for */
export type Unit = "mm" | "cm" | "m" | "inch";

/** Whether this is the page in the Mac app */
export const desktop = globalThis.location?.protocol === "lens3:";

/** The ones that are named on the first screen before the list is asked for */
const KNOWN = ["GLB", "glTF", "FBX", "OBJ", "STL"];
/** The formats that open, for the first screen and for files of another kind */
const FORMATS = [
  "GLB",
  "glTF",
  "VRM",
  "FBX",
  "USD",
  "USDZ",
  "DAE",
  "OBJ",
  "STL",
  "PLY",
  "3MF",
  "BVH",
  "VOX",
  "3DS",
  "PMX",
  "PMD",
  "PCD",
  "XYZ",
  "SPLAT",
  "SPZ",
  "OFF",
  "AMF",
  "VRML",
  "X3D",
  "Alembic",
  "STEP",
  "IGES",
  "3DM",
  "FCStd",
  "BREP",
  "SLDPRT",
  "F3D",
  "IPT",
  "CATPart",
  "PRT",
  "PAR",
  "ASM",
  ...(desktop ? ["BLEND"] : []),
];

interface Words {
  other: string;
  view: string;
  tools: string;
  fit: string;
  grid: string;
  menu: string;
  how: string;
  howMouse: string;
  howTouch: string;
  background: string;
  save: string;
  info: string;
  open: string;
  play: string;
  pause: string;
  animations: string;
  time: string;
  model: string;
  dimensions: string;
  noUnit: string;
  points: string;
  splats: string;
  lines: string;
  triangles: string;
  meshes: string;
  bones: string;
  format: string;
  size: string;
  materials: string;
  textured: string;
  colorOnly: string;
  textures: string;
  broken: string;
  ignored: string;
  /** Before the names of files that were not where the model says */
  elsewhere: string;
  drop: string;
  dropTouch: string;
  formats: string;
  opens: string;
  chooseFiles: string;
  chooseFolder: string;
  sample: string;
  kinds: string;
  opensSome: string;
  private: string;
  addFiles: string;
  loading: (name: string) => string;
  cancel: string;
  retry: string;
  close: string;
  closeMissing: string;
  closeSaved: string;
  closeError: string;
  lost: string;
  reload: string;
  saved: string;
  imageSaved: string;
  savedAs: (name: string) => string;
  unsavedMark: string;
  unsavedLost: string;
  addMissing: string;
  notSaved: string;
  edit: string;
  noParts: string;
  noSplatEdit: string;
  tooLargeGlb: string;
  isOriginal: string;
  fileChanged: string;
  loadChanged: string;
  goOn: string;
  seconds: (now: string, all: string) => string;
  files: (size: string, count: number) => string;
  unnamed: (kind: "material" | "animation", number: number) => string;
  missing: (count: number) => string;
  waiting: (count: number) => string;
  names: (names: readonly string[]) => string;
  more: (count: number) => string;
  /** Surfaces that could not be read */
  faces: (count: number) => string;
  /** For formats that were never tried with a file of the program */
  untried: (program: string) => string;
  opened: (name: string) => string;
  errors: Record<ErrorCode, string>;
  closed: Record<Closed, string>;
  /** In the Mac app, which has Blender open these files */
  noBlender: string;
  /** The user did not want the Blender that is there. */
  otherBlender: string;
  /** What a file can have that is not shown */
  parts: Record<
    | `vrm:${"expressions" | "springs" | "toon" | "constraints"}`
    | Exclude<Skipped, `faces:${number}`>,
    string
  >;
}

const en: Words = {
  other: "日本語",
  view: "3D view. Arrow keys turn, Shift and arrow keys move, plus and minus zoom, F fits, Space plays and pauses.",
  tools: "View",
  fit: "Fit",
  grid: "Grid",
  menu: "More",
  how: "Controls",
  howMouse: "Drag to turn, right-drag to move, scroll to zoom.",
  howTouch: "One finger to turn, two fingers to move, pinch to zoom.",
  background: "Background",
  save: "Save image",
  info: "Info",
  open: "Open another",
  play: "Play",
  pause: "Pause",
  animations: "Animations",
  time: "Time",
  model: "Model",
  dimensions: "W × H × D",
  noUnit: "no unit",
  points: "Points",
  splats: "Splats",
  lines: "Lines",
  triangles: "Triangles",
  meshes: "Meshes",
  bones: "Bones",
  format: "Format",
  size: "File size",
  materials: "Materials",
  textured: "textured",
  colorOnly: "color only",
  textures: "Textures",
  broken: "cannot be read",
  ignored: "Not shown",
  elsewhere: "Found in another place",
  drop: "Drop a 3D model here",
  dropTouch: "Open a 3D model",
  formats: FORMATS.join(", "),
  opens: `These can be opened: ${FORMATS.join(", ")}.`,
  chooseFiles: "Choose files",
  chooseFolder: "Choose a folder",
  sample: "Try a sample",
  kinds: `${KNOWN.join(", ")} and ${FORMATS.length - KNOWN.length} more formats`,
  opensSome: `These can be opened: ${KNOWN.join(", ")} and ${FORMATS.length - KNOWN.length} more formats.`,
  private: "Your files are never uploaded. They open only in this browser.",
  addFiles: "Add files",
  loading: (name) => (name ? `Loading ${name}…` : "Loading…"),
  cancel: "Cancel",
  retry: "Try again",
  close: "Close",
  closeMissing: "Close the note about missing files",
  closeSaved: "Close the note about saving",
  closeError: "Close the error",
  lost: "The connection to the GPU was lost.",
  reload: "Reload",
  saved: "Saved.",
  imageSaved: "Image saved.",
  savedAs: (name) => `Started downloading ${name}.`,
  unsavedMark: "Unsaved",
  unsavedLost: "Unsaved changes can no longer be saved.",
  addMissing: "Add missing files",
  notSaved: "It could not be saved.",
  edit: "Edit",
  noParts: "There are no parts left to save.",
  noSplatEdit: "Gaussian splats cannot be edited.",
  tooLargeGlb: "This is too large for a GLB.",
  isOriginal: "The original file cannot be replaced. Choose another name.",
  fileChanged: "The original file has changed.",
  loadChanged: "Reload (loses your changes)",
  goOn: "Go on",
  seconds: (now, all) => `${now} / ${all} s`,
  files: (size, count) => `${size}, ${count} files`,
  unnamed: (kind, number) => `${kind === "material" ? "Material" : "Animation"} ${number}`,
  missing: (count) => (count === 1 ? "1 file is missing" : `${count} files are missing`),
  waiting: (count) =>
    count === 1
      ? "The shape is in a file that is missing"
      : "The shape is in files that are missing",
  names: (names) => names.join(", "),
  more: (count) => `and ${count} more`,
  faces: (count) => (count === 1 ? "1 surface" : `${count} surfaces`),
  untried: (program) =>
    `lens3 was never tried with a real file of ${program}, so parts may be missing or wrong.`,
  opened: (name) => `${name} is open`,
  errors: {
    truncated: "This file ends in the middle. It may not have been copied completely.",
    format: "This format cannot be opened.",
    version: "This is an older glTF. Only version 2.0 can be opened.",
    broken: "This file is broken.",
    empty: "There is nothing to show in this file.",
    "too-large": "This model needs more memory than there is.",
    missing: "Files with the shape are missing.",
    part: "The decoder for this model could not be loaded.",
    read: "This file cannot be read.",
    gpu: "The GPU could not show this model.",
    crashed: "lens3 stopped on this file. Reload to open another file.",
  },
  closed: {
    max: "3ds Max files cannot be opened. Export the model from 3ds Max as FBX or GLB.",
    maya: "Maya files cannot be opened. Export the model from Maya as FBX or GLB.",
    c4d: "Cinema 4D files cannot be opened. Export the model from Cinema 4D as FBX or GLB.",
    ifc: "IFC files cannot be opened. Export the model as GLB or FBX from the app that made it.",
    blend:
      "Blender files cannot be opened in a browser. In Blender, choose File > Export > glTF 2.0 (.glb/.gltf), and open that file. The Mac app of lens3 opens them when Blender is installed.",
    skp: "SketchUp files cannot be opened. Export the model from SketchUp as GLB or DAE.",
  },
  otherBlender: "Only Blender can read this file, and you chose not to use it.",
  noBlender:
    "Only Blender can read this file, and it is not on this Mac. Install Blender and open the file again. Or have it exported in Blender with File > Export > glTF 2.0 (.glb/.gltf), and open that file.",
  parts: {
    "vrm:expressions": "VRM expressions",
    "vrm:springs": "VRM swaying parts",
    "vrm:toon": "VRM toon shading (shown with plain shading)",
    "vrm:constraints": "VRM constraints",
    animations: "some of the animations",
    "bump-maps": "bump maps",
    caches: "shapes from cache files",
    constraints: "constraints",
    curves: "curves and curved surfaces",
    "face-colors": "colors of faces",
    hidden: "hidden parts",
    images: "images on the surface",
    instances: "some of the copies of a part",
    intensity: "how strong the light came back",
    lights: "lights",
    lines: "lines and single points",
    lods: "simpler versions for far away",
    materials: "parts of the materials",
    "morph-steps": "steps between morph targets",
    "occlusion-maps": "occlusion maps",
    "opacity-maps": "transparency from an image",
    parts: "parts of the model",
    "roughness-maps": "metalness and roughness maps",
    skins: "a second set of bones on a mesh",
    splats: "splats (shown as points)",
    subdivision: "finer surfaces from subdivision",
    "texture-layers": "layers of textures",
    "uv-sets": "texture coordinates after the second set",
    "vertex-colors": "colors of vertices under a texture",
  },
};

const ja: Words = {
  other: "English",
  view: "3D の表示。矢印キーで回す、Shift と矢印キーで横にずらす、+ と - で近づく・離れる、F で全体を表示、スペースで再生・一時停止。",
  tools: "表示",
  fit: "全体を表示",
  grid: "床の線",
  menu: "その他",
  how: "操作方法",
  howMouse: "ドラッグで回転、右ドラッグで移動、スクロールで拡大・縮小",
  howTouch: "1 本指で回転、2 本指で移動、ピンチで拡大・縮小",
  background: "背景",
  save: "画像を保存",
  info: "情報",
  open: "別のファイルを開く",
  play: "再生",
  pause: "一時停止",
  animations: "動き",
  time: "時間",
  model: "モデル",
  dimensions: "幅 × 高さ × 奥行",
  noUnit: "単位なし",
  points: "点",
  splats: "スプラット",
  lines: "線",
  triangles: "三角形",
  meshes: "部品",
  bones: "骨",
  format: "形式",
  size: "ファイルサイズ",
  materials: "材質",
  textured: "画像",
  colorOnly: "色だけ",
  textures: "テクスチャ",
  broken: "読めない画像",
  ignored: "表示していないもの",
  elsewhere: "別の場所で見つけたファイル",
  drop: "3D モデルをここにドロップ",
  dropTouch: "3D モデルを開く",
  formats: FORMATS.join("・"),
  opens: `開ける形式: ${FORMATS.join("・")}`,
  chooseFiles: "ファイルを選ぶ",
  chooseFolder: "フォルダを選ぶ",
  sample: "見本を開く",
  kinds: `${KNOWN.join("・")} ほか ${FORMATS.length - KNOWN.length} 形式`,
  opensSome: `開ける形式: ${KNOWN.join("・")} ほか ${FORMATS.length - KNOWN.length} 形式`,
  private: "ファイルは送信されません。このブラウザの中だけで開きます。",
  addFiles: "ファイルを追加",
  loading: (name) => (name ? `${name} を読み込み中…` : "読み込み中…"),
  cancel: "やめる",
  retry: "もう一度",
  close: "閉じる",
  closeMissing: "不足ファイルの知らせを閉じる",
  closeSaved: "保存の知らせを閉じる",
  closeError: "エラーを閉じる",
  lost: "GPU の接続が切れました。",
  reload: "読み込み直す",
  saved: "保存しました。",
  imageSaved: "画像を保存しました。",
  savedAs: (name) => `${name} のダウンロードを始めました。`,
  unsavedMark: "未保存",
  unsavedLost: "未保存の変更はもう保存できません。",
  addMissing: "不足ファイルを追加",
  notSaved: "保存できませんでした。",
  edit: "編集",
  noParts: "部品が 1 つも無いので保存できません。",
  noSplatEdit: "Gaussian Splat は編集できません。",
  tooLargeGlb: "大きすぎて GLB にできません。",
  isOriginal: "元のファイルには上書きできません。別の名前にしてください。",
  fileChanged: "元のファイルが変わりました。",
  loadChanged: "読み直す（変更は消えます）",
  goOn: "このまま続ける",
  seconds: (now, all) => `${now} / ${all} 秒`,
  files: (size, count) => `${size}（${count} 個）`,
  unnamed: (kind, number) => `${kind === "material" ? "材質" : "動き"} ${number}`,
  missing: (count) => `ファイルが ${count} 個見つかりません`,
  waiting: () => "形の入ったファイルが見つかりません",
  names: (names) => names.join("、"),
  more: (count) => `ほか ${count} 個`,
  faces: (count) => `読めなかった面 ${count} 枚`,
  untried: (program) =>
    `${program} の実物のファイルでは確かめていません。欠けや誤りがあるかもしれません。`,
  opened: (name) => `${name} を開きました`,
  errors: {
    truncated: "ファイルが途中で切れています。コピーが終わっていないかもしれません。",
    format: "この形式は開けません。",
    version: "古い版の glTF です。開けるのは 2.0 だけです。",
    broken: "ファイルが壊れています。",
    empty: "このファイルには、表示するものがありません。",
    "too-large": "モデルが大きすぎて、メモリに入りません。",
    missing: "形の入ったファイルが見つかりません。",
    part: "このモデルを開くための部品を読み込めませんでした。",
    read: "ファイルを読めません。",
    gpu: "GPU でこのモデルを表示できませんでした。",
    crashed:
      "このファイルで lens3 が止まりました。別のファイルを開くには、読み込み直してください。",
  },
  closed: {
    max: "3ds Max のファイルは開けません。3ds Max から FBX か GLB で書き出してください。",
    maya: "Maya のファイルは開けません。Maya から FBX か GLB で書き出してください。",
    c4d: "Cinema 4D のファイルは開けません。Cinema 4D から FBX か GLB で書き出してください。",
    ifc: "IFC は開けません。作ったソフトから GLB か FBX で書き出してください。",
    blend:
      "Blender のファイルはブラウザでは開けません。Blender で「ファイル」>「エクスポート」>「glTF 2.0 (.glb/.gltf)」を選んで書き出し、そのファイルを開いてください。lens3 の Mac アプリなら、Blender が入っていれば開けます。",
    skp: "SketchUp のファイルは開けません。SketchUp から GLB か DAE で書き出してください。",
  },
  otherBlender: "このファイルを読めるのは Blender だけですが、使わないことにしました。",
  noBlender:
    "このファイルを読めるのは Blender だけですが、この Mac には Blender が入っていません。Blender を入れてから、もう一度開いてください。または、Blender で「ファイル」>「エクスポート」>「glTF 2.0 (.glb/.gltf)」を選んで書き出してもらい、そのファイルを開いてください。",
  parts: {
    "vrm:expressions": "VRM の表情",
    "vrm:springs": "VRM の揺れもの",
    "vrm:toon": "VRM のアニメ調の塗り（ふつうの塗りで表示）",
    "vrm:constraints": "VRM の骨の連動",
    animations: "動きの一部",
    "bump-maps": "凹凸の画像（バンプ）",
    caches: "別ファイルに記録した形の動き",
    constraints: "コンストレイント",
    curves: "曲線と曲面",
    "face-colors": "面ごとの色",
    hidden: "非表示の部品",
    images: "表面の画像",
    instances: "並べた複製の一部",
    intensity: "反射の強さ",
    lights: "ライト",
    lines: "線と単独の点",
    lods: "遠くで使う簡単な形",
    materials: "材質の一部",
    "morph-steps": "変形の途中の形",
    "occlusion-maps": "陰の画像",
    "opacity-maps": "透明度の画像",
    parts: "モデルの一部",
    "roughness-maps": "金属・粗さの画像",
    skins: "1 つの部品の 2 組目以降の骨",
    splats: "スプラット（点で表示）",
    subdivision: "面を細かく分けた丸み",
    "texture-layers": "重ねたテクスチャ",
    "uv-sets": "3 組目以降の UV",
    "vertex-colors": "テクスチャに重なる頂点の色",
  },
};

export const words: Record<Language, Words> = { en, ja };
export type { Words };
/** The words that are plain text, for the elements that say so in the page */
export type Plain = { [K in keyof Words]: Words[K] extends string ? K : never }[keyof Words];
