export interface KTX2File {
  isValid(): boolean;
  getWidth(): number;
  getHeight(): number;
  getLevels(): number;
  startTranscoding(): boolean;
  getImageTranscodedSizeInBytes(level: number, layer: number, face: number, format: number): number;
  transcodeImage(
    to: Uint8Array,
    level: number,
    layer: number,
    face: number,
    format: number,
    flags: number,
    channel0: number,
    channel1: number,
  ): number;
  close(): void;
  delete(): void;
}
export interface Basis {
  initializeBasis(): void;
  KTX2File: new (data: Uint8Array) => KTX2File;
}
export default function BASIS(options: { wasmBinary: ArrayBuffer }): Promise<Basis>;
