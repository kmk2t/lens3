// Every sentence of the page, in both languages. A key that only one of them has is a type error.
// vite.config.ts writes the English ones into index.html, for readers without JavaScript.
import type { Closed, ErrorCode } from "miru3d";

export type Language = "en" | "ja";

/** The names of what opens, as in the table of the README */
export const FORMATS = {
  scenes: ["GLB", "glTF", "VRM", "FBX", "USD", "USDZ", "DAE", "Alembic"],
  shapes: ["OBJ", "STL", "PLY", "3MF", "3DS", "OFF", "AMF", "VRML", "X3D"],
  others: ["SPLAT", "SPZ", "PCD", "XYZ", "VOX", "BVH", "PMX", "PMD"],
};
const COUNT = Object.values(FORMATS).flat().length;

interface Words {
  title: string;
  description: string;
  other: string;
  skip: string;
  heading: string;
  lead: string;
  install: string;
  copy: string;
  copied: string;
  copyCode: string;
  samples: string;
  dinos: string;
  orrery: string;
  house: string;
  knot: string;
  dinosKind: string;
  orreryKind: string;
  houseKind: string;
  knotKind: string;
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
  lookLead: string;
  light: string;
  day: string;
  dayNote: string;
  studio: string;
  studioNote: string;
  evening: string;
  eveningNote: string;
  plain: string;
  plainNote: string;
  shadows: string;
  shadowsNote: string;
  tone: string;
  toneNote: string;
  exposure: string;
  closer: string;
  whole: string;
  glass: string;
  coat: string;
  metal: string;
  splatNote: string;
  code: string;
  codeLead: string;
  codeBlock: string;
  formats: string;
  formatsLead: string;
  scenes: string;
  shapes: string;
  others: string;
  formatsNote: string;
  formatsMore: string;
  start: string;
  startLead: string;
  facts: string[];
  npm: string;
  github: string;
  docs: string;
  licenses: string;
  noWebgl: string;
  errors: Record<ErrorCode, string>;
  /** `format` when none of the files is a model at all */
  noModel: string;
  closed: Record<Closed, string>;
}

