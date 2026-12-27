import type { HistoryOptions } from '../types';
import type { AppConfig } from '../stores/config.svelte';

/** The settings the backend records in the processing history for each file. */
export function buildHistoryOptions(
  config: Pick<
    AppConfig,
    'subtitle_tracks' | 'output_extension' | 'conversion_mode' | 'video_codec' | 'preset' | 'crf'
  >
): HistoryOptions {
  return {
    subtitle_tracks: config.subtitle_tracks,
    output_extension: config.output_extension,
    conversion_mode: config.conversion_mode,
    video_codec: config.video_codec,
    preset: config.preset,
    crf: String(config.crf)
  };
}
