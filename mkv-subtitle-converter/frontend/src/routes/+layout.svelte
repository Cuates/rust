<script lang="ts">
  import '@fontsource/inter/300.css';
  import '@fontsource/inter/400.css';
  import '@fontsource/inter/500.css';
  import '@fontsource/inter/600.css';
  import '@fontsource/inter/700.css';
  import '@fontsource/jetbrains-mono/400.css';
  import '@fontsource/jetbrains-mono/500.css';
  import '../styles/app.scss';
  import { onMount, tick } from 'svelte';
  import { goto } from '$app/navigation';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { handleKeydown, registerShortcut } from '#lib/stores/shortcuts.svelte.ts';
  import {
    appState,
    config,
    configState,
    loadConfig,
    initConfigWatcher
  } from '#lib/stores/config.svelte.ts';
  import { toast } from '#lib/stores/toast.svelte.ts';
  import { cacheToolVersions } from '#lib/utils/version.ts';
  import { appendLog } from '#lib/stores/pipeline.svelte.ts';
  import ToastContainer from '#lib/components/ToastContainer.svelte';
  import {
    CMD_INIT_SESSION_LOG,
    CMD_GET_SIDECAR_VERSION,
    CMD_GET_HISTORY_NOTICE,
    EVENT_PROCESS_LOG,
    EVENT_DB_INIT_FAILED,
    WINDOW_BACKGROUND,
    PAINT_WAIT_TIMEOUT_MS,
    THEME_SWITCHING_CLASS,
    THEME_STORAGE_KEY
  } from '#lib/constants.ts';

  let { children } = $props();

  async function syncNativeTitleBar(configTheme: string) {
    try {
      const appWindow = getCurrentWindow();
      if (configTheme === 'system') {
        await appWindow.setTheme(null);
      } else {
        await appWindow.setTheme(configTheme === 'dark' ? 'dark' : 'light');
      }
    } catch {
      // Gracefully ignore in browser preview environments.
    }
  }

  // Resolves after two animation frames, so the window opens on a painted page. The timeout keeps
  // it from staying hidden if frames don't fire while it is hidden.
  function waitForPaint(): Promise<void> {
    return new Promise((resolve) => {
      setTimeout(resolve, PAINT_WAIT_TIMEOUT_MS);
      requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
    });
  }

  let systemPrefersDark = $state(
    typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)').matches : true
  );

  const resolvedTheme = $derived(
    config.theme === 'system' ? (systemPrefersDark ? 'dark' : 'light') : config.theme
  );

  let appliedTheme: string | undefined;

  $effect(() => {
    // Until the saved config is loaded the theme from app.html stays; the default would replace it.
    if (!configState.isLoaded) return;
    // Colors would fade over 0.3 s while the native title bar flips at once, so switch without
    // transitions and restore them after the new colors have painted.
    const root = document.documentElement;
    if (appliedTheme !== undefined && appliedTheme !== resolvedTheme) {
      root.classList.add(THEME_SWITCHING_CLASS);
      requestAnimationFrame(() =>
        requestAnimationFrame(() => root.classList.remove(THEME_SWITCHING_CLASS))
      );
    }
    appliedTheme = resolvedTheme;
    root.setAttribute('data-theme', resolvedTheme);
    root.style.backgroundColor = WINDOW_BACKGROUND[resolvedTheme];
    try {
      localStorage.setItem(THEME_STORAGE_KEY, config.theme);
    } catch {
      // Storage can be unavailable; the next launch follows Windows then.
    }
    syncNativeTitleBar(config.theme);
  });

  // The Open Settings shortcut works on every page, so it lives here and not in a page.
  $effect(() => {
    if (!configState.isLoaded) return;
    return registerShortcut({
      id: 'openSettings',
      pattern: config.shortcuts.openSettings || 'Ctrl+,',
      action: () => {
        void goto('/settings');
      }
    });
  });

  onMount(() => {
    let unlistenLog: (() => void) | undefined;
    let unlistenDbFail: (() => void) | undefined;
    // The listeners register asynchronously. If the layout is torn down first, a listener that
    // resolves late must be removed right away instead of leaking.
    let destroyed = false;
    let onSystemThemeChange: ((e: MediaQueryListEvent) => void) | undefined;
    let removeThemeListener: (() => void) | undefined;

    (async () => {
      if (typeof window !== 'undefined') {
        const mql = window.matchMedia('(prefers-color-scheme: dark)');
        systemPrefersDark = mql.matches;
        onSystemThemeChange = (e) => {
          systemPrefersDark = e.matches;
        };
        mql.addEventListener('change', onSystemThemeChange);
        removeThemeListener = () => mql.removeEventListener('change', onSystemThemeChange!);
      }

      // Ask both sidecars for their version at once, before anything else waits. The last known
      // values are already shown from the cache; this replaces them. Not awaited.
      void (async () => {
        const [ffmpeg, ffprobe] = await Promise.all(
          ['ffmpeg', 'ffprobe'].map((binaryName) =>
            invoke<string>(CMD_GET_SIDECAR_VERSION, { binaryName }).catch(() => '')
          )
        );
        // Sidecars may not be available in dev mode; keep whatever is cached then.
        if (ffmpeg) appState.ffmpegVersion = ffmpeg;
        if (ffprobe) appState.ffprobeVersion = ffprobe;
        cacheToolVersions({ ffmpeg: appState.ffmpegVersion, ffprobe: appState.ffprobeVersion });
      })();

      // Load persisted config from tauri-plugin-store.
      try {
        await loadConfig();
        initConfigWatcher();
      } catch {
        /* store unavailable in browser */
      }

      // Show the window once the config (and so the theme) is loaded. The native surface paints
      // before the page, so match it to the theme first; a failed color call must not keep the
      // window hidden.
      try {
        const win = getCurrentWindow();
        // Apply the saved theme to the title bar and the page before showing, so neither flashes.
        await syncNativeTitleBar(config.theme);
        try {
          await win.setBackgroundColor(WINDOW_BACKGROUND[resolvedTheme]);
        } catch {
          /* cosmetic only */
        }
        await tick();
        await waitForPaint();
        await win.show();
        await win.setFocus();
      } catch {
        /* browser preview */
      } finally {
        // app.html switched the fade off while the window was hidden.
        document.documentElement.classList.remove(THEME_SWITCHING_CLASS);
      }

      // Theme is automatically applied by $effect now.

      // Initialize session log file.
      try {
        await invoke(CMD_INIT_SESSION_LOG);
      } catch {
        /* ok */
      }

      // The history database may have been reset or be unavailable. The backend noted it at
      // start-up, before this page could listen for an event.
      try {
        const notice = await invoke<string | null>(CMD_GET_HISTORY_NOTICE);
        if (notice) toast.warning(notice, 12000);
      } catch {
        /* not in a Tauri window */
      }

      // Listen for backend log events.
      const logUnlisten = await listen<string>(EVENT_PROCESS_LOG, (event) => {
        appendLog(event.payload);
      });
      if (destroyed) logUnlisten();
      else unlistenLog = logUnlisten;

      // Listen for DB initialization failure.
      const dbUnlisten = await listen<string>(EVENT_DB_INIT_FAILED, (event) => {
        toast.warning(event.payload);
      });
      if (destroyed) dbUnlisten();
      else unlistenDbFail = dbUnlisten;
    })();

    // Keyboard shortcut global listener.
    window.addEventListener('keydown', handleKeydown);

    return () => {
      destroyed = true;
      removeThemeListener?.();
      window.removeEventListener('keydown', handleKeydown);
      if (unlistenLog) unlistenLog();
      if (unlistenDbFail) unlistenDbFail();
    };
  });
</script>

<div class="app-wrapper" data-theme={resolvedTheme}>
  {#if children}
    {@render children()}
  {/if}

  <ToastContainer />
</div>

<style lang="scss">
  .app-wrapper {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    position: relative;
  }
</style>
