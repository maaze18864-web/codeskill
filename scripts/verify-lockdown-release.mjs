#!/usr/bin/env node
/**
 * Verifies a candidate CodeSkill LockDown release directory before promotion.
 * Ensures all 4 required installers (Windows NSIS EXE, macOS DMG, Linux DEB,
 * Linux AppImage) are present, non-empty, match their manifests/checksums for
 * the target version, and have valid binary signatures.
 */
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const DEFAULT_MIN_BYTES = 10_000;

function sha256File(filePath) {
  const hash = crypto.createHash('sha256');
  hash.update(fs.readFileSync(filePath));
  return hash.digest('hex');
}

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, 'utf8'));
}

function parseChecksumFile(filePath) {
  const map = new Map();
  const lines = fs.readFileSync(filePath, 'utf8').split(/\r?\n/);
  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const match = /^([a-fA-F0-9]{64})\s+\*?(.+)$/.exec(trimmed);
    if (!match) continue;
    const hash = match[1].toLowerCase();
    const filename = path.basename(match[2].trim());
    map.set(filename, hash);
  }
  return map;
}

function hasValidBinarySignature(filePath, format, minBytes) {
  const stat = fs.statSync(filePath);
  if (stat.size < minBytes) {
    return { ok: false, reason: `file too small (${stat.size} bytes < ${minBytes})` };
  }

  const fd = fs.openSync(filePath, 'r');
  try {
    if (format === 'dmg') {
      if (stat.size < 512) {
        return { ok: false, reason: 'DMG smaller than 512-byte UDIF trailer' };
      }
      const trailer = Buffer.alloc(512);
      fs.readSync(fd, trailer, 0, 512, stat.size - 512);
      const exact = trailer.subarray(0, 4).toString('ascii') === 'koly';
      const fallback = trailer.includes(Buffer.from('koly', 'ascii'));
      if (!exact && !fallback) {
        return { ok: false, reason: 'missing UDIF "koly" trailer at fileSize - 512' };
      }
      return { ok: true, size: stat.size };
    }

    const header = Buffer.alloc(16);
    fs.readSync(fd, header, 0, 16, 0);

    if (format === 'exe') {
      if (header.subarray(0, 2).toString('ascii') !== 'MZ') {
        return { ok: false, reason: 'missing Windows PE "MZ" header' };
      }
    } else if (format === 'deb') {
      if (header.subarray(0, 8).toString('ascii') !== '!<arch>\n') {
        return { ok: false, reason: 'missing Debian archive "!<arch>\\n" header' };
      }
    } else if (format === 'appimage') {
      if (!header.subarray(0, 4).equals(Buffer.from([0x7f, 0x45, 0x4c, 0x46]))) {
        return { ok: false, reason: 'missing ELF magic header' };
      }
    } else {
      return { ok: false, reason: `unknown format "${format}"` };
    }

    return { ok: true, size: stat.size };
  } finally {
    fs.closeSync(fd);
  }
}

function verifyPackage({
  label,
  platform,
  format,
  canonicalFile,
  versionedFile,
  manifestFile,
  checksumFile,
  manifestMode,
  dir,
  version,
  minBytes,
}) {
  const errors = [];
  const requiredFiles = [canonicalFile, versionedFile];

  for (const name of requiredFiles) {
    const fullPath = path.join(dir, name);
    if (!fs.existsSync(fullPath)) {
      errors.push(`missing file ${name}`);
      continue;
    }
    const sig = hasValidBinarySignature(fullPath, format, minBytes);
    if (!sig.ok) {
      errors.push(`${name}: ${sig.reason}`);
    }
  }

  const manifestPath = path.join(dir, manifestFile);
  if (!fs.existsSync(manifestPath)) {
    errors.push(`missing manifest ${manifestFile}`);
  } else {
    try {
      const manifest = readJson(manifestPath);
      if (manifest.platform !== platform) {
        errors.push(`${manifestFile}: platform "${manifest.platform}" !== "${platform}"`);
      }
      if (manifest.version !== version) {
        errors.push(`${manifestFile}: version "${manifest.version}" !== "${version}"`);
      }
      if (manifestMode === 'single') {
        if (manifest.filename !== canonicalFile) {
          errors.push(`${manifestFile}: filename "${manifest.filename}" !== "${canonicalFile}"`);
        }
        const canonicalPath = path.join(dir, canonicalFile);
        if (fs.existsSync(canonicalPath)) {
          const actualHash = sha256File(canonicalPath);
          if (String(manifest.sha256 || '').toLowerCase() !== actualHash) {
            errors.push(`${manifestFile}: sha256 mismatch for ${canonicalFile}`);
          }
        }
      } else if (manifestMode === 'multi') {
        const listed = Array.isArray(manifest.files)
          ? manifest.files.map((entry) => path.basename(String(entry)))
          : [];
        for (const name of requiredFiles) {
          if (!listed.includes(name)) {
            errors.push(`${manifestFile}: missing "${name}" in files list`);
          }
        }
      }
    } catch (err) {
      errors.push(`${manifestFile}: invalid JSON (${err.message})`);
    }
  }

  const checksumPath = path.join(dir, checksumFile);
  if (!fs.existsSync(checksumPath)) {
    errors.push(`missing checksums ${checksumFile}`);
  } else {
    const checksums = parseChecksumFile(checksumPath);
    for (const name of requiredFiles) {
      const fullPath = path.join(dir, name);
      const expected = checksums.get(name);
      if (!expected) {
        errors.push(`${checksumFile}: missing entry for ${name}`);
      } else if (fs.existsSync(fullPath)) {
        const actual = sha256File(fullPath);
        if (actual !== expected) {
          errors.push(`${checksumFile}: sha256 mismatch for ${name}`);
        }
      }
    }
  }

  return {
    label,
    platform,
    canonicalFile,
    versionedFile,
    passed: errors.length === 0,
    errors,
  };
}

