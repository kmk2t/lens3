// Every sentence of the page, in both languages. A key that only one of them has is a type error.
// scripts/pages.ts writes the plain ones into index.html, where they are without JavaScript too.
import type { Closed, ErrorCode } from "miru3d";
import type { Language } from "../site/bar.ts";

/** How many formats docs/formats.md lists */
export const COUNT = 25;

interface Words {
  title: string;
  description: string;
  heading: string;
  copy: string;
  copied: string;
  copyCode: string;
  samples: string;
  dinos: string;
  orrery: string;
  house: string;
  knot: string;
  open: string;
  private: string;
  view: string;
  hintMouse: string;
  hintTouch: string;
  fit: string;
  play: string;
  pause: string;
  time: string;
  seconds: (now: string, all: string) => string;
  drop: string;
  loading: string;
  opened: (name: string) => string;
  close: string;
  reload: string;
  addFiles: string;
  missing: (names: string) => string;
  triangles: (count: string) => string;
  splats: (count: string) => string;
  points: (count: string) => string;
  lines: (count: string) => string;
  look: string;
  lookShort: string;
  light: string;
  day: string;
  studio: string;
  evening: string;
  plain: string;
  shadows: string;
  tone: string;
  exposure: string;
  closer: string;
  whole: string;
  glass: string;
  coat: string;
  metal: string;
  splatNote: string;
  code: string;
  codeShort: string;
  codeBlock: string;
  noWebgl: string;
  noStart: string;
  errors: Record<ErrorCode, string>;
  /** `format` when none of the files is a model at all */
  noModel: string;
  closed: Record<Closed, string>;
}

const en: Words = {
  title: "miru3d – a 3D model viewer for a canvas",
  description: `Show 3D models on your page with three lines of code. miru3d opens ${COUNT} kinds of files, from GLB to Gaussian splats, in the browser.`,
  heading: "Three lines of code put a 3D model on your page.",
  copy: "Copy",
  copied: "Copied",
  copyCode: "Copy the code",
  samples: "Models to try",
  dinos: "Dinosaurs",
  orrery: "Orrery",
  house: "House",
  knot: "Knot",
  open: "Open your file",
  private: "It stays on this device",
  view: "3D view. Arrow keys turn, Shift and arrow keys move, plus and minus zoom, F fits, Space plays and pauses.",
  hintMouse: "Drag to turn, scroll to zoom",
  hintTouch: "One finger turns, two zoom",
  fit: "Fit",
  play: "Play",
  pause: "Pause",
  time: "Time in the animation",
  seconds: (now, all) => `${now} of ${all} seconds`,
  drop: "Drop it to open",
  loading: "Opening…",
  opened: (name) => `${name} is open`,
  close: "Close",
  reload: "Reload the page",
  addFiles: "Add files",
  missing: (names) => `The model is shown without files that it asks for: ${names}`,
  triangles: (count) => `${count} triangles`,
  splats: (count) => `${count} splats`,
  points: (count) => `${count} points`,
  lines: (count) => `${count} lines`,
  look: "How it looks",
  lookShort: "Look",
  light: "Light",
  day: "Day",
  studio: "Studio",
  evening: "Evening",
  plain: "Default",
  shadows: "Shadows",
  tone: "Tone mapping",
  exposure: "Exposure",
  closer: "Look closer",
  whole: "All of it",
  glass: "Glass",
  coat: "Clear coat",
  metal: "Metal",
  splatNote: "Splats bring their own light, so these switches do not change this model.",
  code: "The code for this",
  codeShort: "Code",
  codeBlock: "Code",
  noStart: "miru3d could not be loaded. Check the connection, and load the page again.",
  noWebgl: "This browser cannot draw in 3D here: miru3d needs WebGL2. The rest of the page works.",
  errors: {
    truncated: "This file ends in the middle. It may not have been copied completely.",
    format: "miru3d cannot open this format.",
    version: "This is an older glTF. Only version 2.0 can be opened.",
    broken: "This file is broken, so it cannot be shown.",
    empty: "There is nothing to show in this file.",
    "too-large": "This model needs more memory than a page can have.",
    missing: "The shape is in other files. Add them:",
    part: "A part of miru3d for this format could not be loaded. Check the connection and try again.",
    read: "This file cannot be read.",
    gpu: "The GPU could not show this model.",
    crashed: "miru3d stopped on this file. Reload the page to go on.",
  },
  noModel: "This is not a 3D model that miru3d knows.",
  closed: {
    max: "miru3d cannot open 3ds Max files. Export the model as FBX or GLB.",
    maya: "miru3d cannot open Maya files. Export the model as FBX or GLB.",
    c4d: "miru3d cannot open Cinema 4D files. Export the model as FBX or GLB.",
    ifc: "miru3d cannot open IFC files. Export the model as GLB or FBX.",
    blend: "A browser cannot open Blender files. In Blender, export the model as glTF 2.0 (.glb).",
    skp: "miru3d cannot open SketchUp files. Export the model as GLB or DAE.",
  },
};