const en: Words = {
  title: "miru3d – a 3D model viewer for a canvas",
  description: `Show 3D models on your page with three lines of code. miru3d opens ${COUNT} kinds of files, from GLB to Gaussian splats, in the browser.`,
  other: "日本語",
  skip: "Skip to the text",
  heading: "Three lines of code put a 3D model on your page.",
  lead: `miru3d opens ${COUNT} kinds of 3D files right in the browser. This page runs on it: turn the model, switch the light, or drop in a file of your own.`,
  install: "Command to install",
  copy: "Copy",
  copied: "Copied",
  copyCode: "Copy the code",
  samples: "Models to try",
  dinos: "Dinosaurs",
  orrery: "Orrery",
  house: "House",
  knot: "Knot",
  dinosKind: "GLB, soft and moving",
  orreryKind: "GLB, metal and glass",
  houseKind: "VOX, voxels",
  knotKind: "SPZ, splats",
  open: "Open your file",
  private: "Your file stays on this device. Nothing is uploaded.",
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
  look: "Change how it looks",
  lookLead: "Each switch is an option of the viewer. The code below follows along.",
  light: "Light",
  day: "Day",
  dayNote: "A high sun, with the blue of the sky and a warm ground.",
  studio: "Studio",
  studioNote: "Large soft lamps. Metal and glass mirror them.",
  evening: "Evening",
  eveningNote: "A low sun from behind, and long shadows.",
  plain: "Default",
  plainNote: "The light that you get without any option.",
  shadows: "Shadows",
  shadowsNote: "Soft ones, on the model and on the floor",
  tone: "Tone mapping",
  toneNote: "Keeps detail in what is brighter than white",
  exposure: "Exposure",
  closer: "Look closer",
  whole: "All of it",
  glass: "Glass",
  coat: "Clear coat",
  metal: "Metal",
  splatNote: "Splats bring their own light, so these switches do not change this model.",
  code: "The code for what you see",
  codeLead: "Copy it into your page. It changes with the model and the switches.",
  codeBlock: "Code",
  formats: `${COUNT} formats`,
  formatsLead:
    "glTF opens right away. Each of the others has a part of its own, which is loaded with the first file that needs it.",
  scenes: "Scenes and characters",
  shapes: "Shapes and 3D printing",
  others: "Splats, points, voxels and motion",
  formatsNote:
    "An OBJ or a .gltf often needs its images and other files: choose them together, or drop the whole folder.",
  formatsMore: "What is shown of each format",
  start: "Use it in your project",
  startLead: "ES modules with types. Vite 8 needs no settings.",
  facts: [
    "No dependencies",
    "Less than 170 KB with gzip to show a GLB",
    "Turns with the mouse, touch and keys",
    "MIT license",
  ],
  npm: "miru3d on npm",
  github: "Source on GitHub",
  docs: "All options, in the README",
  licenses: "Licenses of the code on this page",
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
  other: "English",
  skip: "説明へ進む",
  heading: "3 行のコードで、ページに 3D モデルを。",
  lead: `miru3d は、${COUNT} 種類の 3D ファイルをブラウザの中で開くビューアです。このページも miru3d で動いています。モデルを回す、光を変える、手元のファイルを落とす、どれもここで試せます。`,
  install: "インストールのコマンド",
  copy: "コピー",
  copied: "コピーしました",
  copyCode: "コードをコピー",
  samples: "見本のモデル",
  dinos: "恐竜",
  orrery: "天球儀",
  house: "家",
  knot: "結び目",
  dinosKind: "GLB・ぷにぷに動く",
  orreryKind: "GLB・金属とガラス",
  houseKind: "VOX・ボクセル",
  knotKind: "SPZ・スプラット",
  open: "自分のファイルを開く",
  private: "ファイルはこの端末の中だけで開きます。送信はしません。",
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
  look: "見え方を変える",
  lookLead: "スイッチは、どれもビューアの設定です。下のコードも一緒に変わります。",
  light: "光",
  day: "昼",
  dayNote: "高い太陽と、空の青、地面の暖かい照り返しです。",
  studio: "スタジオ",
  studioNote: "大きくやわらかい照明です。金属やガラスに映ります。",
  evening: "夕方",
  eveningNote: "後ろからの低い太陽で、影が長く伸びます。",
  plain: "設定なし",
  plainNote: "何も設定しないときの光です。",
  shadows: "影",
  shadowsNote: "モデルと床に落ちる、ふちのやわらかい影",
  tone: "トーンマッピング",
  toneNote: "白より明るい所の濃淡を残します",
  exposure: "露出",
  closer: "近くで見る",
  whole: "全体",
  glass: "ガラス",
  coat: "クリアコート",
  metal: "金属",
  splatNote: "スプラットは光も含めて記録したものなので、このモデルの見え方は変わりません。",
  code: "いまの見え方を作るコード",
  codeLead: "そのままページに貼れます。モデルとスイッチに合わせて変わります。",
  codeBlock: "コード",
  formats: `開ける形式は ${COUNT} 種類`,
  formatsLead:
    "glTF はすぐに開きます。ほかの形式を読む部品は分かれていて、そのファイルを初めて開くときにだけ読み込みます。",
  scenes: "シーンとキャラクター",
  shapes: "形・3D プリント",
  others: "スプラット・点群・ボクセル・動き",
  formatsNote:
    "OBJ や .gltf は、画像などの別のファイルを使うことがあります。一緒に選ぶか、フォルダごと落としてください。",
  formatsMore: "形式ごとに表示できるもの（英語）",
  start: "自分のページで使う",
  startLead: "型つきの ES モジュールです。Vite 8 なら設定は要りません。",
  facts: [
    "依存パッケージなし",
    "GLB の表示に要るのは gzip で 170 KB 未満",
    "マウス・指・キーボードで操作できる",
    "MIT ライセンス",
  ],
  npm: "npm の miru3d",
  github: "GitHub のソース",
  docs: "すべての設定（README・英語）",
  licenses: "このページのコードのライセンス",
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
