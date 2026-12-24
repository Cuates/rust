import { z } from 'zod';
import type { CollisionPolicy, ConversionMode } from '$lib/types/ipc';

// -----------------------------------------------------------------------------
// Progress Channel Payloads
// -----------------------------------------------------------------------------

export const FileProcessedDataSchema = z.object({
  processed: z.number(),
  converted: z.number(),
  file_completed: z.string().optional(),
  root_directory: z.string().optional()
});

// -----------------------------------------------------------------------------
// Subtitle Metadata (conversion success record)
// -----------------------------------------------------------------------------

// -----------------------------------------------------------------------------
// Folder Report Status
// -----------------------------------------------------------------------------

// -----------------------------------------------------------------------------
// Directory Stats
// -----------------------------------------------------------------------------

// -----------------------------------------------------------------------------
// App Config (persisted via tauri-plugin-store)
// -----------------------------------------------------------------------------

export interface AppConfig {
  input_directories: string[];
  recursive: boolean;
  save_queue_list: boolean;
  notifications: boolean;
  concurrency: number;
  conversion_mode: ConversionMode;
  collision_policy: CollisionPolicy;
  /** Permanently delete a loose .srt after a verified conversion. Ignored in Embedded mode. */
  delete_source_srt: boolean;
  shortcuts: Record<string, string>;
  theme: 'system' | 'light' | 'dark';
}

export const DEFAULT_CONFIG: AppConfig = {
  input_directories: [],
  recursive: false,
  save_queue_list: false,
  notifications: false,
  concurrency: 2,
  conversion_mode: 'embedded',
  collision_policy: 'skip',
  delete_source_srt: true,
  shortcuts: {
    addFolder: 'Ctrl+o',
    startConversion: 'Ctrl+Enter',
    stopConversion: 'Escape',
    resetQueue: 'Ctrl+r',
    openAbout: 'F1',
    openSettings: 'Ctrl+,',
    moveQueueUp: 'Alt+ArrowUp',
    moveQueueDown: 'Alt+ArrowDown'
  },
  theme: 'system'
};

// -----------------------------------------------------------------------------
// Pipeline Processing State
// -----------------------------------------------------------------------------

export type PipelineStatus = 'idle' | 'scanning' | 'processing' | 'done' | 'cancelled';
