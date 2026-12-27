import { describe, expect, it } from 'vitest';
import { SEARCH_ERROR_KINDS, toSearchError } from './ipc';

describe('toSearchError', () => {
  it.each(SEARCH_ERROR_KINDS)('keeps a backend error of kind %s', (kind) => {
    expect(toSearchError({ kind, message: 'Text' })).toEqual({ kind, message: 'Text' });
  });

  it('wraps strings and Error objects as internal errors', () => {
    expect(toSearchError('plain text')).toEqual({ kind: 'internal', message: 'plain text' });
    expect(toSearchError(new Error('boom'))).toEqual({ kind: 'internal', message: 'boom' });
  });

  it('does not trust an unknown kind', () => {
    expect(toSearchError({ kind: 'mystery', message: 'x' }).kind).toBe('internal');
  });

  it('has a fallback for anything else', () => {
    expect(toSearchError(undefined)).toEqual({
      kind: 'internal',
      message: 'Something went wrong.'
    });
  });
});