export function verifyCandidateRelease({
  dir,
  version,
  minBytes = DEFAULT_MIN_BYTES,
  summaryFile,
}) {
  const cleanVersion = String(version || '').replace(/^v/, '').trim();
  if (!cleanVersion) {
    throw new Error('Expected non-empty release version.');
  }
  if (!dir || !fs.existsSync(dir)) {
    throw new Error(`Candidate release directory does not exist: ${dir}`);
  }

  const specs = [
    {
      label: 'Windows NSIS EXE',
      platform: 'windows',
      format: 'exe',
      canonicalFile: 'CodeSkill-LockDown-Setup.exe',
      versionedFile: `CodeSkill-LockDown-${cleanVersion}-Setup.exe`,
      manifestFile: 'release-manifest-windows.json',
      checksumFile: 'SHA256SUMS-windows.txt',
      manifestMode: 'single',
    },
    {
      label: 'macOS DMG',
      platform: 'macos',
      format: 'dmg',
      canonicalFile: 'codeskill-lockdown.dmg',
      versionedFile: `CodeSkill-LockDown-${cleanVersion}.dmg`,
      manifestFile: 'release-manifest-macos.json',
      checksumFile: 'SHA256SUMS-macos.txt',
      manifestMode: 'single',
    },
    {
      label: 'Linux DEB',
      platform: 'linux',
      format: 'deb',
      canonicalFile: 'codeskill-lockdown.deb',
      versionedFile: `CodeSkill-LockDown-${cleanVersion}.deb`,
      manifestFile: 'release-manifest-linux.json',
      checksumFile: 'SHA256SUMS-linux.txt',
      manifestMode: 'multi',
    },
    {
      label: 'Linux AppImage',
      platform: 'linux',
      format: 'appimage',
      canonicalFile: 'codeskill-lockdown.AppImage',
      versionedFile: `CodeSkill-LockDown-${cleanVersion}.AppImage`,
      manifestFile: 'release-manifest-linux.json',
      checksumFile: 'SHA256SUMS-linux.txt',
      manifestMode: 'multi',
    },
  ];

  const results = specs.map((spec) =>
    verifyPackage({ ...spec, dir, version: cleanVersion, minBytes }),
  );
  const allPassed = results.every((r) => r.passed);

  const lines = [
    `### LockDown Candidate Release Verification (v${cleanVersion})`,
    '',
    '| Package | Status | Canonical Asset | Details |',
    '| :--- | :--- | :--- | :--- |',
    ...results.map((r) => {
      const status = r.passed ? 'PASS' : 'FAIL';
      const details = r.passed ? 'Present, valid binary, version & checksums match' : r.errors.join('; ');
      return `| ${r.label} | ${status} | \`${r.canonicalFile}\` | ${details} |`;
    }),
    '',
  ];
  const markdownReport = lines.join('\n');

  if (summaryFile) {
    fs.appendFileSync(summaryFile, `${markdownReport}\n`, 'utf8');
  }

  return {
    passed: allPassed,
    version: cleanVersion,
    results,
    markdownReport,
  };
}

function parseCliArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token === '--dir') args.dir = argv[++i];
    else if (token === '--version') args.version = argv[++i];
    else if (token === '--min-bytes') args.minBytes = Number(argv[++i]);
    else if (token === '--summary-file') args.summaryFile = argv[++i];
  }
  return args;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const cli = parseCliArgs(process.argv.slice(2));
    const report = verifyCandidateRelease({
      dir: cli.dir || 'release-assets',
      version: cli.version,
      minBytes: Number.isFinite(cli.minBytes) ? cli.minBytes : DEFAULT_MIN_BYTES,
      summaryFile: cli.summaryFile || process.env.GITHUB_STEP_SUMMARY,
    });

    console.log(report.markdownReport);
    if (!report.passed) {
      for (const pkg of report.results.filter((r) => !r.passed)) {
        const msg = `[${pkg.label}] Candidate release verification failed: ${pkg.errors.join('; ')}`;
        if (process.env.GITHUB_ACTIONS === 'true') {
          console.error(`::error::${msg}`);
        } else {
          console.error(`ERROR: ${msg}`);
        }
      }
      process.exit(1);
    }
  } catch (err) {
    console.error(`ERROR: ${err.message}`);
    process.exit(1);
  }
}
