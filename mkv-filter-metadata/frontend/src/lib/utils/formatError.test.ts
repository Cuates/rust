import { describe, expect, it } from 'vitest';
import { formatError, isAbortError, UNKNOWN_ERROR_TEXT } from './formatError';

describe('formatError', () => {
  it('returns strings unchanged', () => {
    expect(formatError('plain failure')).toBe('plain failure');
  });

  it('returns the message of an Error', () => {
    expect(formatError(new Error('boom'))).toBe('boom');
  });

  it('unwraps a tagged backend error object', () => {
    expect(formatError({ Process: 'Preset is not compatible' })).toBe('Preset is not compatible');
  });

  it('falls back for empty or missing values', () => {
    expect(formatError({})).toBe(UNKNOWN_ERROR_TEXT);
    expect(formatError(null)).toBe(UNKNOWN_ERROR_TEXT);
    expect(formatError(undefined)).toBe(UNKNOWN_ERROR_TEXT);
  });
});

describe('isAbortError', () => {
  it('detects the bare Aborted variant', () => {
    expect(isAbortError('Aborted')).toBe(true);
  });

  it('rejects other failures', () => {
    expect(isAbortError('Aborted by something else')).toBe(false);
    expect(isAbortError({ Process: 'x' })).toBe(false);
    expect(isAbortError(new Error('Aborted'))).toBe(false);
    expect(isAbortError(null)).toBe(false);
  });
});
