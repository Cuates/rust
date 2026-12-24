import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { Readable } from 'node:stream';
import { finished } from 'node:stream/promises';

// The shared GitHub Release of sidecar binaries published by the MKV Filter Metadata project.
// This app only downloads the FFmpeg and FFprobe files it needs (not mkvmerge, not Intel macOS).
// NOTE: The hash map below is tightly coupled to the binaries hosted at this URL.
// If you update the URL or the release assets, you MUST regenerate and update the hashes below.
const REPO_URL = "https://github.com/Cuates/rust/releases/download/mkv-filter-metadata-sidecars-2026-12";
const TARGET_DIR = path.resolve(process.cwd(), 'backend/sidecars');

// Map of filename to expected SHA-256 hash (from the release's SHA256SUMS.txt).
const sidecars = {
    "ffmpeg-aarch64-apple-darwin": "bc18dd239c4e699e080f0d92d3707004a160da54e12f8d4946e4145080143d40",
    "ffmpeg-x86_64-pc-windows-msvc.exe": "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07",
    "ffmpeg-x86_64-unknown-linux-gnu": "4c3c9a9905fae6e76cb4de93891dc8b328f92dc5ef9115c112f7b2bd486c9322",
    "ffprobe-aarch64-apple-darwin": "9f0f5582b5d59c26279309b71fa8d7e2cec23910a2dfb0212e6724f2e18a521d",
    "ffprobe-x86_64-pc-windows-msvc.exe": "df0199f606faa88e9ad192732a7c3987acfb647663534c297772e17730611a08",
    "ffprobe-x86_64-unknown-linux-gnu": "8040bf9826da26ec26c76798c6845c6976df49f0d38ac0ac184cf4161383ca5f"
};

async function verifyChecksum(filePath, expectedHash) {
    if (!expectedHash || expectedHash === "FILE_NOT_FOUND") {
        throw new Error("Strict hash verification failed: No valid hash provided.");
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
            console.log(`✅ Skipped ${filename} (hash verified)`);
            return;
        }
        console.warn(`⚠️ Hash mismatch on existing ${filename} – re-downloading`);
        fs.unlinkSync(destination); // fall through to download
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
    if (!filename.endsWith('.exe')) {
        fs.chmodSync(destination, 0o755);
    }

    console.log(`✅ Successfully downloaded and verified ${filename}`);
}

async function main() {
    if (!fs.existsSync(TARGET_DIR)) {
        fs.mkdirSync(TARGET_DIR, { recursive: true });
    }

    try {
        const downloads = Object.entries(sidecars).map(([filename, hash]) =>
            downloadFile(filename, hash)
        );
        await Promise.all(downloads);
        console.log("🎉 All sidecars are ready and verified!");
    } catch (error) {
        console.error("❌ Error downloading sidecars:", error);
        process.exit(1);
    }
}

main();