import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { verifyCandidateRelease } from './verify-lockdown-release.mjs';

function makeValidPayload(format, size = 12_000) {
  const buf = Buffer.alloc(size, 0x20);
  if (format === 'exe') {
    buf.write('MZ', 0, 'ascii');
  } else if (format === 'dmg') {
    buf.write('koly', size - 512, 'ascii');
  } else if (format === 'deb') {
    buf.write('!<arch>\n', 0, 'ascii');
  } else if (format === 'appimage') {
    Buffer.from([0x7f, 0x45, 0x4c, 0x46]).copy(buf, 0);
  }
  return buf;
}

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex');
}

function createValidCandidateDir(version = '1.2.3') {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lockdown-verify-'));

  const exeBuf = makeValidPayload('exe');
  const dmgBuf = makeValidPayload('dmg');
  const debBuf = makeValidPayload('deb');
  const appImageBuf = makeValidPayload('appimage');

  const files = [
    ['CodeSkill-LockDown-Setup.exe', exeBuf],
    [`CodeSkill-LockDown-${version}-Setup.exe`, exeBuf],
    ['codeskill-lockdown.dmg', dmgBuf],
    [`CodeSkill-LockDown-${version}.dmg`, dmgBuf],
    ['codeskill-lockdown.deb', debBuf],
    [`CodeSkill-LockDown-${version}.deb`, debBuf],
    ['codeskill-lockdown.AppImage', appImageBuf],
    [`CodeSkill-LockDown-${version}.AppImage`, appImageBuf],
  ];
  for (const [name, buf] of files) {
    fs.writeFileSync(path.join(dir, name), buf);
  }

  fs.writeFileSync(
    path.join(dir, 'release-manifest-windows.json'),
    JSON.stringify({ platform: 'windows', version, filename: 'CodeSkill-LockDown-Setup.exe', sha256: sha256(exeBuf) }),
  );
  fs.writeFileSync(
    path.join(dir, 'SHA256SUMS-windows.txt'),
    `${sha256(exeBuf)}  CodeSkill-LockDown-Setup.exe\n${sha256(exeBuf)}  CodeSkill-LockDown-${version}-Setup.exe\n`,
  );

  fs.writeFileSync(
    path.join(dir, 'release-manifest-macos.json'),
    JSON.stringify({ platform: 'macos', version, filename: 'codeskill-lockdown.dmg', sha256: sha256(dmgBuf) }),
  );
  fs.writeFileSync(
    path.join(dir, 'SHA256SUMS-macos.txt'),
    `${sha256(dmgBuf)}  codeskill-lockdown.dmg\n${sha256(dmgBuf)}  CodeSkill-LockDown-${version}.dmg\n`,
  );

  fs.writeFileSync(
    path.join(dir, 'release-manifest-linux.json'),
    JSON.stringify({
      platform: 'linux',
      version,
      files: [
        'dist-linux/codeskill-lockdown.deb',
        `dist-linux/CodeSkill-LockDown-${version}.deb`,
        'dist-linux/codeskill-lockdown.AppImage',
        `dist-linux/CodeSkill-LockDown-${version}.AppImage`,
      ],
    }),
  );
  fs.writeFileSync(
    path.join(dir, 'SHA256SUMS-linux.txt'),
    [
      `${sha256(debBuf)}  dist-linux/codeskill-lockdown.deb`,
      `${sha256(debBuf)}  dist-linux/CodeSkill-LockDown-${version}.deb`,
      `${sha256(appImageBuf)}  dist-linux/codeskill-lockdown.AppImage`,
      `${sha256(appImageBuf)}  dist-linux/CodeSkill-LockDown-${version}.AppImage`,
    ].join('\n'),
  );

  return dir;
}

test('passes when all 4 packages are present, valid, and match version and checksums', () => {
  const dir = createValidCandidateDir('1.2.3');
  const summaryPath = path.join(dir, 'summary.md');
  try {
    const report = verifyCandidateRelease({ dir, version: '1.2.3', summaryFile: summaryPath });
    assert.equal(report.passed, true);
    assert.equal(report.results.length, 4);
    assert.ok(report.results.every((r) => r.passed));
    const summary = fs.readFileSync(summaryPath, 'utf8');
    assert.match(summary, /Windows NSIS EXE \| PASS/);
    assert.match(summary, /macOS DMG \| PASS/);
    assert.match(summary, /Linux DEB \| PASS/);
    assert.match(summary, /Linux AppImage \| PASS/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('fails and identifies Linux AppImage when AppImage is missing from candidate or manifest', () => {
  const dir = createValidCandidateDir('1.2.3');
  try {
    fs.unlinkSync(path.join(dir, 'codeskill-lockdown.AppImage'));
    const report = verifyCandidateRelease({ dir, version: '1.2.3' });
    assert.equal(report.passed, false);
    const appImage = report.results.find((r) => r.label === 'Linux AppImage');
    const deb = report.results.find((r) => r.label === 'Linux DEB');
    assert.equal(appImage?.passed, false);
    assert.match(appImage?.errors.join('; ') ?? '', /missing file codeskill-lockdown\.AppImage/);
    assert.equal(deb?.passed, true);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('fails and identifies Windows NSIS EXE when installer is empty or has wrong header', () => {
  const dir = createValidCandidateDir('1.2.3');
  try {
    fs.writeFileSync(path.join(dir, 'CodeSkill-LockDown-Setup.exe'), Buffer.alloc(0));
    const report = verifyCandidateRelease({ dir, version: '1.2.3' });
    assert.equal(report.passed, false);
    const win = report.results.find((r) => r.label === 'Windows NSIS EXE');
    assert.equal(win?.passed, false);
    assert.match(win?.errors.join('; ') ?? '', /file too small/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('fails and identifies macOS DMG when manifest version mismatches target version', () => {
  const dir = createValidCandidateDir('1.2.3');
  try {
    const manifestPath = path.join(dir, 'release-manifest-macos.json');
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
    manifest.version = '1.2.2';
    fs.writeFileSync(manifestPath, JSON.stringify(manifest));

    const report = verifyCandidateRelease({ dir, version: '1.2.3' });
    assert.equal(report.passed, false);
    const mac = report.results.find((r) => r.label === 'macOS DMG');
    assert.equal(mac?.passed, false);
    assert.match(mac?.errors.join('; ') ?? '', /version "1\.2\.2" !== "1\.2\.3"/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
