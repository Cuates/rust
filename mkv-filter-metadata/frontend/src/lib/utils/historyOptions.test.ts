import { describe, expect, it } from 'vitest';
import { buildHistoryOptions } from './historyOptions';

describe('buildHistoryOptions', () => {
  it('copies the processing settings and sends the CRF as text', () => {
    expect(
      buildHistoryOptions({
        subtitle_tracks: 'eng,fre',
        output_extension: 'mkv',
        conversion_mode: 'reencode',
        video_codec: 'libx265',
        preset: 'faster',
        crf: 23
      })
    ).toEqual({
      subtitle_tracks: 'eng,fre',
      output_extension: 'mkv',
      conversion_mode: 'reencode',
      video_codec: 'libx265',
      preset: 'faster',
      crf: '23'
    });
  });
});
