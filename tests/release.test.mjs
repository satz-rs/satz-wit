import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import test from 'node:test';
import { preview, packageFiles, project, manifest } from '../release.mjs';

const root = dirname(import.meta.dirname);
const target = resolve(process.env.CARGO_TARGET_DIR ?? join(root, 'target'));
const read = file => readFileSync(join(root, file), 'utf8');
const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8' }).trim();

function scratch(t) {
  mkdirSync(target, { recursive: true });
  const dir = mkdtempSync(join(target, 'release-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

const files = [
  '.github/workflows/check.yml', '.gitignore', 'LICENSE-APACHE', 'NOTICE', 'README.md',
  'docs/guide.md', 'release.mjs', 'tests/release.test.mjs',
  'Cargo.toml', 'Cargo.lock', 'release-plz.toml', 'plugin.wit',
  'generate/Cargo.lock', 'generate/Cargo.toml', 'generate/src/main.rs',
  'example/Cargo.toml', 'example/Cargo.lock', 'example/src/lib.rs', 'example/build.rs',
  ...'bindings build decode diagram guest lib metadata metadata_tests sources'.split(' ').map(s => 'src/' + s + '.rs'),
].sort();

function inventory(paths) {
  assert.deepEqual(paths.sort(), files);
  for (const file of paths) {
    const path = join(root, file);
    assert.ok(lstatSync(path).isFile());
    const text = read(file);
    assert.doesNotMatch(text, /(?:^|[\s("])\/(?:home|Users)\/|crates\/satz[-]|secret[_-]?key|pyth[o]n|\.p[y]\b/i);
    if (file.endsWith('.md')) {
      for (const [, link] of text.matchAll(/\]\(([^)#]+)/g)) {
        const to = realpathSync(resolve(dirname(path), link));
        assert.ok(to.startsWith(root + sep) && lstatSync(to).isFile(), link);
      }
    }
  }
}

test('public files, commands, credits and local links', () => {
  inventory(git(root, 'ls-files', '--cached', '--others', '--exclude-standard', '-z').split('\0').slice(0, -1));
  assert.ok(read('NOTICE').includes(project));
  assert.match(read('NOTICE'), /source_revision = [0-9a-f]{40}/);
  assert.match(read('LICENSE-APACHE'), /Apache License/);
  assert.match(read('docs/guide.md'), /node release\.mjs --out/);
  assert.match(read('.github/workflows/check.yml'), /node --test/);
  assert.throws(() => inventory(files.filter(f => f !== 'NOTICE')));
  assert.throws(() => inventory([...files, 'scratch']));
});

function history(t) {
  const dir = scratch(t);
  const run = (...args) => git(dir, ...args);
  run('init', '-q');
  run('config', 'user.email', 'test@example.org');
  run('config', 'user.name', 'Test');
  run('config', 'commit.gpgSign', 'false');
  run('config', 'tag.gpgSign', 'false');
  const path = join(dir, manifest);
  mkdirSync(dirname(path), { recursive: true });
  const commit = (title, version, extra = '') => {
    writeFileSync(path, '[package]\n' + 'name = "' + project + '"\nversion = "' + version + '"\n' + extra);
    run('add', '.');
    run('commit', '-qm', title, '--allow-empty');
  };
  commit('feat: first', '0.1.0');
  return { dir, run, commit, path };
}

test('first release is side-effect free and highest impact wins once', t => {
  const { dir, run, commit } = history(t);
  const first = preview(dir);
  assert.equal(first.tag, 'v0.1.0');
  assert.equal(first.commit, run('rev-parse', 'HEAD'));
  assert.equal(first.notes, '- feat: first');
  assert.equal(run('tag'), '');
  assert.equal(run('status', '--porcelain'), '');
  for (const [title, version] of [
    ['fix(a): one', '0.1.1'], ['feat: two', '0.2.0'],
    ['feat!: three', '1.0.0'], ['fix: four\n\nBREAKING CHANGE: new inputs', '2.0.0'],
  ]) {
    run('tag', preview(dir).tag);
    commit(title, version);
    commit('fix: last', version);
    assert.equal(preview(dir).version, version);
  }
});

test('docs alone produce no release and cannot change the version', t => {
  const { dir, run, commit } = history(t);
  run('tag', 'v0.1.0');
  commit('docs: guide', '0.1.0');
  assert.equal(preview(dir), null);
  commit('docs: guide', '0.1.1');
  assert.throws(() => preview(dir), /version/);
});

test('mismatched and malformed release tags fail', t => {
  const { dir, run, commit } = history(t);
  run('tag', 'v0.2.0');
  commit('fix: new', '0.2.1');
  assert.throws(() => preview(dir), /tag/);
  run('tag', '-d', 'v0.2.0');
  run('tag', 'v00.1.0');
  assert.throws(() => preview(dir), /invalid tag/);
});

test('dirty, stale, repeated, malformed and absent identities fail', t => {
  const { dir, run, commit, path } = history(t);
  run('tag', 'v0.1.0');
  commit('fix: stale', '0.1.0');
  assert.throws(() => preview(dir), /v0\.1\.1/);
  commit('fix: duplicate', '0.1.1', "version='0.1.0'\n");
  assert.throws(() => preview(dir), /identity/);
  commit('fix: invalid', '0.01.1');
  assert.throws(() => preview(dir), /identity/);
  writeFileSync(path, '');
  assert.throws(() => preview(dir), /pending/);
  run('commit', '-qam', 'fix: missing');
  assert.throws(() => preview(dir), /identity/);
});

test('release pull requests create drafts without registry publication', () => {
  const config = read('release-plz.toml');
  for (const setting of ['git_only = true', 'publish = false', 'release_always = false',
    'git_release_draft = true', 'features_always_increment_minor = true']) {
    assert.ok(config.split('\n').includes(setting), setting);
  }
});

function stage(source, destination, names) {
  for (const name of names) {
    mkdirSync(dirname(join(destination, name)), { recursive: true });
    copyFileSync(join(source, name), join(destination, name));
  }
}

const example = files.filter(path => path.startsWith('example/'));

test('stage only approved example sources', t => {
  const dir = scratch(t);
  stage(root, dir, example);
  mkdirSync(join(dir, 'example/target'));
  writeFileSync(join(dir, 'example/target/cache'), '');
  writeFileSync(join(dir, 'example/secret'), '');
  const out = join(dir, 'staged');
  stage(dir, out, example);
  assert.throws(() => lstatSync(join(out, 'example/secret')), { code: 'ENOENT' });
  assert.throws(() => lstatSync(join(out, 'example/target')), { code: 'ENOENT' });
});

const check = ['run', '--offline', '--locked', '--manifest-path', 'generate/Cargo.toml', '--', '--check'];
const env = { ...process.env, CARGO_TARGET_DIR: target };

test('binding check refuses stale output without replacing it', t => {
  const dir = scratch(t);
  stage(root, dir, files.filter(f => f.startsWith('generate/') || f === 'plugin.wit'));
  mkdirSync(join(dir, 'src'));
  const path = join(dir, 'src/bindings.rs');
  writeFileSync(path, '// stale');
  const result = spawnSync('cargo', check, { cwd: dir, env, encoding: 'utf8' });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /stale bindings/);
  assert.equal(readFileSync(path, 'utf8'), '// stale');
});

test('features, binding parity, exact crate inventory and isolated Wasm guest', t => {
  const out = scratch(t);
  const version = read(manifest).match(/^version = "([^"]+)"/m)[1];
  const name = project + '-' + version;
  const cargo = args => execFileSync('cargo', args, { cwd: root, env });
  for (const flags of [[], ['--no-default-features', '--features', 'build'], ['--all-features']]) {
    cargo(['test', '--offline', '--locked', '--lib', ...flags]);
  }
  cargo(check);
  const paths = packageFiles(out, version, { allowDirty: true });
  assert.deepEqual(Object.keys(paths).sort(), ['plugin.wit', name + '.crate']);
  const archive = join(out, name + '.crate');
  const members = execFileSync('tar', ['-tzf', archive], { encoding: 'utf8' }).trim().split('\n');
  const expected = [...files.filter(f => f.startsWith('src/')), 'docs/guide.md', 'README.md',
    'LICENSE-APACHE', 'NOTICE', 'plugin.wit', 'Cargo.toml', 'Cargo.toml.orig', 'Cargo.lock', '.cargo_vcs_info.json'];
  assert.deepEqual(members.sort(), expected.map(path => name + '/' + path).sort());
  execFileSync('tar', ['-xzf', archive, '-C', out]);
  assert.equal(readFileSync(join(out, name, 'plugin.wit'), 'utf8'), read('plugin.wit'));
  assert.equal(readFileSync(join(out, 'plugin.wit'), 'utf8'), read('plugin.wit'));
  stage(root, join(out, name), example);
  execFileSync('cargo', ['build', '--locked', '--release', '--offline', '--target', 'wasm32-unknown-unknown'],
    { cwd: join(out, name, 'example'), env });
});
