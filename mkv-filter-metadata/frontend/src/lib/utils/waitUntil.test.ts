import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { waitUntil } from './waitUntil';

describe('waitUntil', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('resolves true immediately when the condition already holds', async () => {
    await expect(waitUntil(() => true, 1000)).resolves.toBe(true);
  });

  it('resolves true once the condition becomes true', async () => {
    let ready = false;
    const result = waitUntil(() => ready, 1000, 10);
    await vi.advanceTimersByTimeAsync(30);
    ready = true;
    await vi.advanceTimersByTimeAsync(20);
    await expect(result).resolves.toBe(true);
  });

  it('resolves false when the timeout passes first', async () => {
    const result = waitUntil(() => false, 100, 10);
    await vi.advanceTimersByTimeAsync(200);
    await expect(result).resolves.toBe(false);
  });
});
