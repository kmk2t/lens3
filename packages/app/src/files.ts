import type { ModelFiles } from "miru3d";

/** A model with the number that the Mac app has for it */
export interface Opened extends ModelFiles {
  id?: number;
}

const bytes = async (body: Response) => new Uint8Array(await body.arrayBuffer());

/** The names of the files in an answer of the Mac app that were in another place */
export const elsewhere = (res: Response): string[] =>
  (res.headers.get("X-Elsewhere") || undefined)?.split(",").map(decodeURIComponent) ?? [];

/** The file that the Mac app was asked to open last, if there is one. */
export async function fromDesktop(): Promise<Opened | undefined> {
  const res = await fetch("/open/latest");
  if (res.status !== 200) return undefined;
  const { id, name }: { id: number; name: string } = await res.json();
  const found = new Set<string>();
  return {
    ...{ name, id },
    async read(file = "") {
      const res = await fetch(`/open/${id}/${encodeURIComponent(file)}`);
      if (elsewhere(res).length) found.add(file);
      return res.ok ? bytes(res) : undefined;
    },
    note: (file) => (found.has(file) ? "elsewhere" : undefined),
  };
}
