import { load, type Store } from '@tauri-apps/plugin-store';
import { readCachedToolVersions } from '#lib/utils/version.ts';
import type { AppConfig } from '#lib/types.ts';
import { DEFAULT_CONFIG } from '#lib/types.ts';
import { CollisionPolicySchema, ConversionModeSchema } from '#lib/types/ipc.ts';

const MIN_CONCURRENCY = 1;
const MAX_CONCURRENCY = 8;
const THEMES: readonly AppConfig['theme'][] = ['system', 'light', 'dark'];

/**
 * Returns the stored value when it is valid for the key, or undefined when it
 * is not, so a hand-edited or damaged config.json can never reach the backend.
 */
export function sanitizeStoredValue(key: keyof AppConfig, val: unknown): unknown {
  switch (key) {
    case 'input_directories':
      return Array.isArray(val) && val.every((v) => typeof v === 'string') ? val : undefined;
    case 'recursive':
    case 'save_queue_list':
    case 'notifications':
    case 'delete_source_srt':
      return typeof val === 'boolean' ? val : undefined;
    case 'concurrency':
      return typeof val === 'number' && Number.isFinite(val)
        ? Math.min(MAX_CONCURRENCY, Math.max(MIN_CONCURRENCY, Math.round(val)))
        : undefined;
    case 'conversion_mode': {
      const r = ConversionModeSchema.safeParse(val);
      return r.success ? r.data : undefined;
    }
    case 'collision_policy': {
      const r = CollisionPolicySchema.safeParse(val);
      return r.success ? r.data : undefined;
    }
    case 'theme':
      return THEMES.find((t) => t === val);
    case 'shortcuts': {
      if (typeof val !== 'object' || val === null || Array.isArray(val)) return undefined;
      const out: Record<string, string> = {};
      for (const [k, v] of Object.entries(val)) {
        if (typeof v === 'string') out[k] = v;
      }
      return out;
    }
    default:
      return undefined;
  }
}

// Global config state (reactive via Svelte 5 runes)
export const config = $state<AppConfig>({ ...DEFAULT_CONFIG });

export function resetConfigToDefaults(): void {
  Object.assign(config, DEFAULT_CONFIG);
}

export function isConfigDefault(): boolean {
  return JSON.stringify(config) === JSON.stringify(DEFAULT_CONFIG);
}

// Store instance
let configStore: Store | null = null;
export const configState = $state({ isLoaded: false });

export async function loadConfig(): Promise<void> {
  configStore = await load('config.json', { autoSave: false, defaults: {} });

  for (const key of Object.keys(DEFAULT_CONFIG) as (keyof AppConfig)[]) {
    const raw = await configStore!.get<unknown>(key);
    if (raw === null || raw === undefined) continue;
    const val = sanitizeStoredValue(key, raw);
    if (val === undefined) continue; // invalid: keep the default
    if (key === 'shortcuts') {
      config.shortcuts = { ...DEFAULT_CONFIG.shortcuts, ...(val as Record<string, string>) };
    } else {
      (config as unknown as Record<string, unknown>)[key] = val;
    }
  }

  // If user opted out of saving queue, clear it on load.
  if (!config.save_queue_list) {
    config.input_directories = [];
  }

  configState.isLoaded = true;
}

export function initConfigWatcher(): void {
  let saveTimeout: ReturnType<typeof setTimeout> | null = null;

  $effect.root(() => {
    $effect(() => {
      if (!configState.isLoaded || !configStore) return;

      // Access all tracked properties so Svelte picks up changes.
      const current = {
        input_directories: config.save_queue_list ? config.input_directories : [],
        recursive: config.recursive,
        save_queue_list: config.save_queue_list,
        notifications: config.notifications,
        concurrency: config.concurrency,
        conversion_mode: config.conversion_mode,
        collision_policy: config.collision_policy,
        delete_source_srt: config.delete_source_srt,
        shortcuts: $state.snapshot(config.shortcuts),
        theme: config.theme
      };

      if (saveTimeout) clearTimeout(saveTimeout);
      saveTimeout = setTimeout(async () => {
        for (const [key, value] of Object.entries(current)) {
          await configStore!.set(key, value);
        }
        await configStore!.save();
      }, 500);
    });
  });
}

// Global app/UI state
const cachedTools = readCachedToolVersions();
export const appState = $state({
  ffmpegVersion: cachedTools.ffmpeg,
  ffprobeVersion: cachedTools.ffprobe,
  appVersion: __APP_VERSION__
});
