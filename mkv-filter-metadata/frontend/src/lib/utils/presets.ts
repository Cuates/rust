import type { Preset, VideoCodec } from '../types';

const NVENC_PRESETS: readonly Preset[] = ['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'p7'];
const AMF_PRESETS: readonly Preset[] = ['speed', 'balanced', 'quality'];
const VIDEOTOOLBOX_PRESETS: readonly Preset[] = ['default'];
const STANDARD_PRESETS: readonly Preset[] = [
  'ultrafast',
  'superfast',
  'veryfast',
  'faster',
  'fast',
  'medium',
  'slow',
  'slower',
  'veryslow'
];

const DEFAULT_NVENC_PRESET: Preset = 'p4';
const DEFAULT_AMF_PRESET: Preset = 'balanced';
const DEFAULT_VIDEOTOOLBOX_PRESET: Preset = 'default';
const DEFAULT_STANDARD_PRESET: Preset = 'faster';

/** Highest re-encode concurrency allowed for CPU encoders. */
export const MAX_SOFTWARE_REENCODE_CONCURRENCY = 2;

/** Presets the given encoder accepts, matching the backend's compatibility check. */
export function presetsForCodec(codec: VideoCodec): readonly Preset[] {
  if (codec.includes('nvenc')) return NVENC_PRESETS;
  if (codec.includes('amf')) return AMF_PRESETS;
  if (codec.includes('videotoolbox')) return VIDEOTOOLBOX_PRESETS;
  return STANDARD_PRESETS;
}

/** Keep `preset` when the encoder accepts it, otherwise return the encoder's default. */
export function compatiblePreset(codec: VideoCodec, preset: Preset): Preset {
  if (presetsForCodec(codec).includes(preset)) return preset;
  if (codec.includes('nvenc')) return DEFAULT_NVENC_PRESET;
  if (codec.includes('amf')) return DEFAULT_AMF_PRESET;
  if (codec.includes('videotoolbox')) return DEFAULT_VIDEOTOOLBOX_PRESET;
  return DEFAULT_STANDARD_PRESET;
}

/** True for the CPU encoders (libx264, libx265). */
export function isSoftwareCodec(codec: VideoCodec): boolean {
  return codec === 'libx264' || codec === 'libx265';
}
