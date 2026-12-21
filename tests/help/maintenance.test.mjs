import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { baseCommit, checkNativeRoutes, checkRelease, checkShell, impact, readRegistry } from '../../scripts/help-impact.mjs';

const shell = 'crates/app/src/browser.rs';
const canvas = 'site/canvas/js/home.js';
const agent = 'crates/app/src/permissions.rs';
const bindings = `fn bind_browser_keys() {
    bind("F1");
}
fn render_downloads_bar() {
    show("Downloads");
}
`;
const feature = (path, article) => ({ paths: [path], context: article, articles: [article] });
const rules = {
  shortcuts: { browser: ['bind_browser_keys'], context: 'shortcuts', articles: ['shortcuts'] },
  downloads: { browser: ['render_downloads_bar'], context: 'downloads', articles: ['downloads'] },
  shell: feature(shell, 'getting-started'),
  permissions: feature('crates/app/src/permissions{.rs,/**}', 'agents/permissions'),
  canvas: feature('site/canvas/**', 'canvas'),
  releases: feature('Cargo.toml', 'whats-new')
};

// Exercise real commits, untracked work and the index without touching the checkout.
function setup(t) {
  const parent = realpathSync(tmpdir());
  const root = mkdtempSync(join(parent, 'ternlet-help-test-'));
  t.after(() => {
    const target = realpathSync(root);
    assert.equal(dirname(target), parent);
    assert.ok(basename(target).startsWith('ternlet-help-test-'));
    rmSync(target, { recursive: true, force: true });
  });
  const git = (...args) => execFileSync('git', [
    '-c', 'user.name=Ternlet Help', '-c', 'user.email=help@example.invalid',
    '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=.git/no-hooks',
    '-c', 'core.autocrlf=false', ...args
  ], { cwd: root, encoding: 'utf8', windowsHide: true }).trim();
  const write = (file, value) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), value);
  };
  const doc = (article, text) => write(`help/articles/${article}.md`, text);
  const commit = message => {
    git('add', '--all');
    git('commit', '-qm', message);
    return git('rev-parse', 'HEAD');
  };
  const configure = features => {
    write('help/features.json', JSON.stringify(features));
    const articles = new Set(Object.values(features).flatMap(f => f.articles));
    write('help/index.json', JSON.stringify([{ articles: [...articles] }]));
  };
  git('init', '-q', '--template=', '-b', 'main');
  configure(rules);
  for (const { context } of Object.values(rules)) doc(context, context);
  doc('canvas', '![Welcome screen](assets/home.png)');
  write('help/assets/home.png', 'image');
  write('Cargo.toml', '[workspace.package]\nversion = "1.9.0"\n');
  write(shell, bindings);
  write(agent, 'fn approve() {}\n');
  write(canvas, 'export const page = "home"\n');
  const base = commit('Initial handbook');
  const rows = local => impact(root, base, readRegistry(root), local);
  const missing = local => rows(local).filter(row => !row.evidence.length && !row.reason).map(row => row.id);
  return { root, git, write, doc, commit, configure, base, rows, missing };
}

test('shortcut change requires its own reference review, even with other guides updated', t => {
  const { write, doc, missing } = setup(t);
  write(shell, bindings.replace('F1', 'F2'));
  doc('canvas', 'An unrelated improvement');
  assert.deepEqual(missing(), ['shortcuts']);
  doc('shortcuts', 'Use F2');
  assert.deepEqual(missing(), []);
  write(shell, bindings.replace('F1', 'F2').replace('Downloads', 'Files'));
  assert.deepEqual(missing(), ['downloads']);
  write(shell, bindings.replace('F1', 'F2') + 'fn open_new_panel() {}\n');
  assert.deepEqual(missing(), ['shell']);
  write(shell, 'const VERSION_BADGE: bool = true;\n' + bindings.replace('F1', 'F2'));
  assert.deepEqual(missing(), ['shell']);
});

test('new untracked feature needs a mapping and an affected article', t => {
  const { write, doc, missing, configure } = setup(t);
  const newPath = 'crates/app/src/new_tool.rs';
  write(newPath, 'pub fn show() {}');
  assert.deepEqual(missing(), ['unmapped']);
  configure({ ...rules, tool: feature(newPath, 'getting-started') });
  assert.deepEqual(missing(), ['tool']);
  doc('getting-started', 'Open the new tool');
  assert.deepEqual(missing(), []);
});

test('deletions remain visible when their mapping is removed', t => {
  const { root, configure, missing } = setup(t);
  unlinkSync(join(root, agent));
  const { permissions, ...remaining } = rules;
  configure(remaining);
  assert.deepEqual(missing(), ['permissions']);
  unlinkSync(join(root, 'help/articles/agents/permissions.md'));
  assert.deepEqual(missing(), []);
});

test('a retired guide association cannot satisfy a new feature with a different guide', t => {
  const { write, doc, configure, missing } = setup(t);
  configure({
    ...rules,
    permissions: feature(agent, 'getting-started'),
    previous: feature('crates/app/src/previous.rs', 'agents/permissions')
  });
  write(agent, 'fn request_access() {}');
  doc('agents/permissions', 'Old workflow');
  assert.deepEqual(missing(), ['permissions']);
  doc('getting-started', 'New workflow');
  assert.deepEqual(missing(), []);
});

test('both sides of a staged move are checked for Help coverage', t => {
  const { git, missing } = setup(t);
  git('mv', agent, 'crates/app/src/new_name.rs');
  assert.deepEqual(missing(), ['permissions', 'unmapped']);
});

