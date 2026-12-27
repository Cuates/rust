import { describe, expect, it } from 'vitest';
import { compatiblePreset, isSoftwareCodec, presetsForCodec } from './presets';

describe('compatiblePreset', () => {
  it('keeps a preset the encoder accepts', () => {
    expect(compatiblePreset('hevc_nvenc', 'p6')).toBe('p6');
    expect(compatiblePreset('libx265', 'slow')).toBe('slow');
    expect(compatiblePreset('h264_amf', 'quality')).toBe('quality');
  });

  it('replaces a preset the encoder rejects with its default', () => {
    expect(compatiblePreset('hevc_nvenc', 'faster')).toBe('p4');
    expect(compatiblePreset('h264_amf', 'p4')).toBe('balanced');
    expect(compatiblePreset('hevc_videotoolbox', 'fast')).toBe('default');
    expect(compatiblePreset('libx264', 'p4')).toBe('faster');
    expect(compatiblePreset('hevc_qsv', 'speed')).toBe('faster');
  });
});

describe('presetsForCodec', () => {
  it('lists the presets per encoder family', () => {
    expect(presetsForCodec('av1_nvenc')).toHaveLength(7);
    expect(presetsForCodec('hevc_amf')).toEqual(['speed', 'balanced', 'quality']);
    expect(presetsForCodec('libx265')).toContain('medium');
  });
});

describe('isSoftwareCodec', () => {
  it('is true only for CPU encoders', () => {
    expect(isSoftwareCodec('libx264')).toBe(true);
    expect(isSoftwareCodec('libx265')).toBe(true);
    expect(isSoftwareCodec('hevc_nvenc')).toBe(false);
  });
});
