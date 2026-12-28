/** Types for the Tauri commands and events. Keep them in step with `backend/src/search.rs`. */

/** Name of the progress event. The backend declares the same name as `SEARCH_PROGRESS_EVENT`. */
export const SEARCH_PROGRESS_EVENT = 'search-progress';

export interface SearchProgress {
  filesFound: number;
  dirsScanned: number;
}

export const SEARCH_ERROR_KINDS = [
  'cancelled',
  'busy',
  'noDestination',
  'invalidRoot',
  'invalidPattern',
  'saveFailed',
  'revealFailed',
  'internal'
] as const;

export type SearchErrorKind = (typeof SEARCH_ERROR_KINDS)[number];

export interface SearchError {
  kind: SearchErrorKind;
  message: string;
}

/** What `search_files` returns: the export's metadata plus a count of skipped paths. */
export interface SearchSummary {
  startTime: string;
  endTime: string;
  startTimeUtc: string;
  endTimeUtc: string;
  executionTimeSeconds: number;
  executionTimeFormatted: string;
  rootDirectory: string;
  fileTypesSearched: string[];
  exclusionPatterns: string[];
  totalDirectoriesProcessed: number;
  totalMatchingFiles: number;
  skippedCount: number;
}

/** What `save_unsaved_results` returns when the user picks a destination and the save works. */
export interface SavedExport {
  path: string;
  summary: SearchSummary;
}

function isSearchErrorKind(value: string): value is SearchErrorKind {
  return (SEARCH_ERROR_KINDS as readonly string[]).includes(value);
}

/**
 * Turns whatever a rejected command threw into a `SearchError`. The backend sends
 * `{ kind, message }`; anything else (a string, an Error, a failed call outside Tauri)
 * becomes an `internal` error with its text.
 */
export function toSearchError(thrown: unknown): SearchError {
  if (typeof thrown === 'object' && thrown !== null) {
    const { kind, message } = thrown as { kind?: unknown; message?: unknown };
    if (typeof kind === 'string' && isSearchErrorKind(kind) && typeof message === 'string') {
      return { kind, message };
    }
    if (thrown instanceof Error) return { kind: 'internal', message: thrown.message };
  }
  if (typeof thrown === 'string') return { kind: 'internal', message: thrown };
  return { kind: 'internal', message: 'Something went wrong.' };
}
