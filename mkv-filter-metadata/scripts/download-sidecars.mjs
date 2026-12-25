import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { Readable } from 'node:stream';
import { finished } from 'node:stream/promises';

// GitHub Release hosting this app's sidecar binaries (see backend/sidecars/SOURCES.md).
// NOTE: The hash map below is tightly coupled to the binaries hosted at this URL.
// If you update the URL or rebuild the binaries, you MUST regenerate and update the hashes below.
const REPO_URL = "https://github.com/Cuates/rust/releases/download/mkv-filter-metadata-sidecars-2026-12";
const TARGET_DIR = path.resolve(process.cwd(), 'backend/sidecars');

// Map of filename to expected SHA-256 hash. Every entry must have a hash;
// a missing hash is an error, never a skipped check.
// Usage: node scripts/download-sidecars.mjs [--all]
//   (default) fetch only the files for this device's OS and CPU
//   --all     fetch every platform (for releases or cross-platform packaging)
const sidecars = {
    "ffmpeg-aarch64-apple-darwin": "bc18dd239c4e699e080f0d92d3707004a160da54e12f8d4946e4145080143d40",
    "ffmpeg-x86_64-pc-windows-msvc.exe": "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07",
    "ffmpeg-x86_64-unknown-linux-gnu": "4c3c9a9905fae6e76cb4de93891dc8b328f92dc5ef9115c112f7b2bd486c9322",
    "ffprobe-aarch64-apple-darwin": "9f0f5582b5d59c26279309b71fa8d7e2cec23910a2dfb0212e6724f2e18a521d",
    "ffprobe-x86_64-pc-windows-msvc.exe": "df0199f606faa88e9ad192732a7c3987acfb647663534c297772e17730611a08",
    "ffprobe-x86_64-unknown-linux-gnu": "8040bf9826da26ec26c76798c6845c6976df49f0d38ac0ac184cf4161383ca5f",
    "mkvmerge-aarch64-apple-darwin": "c1f88a57744b18119b7c8b581c2697ea443ade9d958aafe8ccff85398e28b911",
    "mkvmerge-x86_64-pc-windows-msvc.exe": "e95ad4c93fc8a070ba7e0f2da070c65b2dd98f9660569f3edea717416fb34c4e",
    "mkvmerge-x86_64-unknown-linux-gnu": "ee2d258cb43bf19b52101f429091a38217e542cee29a9722523a1c88e8fccb99"
};

// Runtime libraries that mkvmerge needs on Linux and macOS, as tar.gz archives.
// Each is extracted into backend/sidecars/mkvmerge-libs/ on a matching device and
// bundled with the app (see tauri.linux.conf.json and tauri.macos.conf.json).
const libArchives = {
    "mkvmerge-libs-aarch64-apple-darwin.tar.gz": "1d736a772c68fec60d12bfc54e615d92b12ee23098a20825a3d7efaeda6c91ea",
    "mkvmerge-libs-x86_64-unknown-linux-gnu.tar.gz": "bd9c90084707d34fc824f1548f59478ead9717bb960a67e460553150c8dbf773"
};
const LIBS_DIR = path.join(TARGET_DIR, 'mkvmerge-libs');

// Rust target triple of the machine running this script.
function currentTriple() {
    const arch = { x64: 'x86_64', arm64: 'aarch64' }[process.arch];
    const os = {
        win32: 'pc-windows-msvc',
        darwin: 'apple-darwin',
        linux: 'unknown-linux-gnu'
    }[process.platform];
    if (!arch || !os) {
        throw new Error(`Unsupported platform: ${process.platform}/${process.arch}`);
    }
    return `${arch}-${os}`;
}

// Selects the sidecars to fetch: only this device's by default, every file with --all.
function selectSidecars(all) {
    const entries = [...Object.entries(sidecars), ...Object.entries(libArchives)];
    if (all) return entries;
    const triple = currentTriple();
    const selected = entries.filter(([filename]) => filename.includes(`-${triple}`));
    if (selected.length === 0) {
        throw new Error(`No sidecars are defined for ${triple}`);
    }
    return selected;
}

async function verifyChecksum(filePath, expectedHash) {
    if (!expectedHash) {
        throw new Error(`No SHA-256 hash is pinned for ${path.basename(filePath)}`);
    }

    return new Promise((resolve, reject) => {
        const hash = crypto.createHash('sha256');
        const stream = fs.createReadStream(filePath);
        stream.on('error', err => reject(err));
        stream.on('data', chunk => hash.update(chunk));
        stream.on('end', () => {
            const actualHash = hash.digest('hex');
            resolve(actualHash === expectedHash);
        });
    });
}

async function downloadFile(filename, expectedHash) {
    const url = `${REPO_URL}/${filename}`;
    const destination = path.join(TARGET_DIR, filename);

    if (fs.existsSync(destination)) {
        const isValid = await verifyChecksum(destination, expectedHash);
        if (isValid) {
            console.log(`✅ Skipped ${filename} (Already exists and verified)`);
            return;
        } else {
            console.log(`⚠️ Checksum mismatch for existing ${filename}. Redownloading...`);
            fs.unlinkSync(destination);
        }
    }

    console.log(`⬇️ Downloading ${filename}...`);
    const response = await fetch(url);

    if (!response.ok) throw new Error(`Failed to fetch ${url}: ${response.statusText}`);

    const fileStream = fs.createWriteStream(destination, { flags: 'wx' });
    await finished(Readable.fromWeb(response.body).pipe(fileStream));

    // Verify checksum
    const isValid = await verifyChecksum(destination, expectedHash);
    if (!isValid) {
        fs.unlinkSync(destination);
        throw new Error(`Checksum mismatch for ${filename}. File deleted for security.`);
    }

    // Ensure the binary is executable on macOS/Linux
    if (!filename.endsWith('.exe') && !filename.endsWith('.tar.gz')) {
        fs.chmodSync(destination, 0o755);
    }

    console.log(`✅ Successfully downloaded and verified ${filename}`);
}

// Unpacks this device's mkvmerge library archive into LIBS_DIR (replacing any old copy).
function extractLibs() {
    const archive = Object.keys(libArchives).find((name) => name.includes(`-${currentTriple()}.`));
    if (!archive) return;
    fs.rmSync(LIBS_DIR, { recursive: true, force: true });
    fs.mkdirSync(LIBS_DIR, { recursive: true });
    execFileSync('tar', ['-xzf', path.join(TARGET_DIR, archive), '-C', LIBS_DIR]);
    console.log(`📦 Extracted ${archive} into ${path.relative(process.cwd(), LIBS_DIR)}`);
}

async function main() {
    if (!fs.existsSync(TARGET_DIR)) {
        fs.mkdirSync(TARGET_DIR, { recursive: true });
    }

    try {
        const downloads = selectSidecars(process.argv.includes('--all')).map(([filename, hash]) =>
            downloadFile(filename, hash)
        );
        await Promise.all(downloads);
        extractLibs();
        console.log("🎉 All sidecars are ready and verified!");
    } catch (error) {
        console.error("❌ Error downloading sidecars:", error);
        process.exit(1);
    }
}

main();