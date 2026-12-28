import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';

const version = JSON.parse(readFileSync('package.json', 'utf8')).version;
assert.match(version, /^\d+\.\d+\.\d+$/, 'Use a stable major.minor.patch version');
const [major, minor, patch] = version.split('.').map(Number);
assert.ok(minor < 100 && patch < 100 && major * 10000 + minor * 100 + patch <= 2100000000, 'Version must fit the Android versionCode scheme');
assert.equal(process.env.RELEASE_REF, `refs/tags/v${version}`, 'Release must run on the matching version tag');
assert.equal(JSON.parse(readFileSync('package-lock.json', 'utf8')).version, version);
assert.equal(JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version, version);
for (const path of ['src-tauri/Cargo.toml', 'src-tauri/core/Cargo.toml']) {
  const packageSection = readFileSync(path, 'utf8').split('[package]')[1]?.split(/^\[/m)[0];
  assert.equal(packageSection?.match(/^version\s*=\s*"([^"]+)"/m)?.[1], version, `${path} version mismatch`);
}
assert.ok(readFileSync(`Release-${version}.md`, 'utf8').trim(), 'Release notes must exist');
console.log(`Validated release v${version}`);
