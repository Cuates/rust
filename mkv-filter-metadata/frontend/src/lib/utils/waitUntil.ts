/** Default polling interval while waiting for a condition. */
const DEFAULT_POLL_INTERVAL_MS = 50;

/**
 * Resolve to true as soon as `condition` returns true, or to false once
 * `timeoutMs` has passed without it becoming true.
 */
export async function waitUntil(
  condition: () => boolean,
  timeoutMs: number,
  intervalMs: number = DEFAULT_POLL_INTERVAL_MS
): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (!condition()) {
    if (Date.now() >= deadline) return false;
    await new Promise<void>((resolve) => setTimeout(resolve, intervalMs));
  }
  return true;
}
