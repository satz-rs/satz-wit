import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const root = import.meta.dirname;
export const project = 'satz-wit';
export const manifest = 'Cargo.toml';
const stable = /^(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}$/;
const git = (cwd, ...args) =>
  execFileSync('git', ['--no-replace-objects', ...args], { cwd, encoding: 'utf8' }).trimEnd();

function identity(cwd, revision) {
  const source = git(cwd, 'show', revision + ':' + manifest);
  // Only accept the simple, single-line identity fields used in this repository.
  const section = source.split(/^\s*\[package\]\s*$/m)[1]?.split(/^\s*\[/m)[0] ?? '';
  const fields = {};
  for (const line of section.split('\n')) {
    if (!/^\s*["']?(name|version)\b/.test(line)) continue;
    const match = line.match(/^\s*(name|version)\s*=\s*(["'])([^"']+)\2\s*(?:#.*)?$/);
    if (!match || Object.hasOwn(fields, match[1])) throw new Error('invalid package identity');
    fields[match[1]] = match[3];
  }
  if (fields.name !== project || !stable.test(fields.version)) throw new Error('missing or invalid package identity');
  return fields.version;
}

function impact(message) {
  const header = message.split('\n', 1)[0].match(/^([a-z]+)(?:\([^)]+\))?(!)?: .+$/);
  if (!header) return 0;
  if (header[2] || /^BREAKING[ -]CHANGE: .+/m.test(message)) return 3;
  return header[1] === 'feat' ? 2 : Number(header[1] === 'fix');
}

function previous(cwd) {
  const tags = git(cwd, 'tag', '--merged', 'HEAD', '--list', 'v*', '--sort=-version:refname').split('\n').filter(Boolean);
  for (const tag of tags) {
    if (!stable.test(tag.slice(1))) throw new Error('invalid tag ' + tag);
    if (identity(cwd, 'refs/tags/' + tag) !== tag.slice(1)) throw new Error('manifest differs from tag ' + tag);
  }
  return tags[0];
}

export function preview(cwd = root) {
  if (git(cwd, 'status', '--porcelain')) throw new Error('commit or isolate pending changes first');
  const base = previous(cwd);
  const range = base ? 'refs/tags/' + base + '..HEAD' : 'HEAD';
  const messages = git(cwd, 'log', '-z', '--format=%B', range).split('\0').filter(m => m.trim());
  const current = identity(cwd, 'HEAD');
  let version = '0.1.0';
  if (base) {
    const bump = messages.reduce((max, message) => Math.max(max, impact(message)), 0);
    if (!bump) {
      if (current !== base.slice(1)) throw new Error('version changed without a release commit');
      return null;
    }
    const parts = base.slice(1).split('.').map(BigInt);
    parts[3 - bump]++;
    version = parts.fill(0n, 4 - bump).join('.');
  }
  const tag = 'v' + version;
  if (current !== version || git(cwd, 'tag', '--list', tag)) {
    throw new Error(project + ' requires a fresh ' + tag + ' and matching manifest');
  }
  return {
    commit: git(cwd, 'rev-parse', 'HEAD'),
    contract: 'satz:plugin@0.3.0',
    notes: messages.map(m => '- ' + m.split('\n', 1)[0]).join('\n'),
    project, state: 'candidate', tag, version,
  };
}

export function packageFiles(out, version, { allowDirty = false } = {}) {
  const target = resolve(process.env.CARGO_TARGET_DIR ?? join(root, 'target'));
  const args = ['package', '--locked', '--offline', '--target-dir', target];
  if (allowDirty) args.push('--allow-dirty');
  execFileSync('cargo', args, { cwd: root });
  const name = project + '-' + version;
  const archive = name + '.crate';
  copyFileSync(join(target, 'package', archive), join(out, archive));
  const wit = execFileSync('tar', ['-xOzf', join(out, archive), name + '/plugin.wit']);
  if (!wit.equals(readFileSync(join(root, 'plugin.wit'))) || !wit.toString().startsWith('package satz:plugin@0.3.0;')) {
    throw new Error('packaged WIT mismatch');
  }
  writeFileSync(join(out, 'plugin.wit'), wit);
  return { [archive]: 'crate', 'plugin.wit': 'interface' };
}

function deliver(directory, release) {
  mkdirSync(dirname(directory), { recursive: true });
  mkdirSync(directory);
  const files = packageFiles(directory, release.version);
  const inventory = Object.keys(files).sort().map(path => ({
    digest: createHash('sha256').update(readFileSync(join(directory, path))).digest('hex'),
    kind: files[path], path,
  }));
  if (JSON.stringify(preview()) !== JSON.stringify(release)) throw new Error('source changed during packaging');
  const record = { ...release, inventory };
  writeFileSync(join(directory, 'release.json'), JSON.stringify(record, null, 2) + '\n', { flag: 'wx' });
  return record;
}

if (import.meta.main) {
  const { values: { out } } = parseArgs({ options: { out: { type: 'string' } } });
  const release = preview();
  const result = out && release ? deliver(resolve(out), release) : release;
  process.stdout.write(JSON.stringify(result, null, 2) + '\n');
}
