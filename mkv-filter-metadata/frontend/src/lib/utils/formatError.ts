/**
 * Shapes a rejected Tauri command can take. The Rust `AppError` enum is
 * serialized as a bare variant name (`"Aborted"`) or as a single-key object
 * (`{ "Process": "message" }`). Browser-side failures are `Error` instances.
 */
export type BackendError = string | Error | Record<string, string>;

/** Variant name the backend uses when the user stops a running pipeline. */
export const ABORTED_ERROR_VARIANT = 'Aborted';

/** Fallback text when a rejection has no readable message. */
export const UNKNOWN_ERROR_TEXT = 'Unknown error';

/** Convert any command rejection into a single readable sentence. */
export function formatError(err: BackendError | null | undefined): string {
  if (err === null || err === undefined) return UNKNOWN_ERROR_TEXT;
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message;
  const values = Object.values(err).filter((value) => typeof value === 'string' && value !== '');
  return values.length > 0 ? values.join(': ') : UNKNOWN_ERROR_TEXT;
}

/** True when the rejection means the user stopped the run, not a failure. */
export function isAbortError(err: BackendError | null | undefined): boolean {
  if (typeof err === 'string') return err === ABORTED_ERROR_VARIANT;
  if (err === null || err === undefined || err instanceof Error) return false;
  return ABORTED_ERROR_VARIANT in err;
}
