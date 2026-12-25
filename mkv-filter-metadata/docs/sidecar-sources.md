---
title: "Sidecar Sources & Licenses"
last_updated: 2026-12-24
---

# Sidecar Sources & Licenses

Release: <https://github.com/Cuates/rust/releases/tag/mkv-filter-metadata-sidecars-2026-12>
(also carries `SHA256SUMS.txt` and `SOURCES.md`). The file hashes pinned in `scripts/download-sidecars.mjs` must match that release.

| Sidecar files | Version | Source | Archive SHA-256 |
| --- | --- | --- | --- |
| ffmpeg, ffprobe (Windows x64) | 9.1 (gyan.dev essentials, GPL) | <https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip> | `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd` |
| ffmpeg, ffprobe (Linux x64) | `n9.1-58-gdc3fa0e87b` (BtbN static GPL, 9.1 branch snapshot) | <https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-24-14-01/ffmpeg-n9.1-58-gdc3fa0e87b-linux64-gpl-9.1.tar.xz> | `7c59de2095ab24bf6fd90eff355dc238874a50b12b899e103cf43af90472df35` |
| ffmpeg (macOS arm64) | 9.1 (Martin Riedl, GPL) | <https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffmpeg.zip> | `1f66e9a690a7f1c9e60b012379f8869c11818d1797f45b21dbb2f2564ba61ae1` |
| ffprobe (macOS arm64) | 9.1 (Martin Riedl, GPL) | <https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffprobe.zip> | `6ef2df5f575042923a28537ab37adf936f28bf3e7b85de23a1447ed447ec1dbd` |
| mkvmerge (Windows x64) | 104.0 | <https://mkvtoolnix.download/windows/releases/104.0/mkvtoolnix-64-bit-104.0.7z> | `4d14b615819d2e106893d68114e45f7bbe8092dcb4c7c3599a0c0a52313321a9` |
| mkvmerge (macOS arm64, from the universal binary) | 104.0-1 | <https://mkvtoolnix.download/macos/releases/104.0/MKVToolNix-104.0-1-universal.dmg> | `8d01d6a69f70de357687de35e20245cdfcba1c122c88c3aaec4b34fd0bfc7b08` |
| mkvmerge (Linux x64) | 104.0 | `usr/bin/mkvmerge` from <https://mkvtoolnix.download/appimage/MKVToolNix_GUI-104.0-x86_64.AppImage> | `17bb380878322e33fa4a80a8f7129c7ddbdc51769ac5e856f22a7c8fb4229a6a` (AppImage, computed locally) |

## mkvmerge runtime libraries

The upstream Linux and macOS mkvmerge binaries are not static, so the release carries their libraries as archives:

| Archive | Contents | Source |
| --- | --- | --- |
| `mkvmerge-libs-x86_64-unknown-linux-gnu.tar.gz` | 22 shared libraries (Qt6 Core, ICU 56, Boost, FLAC, GnuTLS and others) | `usr/lib` inside the 104.0 AppImage |
| `mkvmerge-libs-aarch64-apple-darwin.tar.gz` | `libQt6Core.6.dylib` | `MKVToolNix.app/Contents/MacOS/libs/libQt6Core.6.11.2.dylib` in the 104.0 dmg |

On Linux the app sets `LD_LIBRARY_PATH` to the bundled `mkvmerge-libs` resource directory when it starts mkvmerge. On macOS the binary loads `@executable_path/libs/libQt6Core.6.dylib`, so the libraries are bundled into `Contents/MacOS/libs`. Linux still needs system `libz`, `libgmp` and `libstdc++`.

## Approved exceptions

- **Linux FFmpeg** is a BtbN branch snapshot (9.1 branch), not a tagged 9.1 release.
- **Linux mkvmerge** has no upstream-published checksum. The hash above was computed from the downloaded AppImage.

## Licensing

- Every FFmpeg build is GPL (`--enable-gpl`), required for `libx264` and `libx265`. None uses `--enable-nonfree`. The corresponding source is available from the FFmpeg project (<https://ffmpeg.org/download.html>) and each builder linked above.
- MKVToolNix is GPL-2.0. Source: <https://mkvtoolnix.download/downloads.html#source>.
- This application is MIT-licensed and runs these programs as separate processes.
