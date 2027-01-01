// The examples, in the order of the list. Each has a folder of its name with its page, its code and
// its picture. The list, the menu and the pages are made from this.
import type { Entry, Text } from "../site/bar.ts";

export const FROM = ["miru3d", "miru3d/importers", "miru3d/edit"] as const;
export interface Example {
  name: string;
  title: Text;
  /** What it shows, in one line */
  about: Text;
  /** What it is the example of: an entry of the package */
  from: (typeof FROM)[number];
  /** The guide to read next, in docs/ */
  guide: string;
}

export const EXAMPLES: readonly Example[] = [
  {
    name: "hello",
    title: { en: "Three lines of code", ja: "3 行で出す" },
    about: {
      en: "A canvas and a URL. The shortest there is.",
      ja: "canvas と URL だけ。いちばん短い形。",
    },
    from: "miru3d",
    guide: "getting-started",
  },
  {
    name: "light-and-shadows",
    title: { en: "Light and shadows", ja: "光と影" },
    about: {
      en: "Move the sun, color it, and soften its shadows.",
      ja: "太陽の向き・色・影のぼかしを動かす。",
    },
    from: "miru3d",
    guide: "light-and-shadows",
  },
  {
    name: "environment",
    title: { en: "The room around it", ja: "まわりの部屋" },
    about: {
      en: "Lamps and photos that metal and glass mirror.",
      ja: "金属とガラスに、光る板や写真を映す。",
    },
    from: "miru3d",
    guide: "light-and-shadows",
  },
  {
    name: "camera",
    title: { en: "A camera that moves closer", ja: "寄るカメラ" },
    about: {
      en: "Buttons that fly to what matters, as for a product.",
      ja: "ボタンで見どころへ飛ぶ。商品の紹介に。",
    },
    from: "miru3d",
    guide: "camera-and-controls",
  },
  {
    name: "animation",
    title: { en: "A player of your own", ja: "動きを操る" },
    about: {
      en: "Play, pause and step through time with your own buttons.",
      ja: "再生・時間・コマ送りを自分のボタンで。",
    },
    from: "miru3d",
    guide: "animation",
  },
  {
    name: "limits",
    title: { en: "Limits for the camera", ja: "触れる範囲を決める" },
    about: {
      en: "How far it turns and zooms, and which keys work.",
      ja: "回す角度・寄れる距離・キーを絞る。",
    },
    from: "miru3d",
    guide: "camera-and-controls",
  },
  {
    name: "open-files",
    title: { en: "Drop a file to open it", ja: "落として開く" },
    about: {
      en: "Any format. It asks for the files that are missing.",
      ja: "どの形式も。足りないファイルを聞く。",
    },
    from: "miru3d/importers",
    guide: "open-files",
  },
  {
    name: "formats",
    title: { en: "One model in 20 formats", ja: "同じモデルを 20 形式で" },
    about: {
      en: "Switch between FBX, USD, STL… and compare them.",
      ja: "FBX・USD・STL… を切り替えて見比べる。",
    },
    from: "miru3d/importers",
    guide: "formats",
  },
  {
    name: "splats",
    title: { en: "Gaussian splats", ja: "Gaussian splat" },
    about: {
      en: "What was captured, in the light it was captured in.",
      ja: "撮ったものを、そのままの光で。",
    },
    from: "miru3d/importers",
    guide: "formats",
  },
  {
    name: "edit",
    title: { en: "Change parts and save", ja: "部品を直して保存" },
    about: {
      en: "Pick, move and paint parts. Save them as a GLB.",
      ja: "選ぶ・動かす・塗る。GLB で書き出す。",
    },
    from: "miru3d/edit",
    guide: "edit",
  },
];

/** For the menu */
export const exampleEntries: readonly Entry[] = EXAMPLES.map(({ name, title }) => ({
  path: `examples/${name}/`,
  title,
}));
