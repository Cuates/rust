<script lang="ts">
  import '../styles/app.scss';
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { open } from '@tauri-apps/plugin-dialog';
  import FileJson from '@lucide/svelte/icons/file-json';
  import Folder from '@lucide/svelte/icons/folder';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import Search from '@lucide/svelte/icons/search';
  import Square from '@lucide/svelte/icons/square';
  import Check from '@lucide/svelte/icons/check';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import Save from '@lucide/svelte/icons/save';
  import X from '@lucide/svelte/icons/x';
  import BrandMark from '../lib/BrandMark.svelte';
  import ThemeSwitch from '../lib/ThemeSwitch.svelte';
  import {
    SEARCH_PROGRESS_EVENT,
    toSearchError,
    type SavedExport,
    type SearchError,
    type SearchProgress,
    type SearchSummary
  } from '../lib/ipc';
  import { cleanRootPath, defaultExportName, parseList } from '../lib/search-input';
  import {
    THEME_STORAGE_KEY,
    WINDOW_BACKGROUND,
    readStoredTheme,
    resolveTheme,
    toWindowTheme,
    type ThemePreference
  } from '../lib/theme';

  const SCANNING_ANNOUNCEMENT = 'Scanning and writing the export.';
  const STOPPED_ANNOUNCEMENT = 'Generation stopped.';
  let rootPath = $state('');
  let fileTypes = $state('.xml');
  let excludes = $state('temp, tmp, backup, backups');
  // The app has no server rendering, so the saved choice is available on the first render.
  let themePref = $state<ThemePreference>(readStoredTheme(localStorage));
  let systemPrefersDark = $state(true);
  let result = $state<SearchSummary | null>(null);
  let savedTo = $state('');
  let isSearching = $state(false);
  let isCancelled = $state(false);
  let searchError = $state<SearchError | null>(null);
  let openFolderError = $state('');
  let isSavingAgain = $state(false);
  // True while the save dialog for a new scan is open, so a second click cannot open another.
  let isChoosingPath = $state(false);

  let rootDir = $derived(cleanRootPath(rootPath));
  let extensionsMissing = $derived(parseList(fileTypes).length === 0);
  // Problems with the root folder show under that field; everything else shows in the results card.
  let rootError = $derived(searchError?.kind === 'invalidRoot' ? searchError.message : '');
  let otherError = $derived(searchError && searchError.kind !== 'invalidRoot' ? searchError : null);
  // After a failed save the backend still holds the scan, so another destination can be tried.
  let canSaveAgain = $derived(otherError?.kind === 'saveFailed');
  // One screen reader announcement for the whole run. The region below is always on the page, so
  // changes to its text are read out; a results card that appears together with its text may not be.
  let announcement = $derived.by(() => {
    if (isSearching) return SCANNING_ANNOUNCEMENT;
    if (isCancelled) return STOPPED_ANNOUNCEMENT;
    if (rootError) return rootError;
    if (otherError) return otherError.message;
    if (result) {
      const found = `Finished. ${result.totalMatchingFiles} matching files found.`;
      const skipped = result.skippedCount ? ` ${result.skippedCount} paths skipped.` : '';
      return savedTo ? `${found}${skipped} Saved to ${savedTo}.` : `${found}${skipped}`;
    }
    return '';
  });
  let canSearch = $derived(
    rootDir !== '' && !extensionsMissing && !isChoosingPath && !isSavingAgain
  );

  let liveFilesFound = $state(0);
  let liveDirsScanned = $state(0);

  function clearResults() {
    if (!isSearching) {
      result = null;
      savedTo = '';
      isCancelled = false;
      searchError = null;
      openFolderError = '';
      liveFilesFound = 0;
      liveDirsScanned = 0;
    }
  }

  function clearRootPath() {
    rootPath = '';
    clearResults();
  }

  function clearFileTypes() {
    fileTypes = '';
    clearResults();
  }

  function clearExcludes() {
    excludes = '';
    clearResults();
  }

  let resolvedTheme = $derived(resolveTheme(themePref, systemPrefersDark));
  let themeSyncId = 0;

  // Forcing light or dark pins the window and webview theme, so `prefers-color-scheme` would
  // only echo the forced value. For System the window theme is reset to null and the operating
  // system's own theme is read back from the window instead.
  async function syncWindowTheme(pref: ThemePreference) {
    const id = ++themeSyncId;
    try {
      const appWindow = getCurrentWindow();
      await appWindow.setTheme(toWindowTheme(pref));
      if (pref === 'system') {
        const systemTheme = await appWindow.theme();
        if (id === themeSyncId) systemPrefersDark = systemTheme === 'dark';
      }
    } catch (e: unknown) {
      console.error('Failed to sync window theme:', e);
    }
  }

  $effect(() => {
    void syncWindowTheme(themePref);
  });

  $effect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
  });

  onMount(() => {
    // Outside Tauri (plain browser dev) the window API is missing, so fall back to the media query.
    let disposed = false;
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    systemPrefersDark = media.matches;
    const onMediaChange = (event: MediaQueryListEvent) => {
      if (!('__TAURI_INTERNALS__' in window)) systemPrefersDark = event.matches;
    };
    media.addEventListener('change', onMediaChange);

    let unlistenTheme: (() => void) | undefined;
    if ('__TAURI_INTERNALS__' in window) {
      // The window starts hidden so it never flashes at the wrong size; the saved size and
      // position are restored before this runs.
      // The native surface is painted before the page, so match it to the theme first. A failed
      // color call must not keep the window hidden.
      const appWindow = getCurrentWindow();
      appWindow
        .setBackgroundColor(WINDOW_BACKGROUND[resolvedTheme])
        .catch((error) => console.error('Failed to set window background', error))
        .then(() => appWindow.show())
        .catch((error) => console.error('Failed to show window', error));
      getCurrentWindow()
        .onThemeChanged(({ payload }) => {
          if (themePref === 'system') systemPrefersDark = payload === 'dark';
        })
        .then((fn) => {
          if (disposed) fn();
          else unlistenTheme = fn;
        });
    }

    let unlisten: (() => void) | undefined;
    listen<SearchProgress>(SEARCH_PROGRESS_EVENT, (event) => {
      liveFilesFound = event.payload.filesFound;
      liveDirsScanned = event.payload.dirsScanned;
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

    return () => {
      disposed = true;
      media.removeEventListener('change', onMediaChange);
      unlistenTheme?.();
      unlisten?.();
    };
  });

  function setTheme(next: ThemePreference) {
    themePref = next;
    try {
      localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch (e: unknown) {
      console.error('Could not save theme preference:', e);
    }
  }

  async function pickFolder() {
    const selected = await open({ directory: true, multiple: false });
    if (selected) {
      rootPath = selected as string;
      clearResults();
    }
  }

  async function stopSearch() {
    await invoke('cancel_search');
  }

  async function openFolder() {
    openFolderError = '';
    try {
      // The backend reveals the file it saved; the page never passes a path.
      await invoke('reveal_saved_file');
    } catch (e: unknown) {
      console.error('Failed to open folder:', e);
      openFolderError = toSearchError(e).message;
    }
  }

  async function saveAgain() {
    if (isSearching || isSavingAgain) return;
    isSavingAgain = true;
    try {
      const saved = await invoke<SavedExport | null>('save_unsaved_results', {
        defaultName: defaultExportName(rootDir, new Date())
      });
      if (saved) {
        result = saved.summary;
        savedTo = saved.path;
        searchError = null;
        openFolderError = '';
      }
    } catch (e: unknown) {
      searchError = toSearchError(e);
      console.error('Saving again failed:', e);
    } finally {
      isSavingAgain = false;
    }
  }

  async function runSearch() {
    if (isSearching || !canSearch) return;
    isChoosingPath = true;
    rootPath = rootDir;

    const request = {
      rootDir,
      fileTypes: parseList(fileTypes),
      excludePatterns: parseList(excludes)
    };
    clearResults();

    try {
      const path = await invoke<string | null>('choose_save_path', {
        ...request,
        defaultName: defaultExportName(rootDir, new Date())
      });
      isChoosingPath = false;
      if (!path) return;

      isSearching = true;
      result = await invoke<SearchSummary>('search_files', request);
      savedTo = path;
    } catch (e: unknown) {
      const error = toSearchError(e);
      if (error.kind === 'cancelled') {
        isCancelled = true;
      } else {
        searchError = error;
        console.error('Search failed:', e);
      }
    } finally {
      isChoosingPath = false;
      isSearching = false;
    }
  }
</script>

<main class="container">
  <header class="app-header">
    <div class="brand">
      <div class="logo"><BrandMark /></div>
      <h1>File Finder</h1>
    </div>
    <ThemeSwitch value={themePref} disabled={isSearching} onchange={setTheme} />
  </header>

  <section class="card">
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void runSearch();
      }}
    >
      <div class="field">
        <label for="root-path">Root search directory</label>
        <div class="input-row">
          <div class="input-wrapper">
            <input
              id="root-path"
              bind:value={rootPath}
              oninput={clearResults}
              disabled={isSearching}
              placeholder="Select or paste folder path..."
              autocomplete="off"
              aria-invalid={rootError !== ''}
              class={{ invalid: rootError !== '' }}
            />
            {#if rootPath && !isSearching}
              <button
                type="button"
                class="clear-btn"
                onclick={clearRootPath}
                title="Clear"
                aria-label="Clear root directory"
              >
                <X size={14} />
              </button>
            {/if}
          </div>
          <button type="button" class="btn" onclick={pickFolder} disabled={isSearching}>
            <Folder size={16} class="icon-folder" /> Browse
          </button>
        </div>
        {#if rootError}
          <span class="error-subtext">{rootError}</span>
        {/if}
      </div>

      <div class="field-row">
        <div class="field">
          <label for="ext-input">Extensions</label>
          <div class="input-wrapper">
            <input
              id="ext-input"
              bind:value={fileTypes}
              oninput={clearResults}
              disabled={isSearching}
              placeholder=".txt, .json"
              autocomplete="off"
            />
            {#if fileTypes && !isSearching}
              <button
                type="button"
                class="clear-btn"
                onclick={clearFileTypes}
                title="Clear"
                aria-label="Clear extensions"
              >
                <X size={14} />
              </button>
            {/if}
          </div>
          {#if extensionsMissing}
            <span class="error-subtext">Enter at least one extension, such as .xml</span>
          {/if}
        </div>

        <div class="field">
          <label for="exclude-input">Folder exclusion patterns</label>
          <div class="input-wrapper">
            <input
              id="exclude-input"
              bind:value={excludes}
              oninput={clearResults}
              disabled={isSearching}
              placeholder="temp, tmp, backup, backups"
              autocomplete="off"
            />
            {#if excludes && !isSearching}
              <button
                type="button"
                class="clear-btn"
                onclick={clearExcludes}
                title="Clear"
                aria-label="Clear exclusion patterns"
              >
                <X size={14} />
              </button>
            {/if}
          </div>
        </div>
      </div>

      <div class="actions">
        <button
          type="submit"
          class={{ btn: true, primary: true, busy: isSearching }}
          disabled={!canSearch || isSearching}
        >
          {#if isSearching}
            <LoaderCircle size={16} class="spin" /> Scanning &amp; writing...
          {:else}
            <FileJson size={16} /> Generate JSON
          {/if}
        </button>

        {#if isSearching}
          <button type="button" class="btn stop" onclick={stopSearch}>
            <Square size={14} fill="currentColor" /> Stop
          </button>
        {/if}
      </div>

      <!-- Announces the scan start and outcome. The counters change often, so they are not read out. -->
      <span class="sr-only" role="status">{announcement}</span>

      {#if isSearching}
        <div class="monitor-bar">
          <div class="progress-track">
            <div class="indeterminate-thumb"></div>
          </div>
          <div class="monitor-stats">
            <span>
              <Folder size={16} class="icon-folder" /> Scanned <strong>{liveDirsScanned}</strong>
            </span>
            <span>
              <Search size={16} class="icon-found" /> Found <strong>{liveFilesFound}</strong>
            </span>
          </div>
        </div>
      {/if}
    </form>
  </section>

  {#if isCancelled || result || otherError}
    <section class="card results-display">
      {#if isCancelled}
        <div class="note warn">
          <Square size={16} />
          <span><strong>Generation stopped.</strong> The process was cancelled by the user.</span>
        </div>
      {:else if otherError}
        <div class="note err">
          <CircleAlert size={16} />
          <span class="wrap">
            <strong>{otherError.message}</strong>
            {#if canSaveAgain}The scan results are kept, so you can save them elsewhere without
              scanning again.{/if}
          </span>
          {#if canSaveAgain}
            <button type="button" class="btn small" onclick={saveAgain} disabled={isSavingAgain}>
              <Save size={14} /> Save elsewhere
            </button>
          {/if}
        </div>
      {:else if result}
        <div class="tiles">
          <div class="tile">
            <small>Total matching files</small>
            <span class="value">{result.totalMatchingFiles}</span>
          </div>
          <div class="tile">
            <small>Search time</small>
            <span class="value">{result.executionTimeFormatted}</span>
          </div>
        </div>

        {#if result.skippedCount}
          <div class="note warn">
            <TriangleAlert size={16} />
            <span>
              Skipped {result.skippedCount} path(s) that could not be read. Paths and reasons are listed
              under skippedPaths in the JSON.
            </span>
          </div>
        {/if}

        {#if result.totalMatchingFiles === 0}
          <div class="note err">
            <CircleAlert size={16} />
            <span>No matching files found. Metadata recorded.</span>
          </div>
        {/if}

        {#if savedTo}
          <div class="note ok">
            <Check size={16} />
            <span class="wrap">Saved to {savedTo}</span>
            <button type="button" class="btn small" onclick={openFolder}>
              <FolderOpen size={14} class="icon-folder" /> Open folder
            </button>
          </div>
        {/if}

        {#if openFolderError}
          <div class="note err">
            <CircleAlert size={16} />
            <span>{openFolderError}</span>
          </div>
        {/if}
      {/if}
    </section>
  {/if}
</main>
