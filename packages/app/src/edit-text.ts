// The sentences of the editing screen, in both languages. They load with it, not with the page.
import type { Language, Unit, Words } from "./text.ts";

export interface EditWords {
  editTools: string;
  undo: string;
  redo: string;
  saveGlb: string;
  saveVrm: string;
  done: string;
  path: string;
  whole: string;
  hint: string;
  single: string;
  onBones: string;
  position: string;
  quarter: string;
  toFloor: string;
  /** The longest side */
  extent: string;
  partList: string;
  several: string;
  moreParts: (count: number) => string;
  nextParts: (count: number) => string;
  remove: (count: number) => string;
  removeShort: string;
  /** The name can be "". */
  material: (name: string) => string;
  color: string;
  metal: string;
  roughness: string;
  opacity: string;
  image: string;
  onePart: string;
  chosenParts: (count: number) => string;
  allParts: (count: number) => string;
  kept: string;
  dropped: string;
  noSteps: string;
  /** Before the names of files that were not where the model says: what a save has, and has not */
  elsewhere: string;
  leftOut: string;
  unsaved: string;
  unchanged: string;
  dontSave: string;
  keepEditing: string;
  whichUnit: string;
  units: Record<Unit, string>;
  height: (number: string, unit: string) => string;
  width: (number: string, unit: string) => string;
  /** For a part without a name */
  part: (number: number) => string;
  folds: { parts: string; numbers: string; details: string };
  undone: string;
  redone: string;
  removed: (name: string) => string;
}

export type AllWords = Words & EditWords;

const en: EditWords = {
  editTools: "Editing",
  undo: "Undo",
  redo: "Redo",
  saveGlb: "Save as GLB",
  saveVrm: "Save as VRM",
  done: "Close editor",
  path: "Selected",
  whole: "Whole model",
  hint: "Select a part to move, paint or delete it.",
  single: "This model is one shape, so it moves as a whole.",
  onBones: "Bones move this part, so everything on the same bones moves with it.",
  position: "Position",
  quarter: "Turn 90°",
  toFloor: "Put on the floor",
  extent: "Size",
  partList: "Parts",
  several: "Select several",
  moreParts: (count) => `and ${count} more`,
  nextParts: (count) => `Show ${count} more`,
  remove: (count) => (count > 1 ? `Delete the ${count} chosen parts` : "Delete part"),
  removeShort: "Delete",
  material: (name) => (name ? `Material: ${name}` : "Material"),
  color: "Color",
  metal: "Metal",
  roughness: "Roughness",
  opacity: "Opacity",
  image: "Use the image",
  onePart: "Only this part",
  chosenParts: (count) => `The ${count} chosen parts`,
  allParts: (count) => `All ${count} with this material`,
  kept: "Not shown, but kept when you save:",
  dropped: "Not part of the GLB:",
  noSteps: "Dimensions and the steps of the CAD file are not part of a GLB.",
  elsewhere: "Found in another place, and saved with the model:",
  leftOut: "Found in another place, and not saved, because nothing uses it:",
  unsaved: "Save your changes?",
  unchanged: "Your original file is not changed.",
  dontSave: "Don’t save",
  keepEditing: "Keep editing",
  whichUnit: "What are the numbers in this file?",
  units: { mm: "mm", cm: "cm", m: "m", inch: "inches" },
  height: (number, unit) => `Height ${number} ${unit}`,
  width: (number, unit) => `Width ${number} ${unit}`,
  part: (number) => `Part ${number}`,
  folds: { parts: "Parts", numbers: "Numbers", details: "Color & material" },
  undone: "Undone.",
  redone: "Redone.",
  removed: (name) => `Deleted ${name}.`,
};

const ja: EditWords = {
  editTools: "編集の道具",
  undo: "元に戻す",
  redo: "やり直す",
  saveGlb: "GLB で保存",
  saveVrm: "VRM で保存",
  done: "編集を閉じる",
  path: "選んでいるもの",
  whole: "モデル全体",
  hint: "部品を選ぶと、動かす・色を変える・消すができます。",
  single: "このモデルは 1 つの形なので、全体で動きます。",
  onBones: "骨で動く部品なので、同じ骨につながる部品も一緒に動きます。",
  position: "位置",
  quarter: "90° 回す",
  toFloor: "床に置く",
  extent: "大きさ",
  partList: "部品",
  several: "複数選ぶ",
  moreParts: (count) => `ほか ${count} 個`,
  nextParts: (count) => `さらに ${count} 個を表示`,
  remove: (count) => (count > 1 ? `選んだ ${count} 個を削除` : "この部品を削除"),
  removeShort: "削除",
  material: (name) => (name ? `材質: ${name}` : "材質"),
  color: "色",
  metal: "金属",
  roughness: "ざらつき",
  opacity: "不透明度",
  image: "画像を使う",
  onePart: "この部品だけ",
  chosenParts: (count) => `選んだ ${count} 個`,
  allParts: (count) => `同じ材質の ${count} 個`,
  kept: "表示していないもの（保存すると残ります）:",
  dropped: "GLB に入らないもの:",
  noSteps: "寸法や作った手順は GLB に入りません。",
  elsewhere: "別の場所で見つけたファイル（保存すると入ります）:",
  leftOut: "別の場所で見つけたファイル（使われていないので、保存に入りません）:",
  unsaved: "変更を保存しますか？",
  unchanged: "元のファイルは変わりません。",
  dontSave: "保存しない",
  keepEditing: "編集に戻る",
  whichUnit: "もとの数字の単位はどれですか？",
  units: { mm: "mm", cm: "cm", m: "m", inch: "インチ" },
  height: (number, unit) => `高さ ${number} ${unit}`,
  width: (number, unit) => `幅 ${number} ${unit}`,
  part: (number) => `部品 ${number}`,
  folds: { parts: "部品", numbers: "数値", details: "色と材質" },
  undone: "元に戻しました。",
  redone: "やり直しました。",
  removed: (name) => `${name} を削除しました。`,
};

export const editWords: Record<Language, EditWords> = { en, ja };