const ja: Words = {
  title: "miru3d – canvas に 3D モデルを出すビューア",
  description: `3 行のコードで、ページに 3D モデルを出せます。miru3d は GLB から Gaussian splat まで、${COUNT} 種類のファイルをブラウザで開きます。`,
  heading: "3 行のコードで、ページに 3D モデルを。",
  copy: "コピー",
  copied: "コピーしました",
  copyCode: "コードをコピー",
  samples: "見本のモデル",
  dinos: "恐竜",
  orrery: "太陽系儀",
  house: "家",
  knot: "結び目",
  open: "自分のファイルを開く",
  private: "どこにも送信しません",
  view: "3D の表示。矢印キーで回す、Shift と矢印キーで横にずらす、+ と - で近づく・離れる、F で全体を表示、スペースで再生・一時停止。",
  hintMouse: "ドラッグで回す、スクロールで寄る",
  hintTouch: "1 本指で回す、2 本指で寄る",
  fit: "全体を表示",
  play: "再生",
  pause: "一時停止",
  time: "アニメーションの時間",
  seconds: (now, all) => `${all} 秒のうち ${now} 秒`,
  drop: "ここで離すと開きます",
  loading: "開いています…",
  opened: (name) => `${name} を開きました`,
  close: "閉じる",
  reload: "ページを読み直す",
  addFiles: "ファイルを足す",
  missing: (names) => `モデルが使うファイルが足りないまま表示しています: ${names}`,
  triangles: (count) => `三角形 ${count}`,
  splats: (count) => `スプラット ${count}`,
  points: (count) => `点 ${count}`,
  lines: (count) => `線 ${count}`,
  look: "見え方",
  lookShort: "見え方",
  light: "光",
  day: "昼",
  studio: "スタジオ",
  evening: "夕方",
  plain: "設定なし",
  shadows: "影",
  tone: "トーンマッピング",
  exposure: "露出",
  closer: "近くで見る",
  whole: "全体",
  glass: "ガラス",
  coat: "クリアコート",
  metal: "金属",
  splatNote: "スプラットは光も含めて記録したものなので、このモデルの見え方は変わりません。",
  code: "いまの見え方のコード",
  codeShort: "コード",
  codeBlock: "コード",
  noStart: "miru3d を読み込めませんでした。通信を確かめて、ページを読み直してください。",
  noWebgl:
    "このブラウザでは 3D を表示できません。miru3d には WebGL2 が必要です。ページのほかの部分は読めます。",
  errors: {
    truncated: "ファイルが途中で切れています。コピーが終わっていないかもしれません。",
    format: "この形式は miru3d では開けません。",
    version: "古い版の glTF です。開けるのは 2.0 だけです。",
    broken: "ファイルが壊れていて、表示できません。",
    empty: "このファイルには、表示するものがありません。",
    "too-large": "モデルが大きすぎて、ページで使えるメモリに入りません。",
    missing: "形の入ったファイルが別にあります。次のファイルを足してください:",
    part: "この形式を読む部品を読み込めませんでした。通信を確かめて、もう一度開いてください。",
    read: "ファイルを読めません。",
    gpu: "GPU でこのモデルを表示できませんでした。",
    crashed: "このファイルで miru3d が止まりました。続けるには、ページを読み直してください。",
  },
  noModel: "miru3d の知っている 3D モデルではありません。",
  closed: {
    max: "3ds Max のファイルは開けません。FBX か GLB で書き出してください。",
    maya: "Maya のファイルは開けません。FBX か GLB で書き出してください。",
    c4d: "Cinema 4D のファイルは開けません。FBX か GLB で書き出してください。",
    ifc: "IFC は開けません。GLB か FBX で書き出してください。",
    blend:
      "Blender のファイルはブラウザでは開けません。Blender で glTF 2.0 (.glb) に書き出してください。",
    skp: "SketchUp のファイルは開けません。GLB か DAE で書き出してください。",
  },
};

export const words: Record<Language, Words> = { en, ja };
export type { Words };
/** The words that are plain text, for the elements that name them */
export type Plain = { [K in keyof Words]: Words[K] extends string ? K : never }[keyof Words];
