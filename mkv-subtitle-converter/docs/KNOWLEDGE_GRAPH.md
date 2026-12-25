---
title: "Architecture & Data Flow"
tags: [tauri, svelte, rust, architecture]
---

# 🧠 Knowledge Graph

This graph illustrates the system architecture and data flow between the decoupled Svelte frontend and the Tauri Rust backend.

## Subtitle Processing Flow

```mermaid
sequenceDiagram
    participant User
    participant Frontend as SvelteKit (Frontend)
    participant Backend as Tauri (Rust Backend)
    participant SQLite as rusqlite (History)
    participant FFprobe as FFprobe Sidecar
    participant FFmpeg as FFmpeg Sidecar

    User->>Frontend: Select Directory & Start
    Frontend->>Backend: invoke("process_mkv_directory")<br/>(mode, collision policy, delete-source flag)
    
    %% Idempotent Checks
    Backend->>SQLite: Query previously converted files
    SQLite-->>Backend: Return cached successes
    Backend->>Backend: Skip existing, filter remaining
    
    %% Processing Phase
    Backend->>FFprobe: Scan remaining files for Layout Tracks
    FFprobe-->>Backend: Return Track Maps (default_flag, forced_flag)
    Backend->>FFmpeg: Spawn Async Subprocesses<br/>(Tokio JoinSet - Max 3 Concurrent)
    FFmpeg-->>Backend: Extract raw SRT streams
    Backend->>Backend: Transcode SRT to styled ASS<br/>(temp file in .processing_tmp, then rename)
    Note over Backend: Loose .srt files skip FFprobe/FFmpeg and use<br/>the same engine; the source is deleted only after<br/>a verified, lossless conversion
    
    %% Completion
    Backend->>SQLite: Log successful conversions
    Backend-->>Frontend: emit("LogMessage", IpcPayloadData)
    Frontend-->>User: Display Progress UI
```

## IPC Type Generation Pipeline

```mermaid
graph LR
    Models[backend/src/models.rs<br/>Rust Structs] -->|export_zod.rs| Specta(Specta + Specta-Zod)
    Specta -->|pnpm run generate:types| Types[frontend/src/lib/types/ipc.ts<br/>Zod Schemas]
    Types --> Frontend[SvelteKit Frontend]
```

## CI/CD Pipeline

```mermaid
graph TD
    Push[Code Push / Pull Request] --> Dispatch(GitHub Actions)
    
    subgraph Composite Action [setup-environment]
        OSDeps[Install OS Deps]
        NodeSetup[Setup Node/pnpm]
        RustSetup[Setup Rust Toolchain & Cache]
        Deps[pnpm install & prebuild]
        
        OSDeps --> NodeSetup
        NodeSetup --> RustSetup
        RustSetup --> Deps
    end
    
    Dispatch --> Composite Action
    
    Composite Action --> Lint[Lint & Check <br/> + IPC Sync Verification <br/> + Dependency Audit]
    Composite Action --> TestUbuntu[Coverage Ubuntu <br/> Single Execution]
    Composite Action --> TestWin[Test Windows]
    Composite Action --> TestMac[Test macOS]
    Composite Action --> Build[Build Validation]
```

## Release Pipeline

```mermaid
graph TD
    TagPush[Push Tag 'mkv-subtitle-converter-v*'] --> Action(GitHub Actions)
    
    Action --> Setup[Composite Action: setup-environment]
    Setup --> TauriBuild[Tauri Build OS Bundles]
    
    TauriBuild --> ArchiveUbuntu[Archive .AppImage, .deb]
    TauriBuild --> ArchiveMac[Archive .dmg]
    TauriBuild --> ArchiveWin[Archive .msi, .exe]
    
    ArchiveUbuntu --> ReleaseGH[GitHub Release]
    ArchiveMac --> ReleaseGH
    ArchiveWin --> ReleaseGH
```