test('Canvas-only changes report referenced screenshots and respect updated images', t => {
  const { write, missing, rows } = setup(t);
  write(canvas, 'export const page = "new welcome"');
  assert.deepEqual(missing(), ['canvas']);
  assert.deepEqual(rows()[0].assets, ['help/assets/home.png']);
  write('help/assets/home.png', 'new image');
  assert.deepEqual(missing(), []);
});

test('a scoped refactoring review is accepted locally and in Git, but goes stale', t => {
  const { write, commit, missing, rows } = setup(t);
  write(agent, 'fn internal_approve() {}');
  const why = 'permissions - Renamed a private helper without changing approval behavior.';
  assert.deepEqual(missing(), ['permissions']);
  assert.deepEqual(missing([why]), []);
  assert.throws(() => missing(['canvas - Unrelated']), /No changed feature/);
  const change = commit(`Refactor\n\nHelp-reviewed: ${why}`);
  assert.deepEqual(missing(), []);
  assert.ok(rows()[0].reason.startsWith(change.slice(0, 8)));
  write(agent, 'fn grant() {}');
  assert.deepEqual(missing(), ['permissions']);
});

test('edits before the base and review examples in commit prose give no credit', t => {
  const { root, doc, commit, write } = setup(t);
  doc('agents/permissions', 'Earlier permission instructions');
  const base = commit('Publish the earlier guide');
  write(agent, 'fn grant() {}');
  commit('Adjust permission defaults\n\nHelp-reviewed: permissions - Example only.\n\nThis is prose.\n\nHelp-reviewed: incomplete');
  const rows = impact(root, base, readRegistry(root));
  assert.equal(rows.length, 1);
  assert.equal(rows[0].reason, undefined);
  assert.deepEqual(rows[0].evidence, []);
});

test('missing articles, uncovered guides and invalid context links fail validation', t => {
  const { root, write, configure } = setup(t);
  configure({ ...rules, broken: feature('site/canvas/**', 'missing') });
  assert.throws(() => readRegistry(root), /missing or unlisted/);
  configure({ ...rules, broken: { ...rules.canvas, context: 'missing' } });
  assert.throws(() => readRegistry(root), /needs a source mapping/);
  configure({ ...rules, shortcuts: { ...rules.shortcuts, browser: ['removed_binding_function'] } });
  assert.throws(() => readRegistry(root), /targets missing function/);
  configure(rules);
  write('help/features.json', JSON.stringify({ ...rules, canvas: rules.shell }));
  assert.throws(() => readRegistry(root), /Add canvas/);
});

test('shell rejects missing local media and dependencies on the network', t => {
  const { root, write } = setup(t);
  write('help/ui/index.html', '<link href="/ui/help.css"><script src="/ui/help.js"></script>');
  write('help/ui/help.css', 'div { background: url("/assets/home.png") }');
  write('help/ui/help.js', "fetch('/catalog.json')");
  assert.doesNotThrow(() => checkShell(root));
  write('help/ui/help.css', 'div { background: url("/assets/gone.png") }');
  assert.throws(() => checkShell(root), /gone\.png/);
  write('help/ui/help.css', '@import "https://example.invalid/font";');
  assert.throws(() => checkShell(root), /nonlocal/);
  write('help/ui/help.css', 'div { margin: 0 }');
  write('help/ui/help.js', 'link("missing-guide")');
  assert.throws(() => checkShell(root), /unknown Help link/);
});

test('native buttons, contextual F1, Canvas and action dispatch must match the installed handbook', t => {
  const { root, write } = setup(t);
  const native = 'crates/app/src/browser/help.rs';
  const dispatch = 'match name { "settings" => show(), _ => return, }';
  write(native, dispatch);
  write('help/actions.json', '["settings"]');
  assert.doesNotThrow(() => checkNativeRoutes(root));
  write(shell, 'app.open_help(\n  "gone", win, cx)');
  assert.throws(() => checkNativeRoutes(root), /unknown native Help destination gone/);
  write(shell, 'app.open_help("getting-started", win, cx)');
  write(native, 'pub(super) fn help_context() {\n    return "stale";\n}\n' + dispatch);
  assert.throws(() => checkNativeRoutes(root), /unknown native Help destination stale/);
  write(native, dispatch);
  write(canvas, 'window.open("https://help.ternlet.invalid/gone")');
  assert.throws(() => checkNativeRoutes(root), /unknown native Help destination gone/);
  write(canvas, 'window.open("https://help.ternlet.invalid/canvas")');
  write('help/actions.json', '["unimplemented"]');
  assert.throws(() => checkNativeRoutes(root), /action registry/);
  write('help/actions.json', '["settings","settings"]');
  assert.throws(() => checkNativeRoutes(root), /action registry/);
});

test('release audit checks previous stable tag, matching version and both release notes', t => {
  const { root, git, commit, doc, write, base } = setup(t);
  git('tag', 'v1.9.0');
  write('Cargo.toml', '[workspace.package]\nversion = "1.10.0"\n');
  assert.throws(() => checkRelease(root, base, '2.0.0'), /differs/);
  assert.throws(() => checkRelease(root, base), /heading/);
  doc('whats-new', '## 1.10.0 introduces Help');
  assert.throws(() => checkRelease(root, base), /CHANGELOG/);
  write('CHANGELOG.md', '## [1.10.0] - 2026-01-01\n');
  const candidate = commit('Prepare the release');
  git('tag', 'v1.10.0');
  assert.equal(baseCommit(root, undefined, true), base);
  assert.equal(baseCommit(root, 'v1.9.0'), base);
  assert.doesNotThrow(() => checkRelease(root, base, '1.10.0'));
  assert.throws(() => checkRelease(root, candidate), /Update/);
});
