import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, posix } from 'node:path';

const registry = 'help/features.json';
const browser = 'crates/app/src/browser.rs';
const articleFile = id => `help/articles/${id}.md`;

function git(root, ...args) {
  return execFileSync('git', args, {
    cwd: root, encoding: 'utf8', windowsHide: true, stdio: 'pipe', maxBuffer: 32 * 1024 * 1024
  });
}

function read(root, file) {
  return readFileSync(join(root, file), 'utf8');
}

// Content links are checked by the Rust packager. Check the static shell
// separately, including literals in client-side templates and local fetches.
export function checkShell(root) {
  const articles = new Set(JSON.parse(read(root, 'help/index.json')).flatMap(group => group.articles));
  const files = new Set(['/catalog.json']);
  if (existsSync(join(root, 'assets/ternlet-small.png'))) files.add('/logo.png');
  for (const dir of ['ui', 'assets']) {
    for (const path of readdirSync(join(root, 'help', dir), { recursive: true })) {
      const name = `/${dir}/${path.replaceAll('\\', '/')}`;
      if (statSync(join(root, 'help', name)).isFile()) files.add(name);
    }
  }
  if (!files.has('/ui/index.html')) throw new Error('Missing Help entry page /ui/index.html');
  for (const file of files) {
    if (!file.startsWith('/ui/')) continue;
    const text = read(root, 'help' + file);
    const links = [
      ...text.matchAll(/<a\b[^>]*?\bhref=["']\/([^"']*)["']/gi),
      ...text.matchAll(/\blink\(\s*["']([^"']*)["']/g)
    ];
    for (const [, ref] of links) {
      const article = ref.split(/[?#]/)[0];
      if (article && !article.includes('${') && !articles.has(article)) {
        throw new Error(`${file}: unknown Help link ${ref}`);
      }
    }
    const references = [
      ...text.matchAll(/<(?:img|script|link|source)\b[^>]*?\b(?:src|href)\s*=\s*["']([^"']+)["']/gi),
      ...text.matchAll(/(?:\burl\(\s*|@import\s+)["']?([^)"'\s]+)["']?/g),
      ...text.matchAll(/\bfetch\(\s*["']([^"']+)["']/g),
      ...text.matchAll(/["'](\/(?:ui|assets)\/[^"'\s]+\.\w+)["']/g)
    ];
    for (const [, ref] of references) {
      if (ref.startsWith('#') || ref.includes('${')) continue;
      const path = ref.split(/[?#]/)[0];
      if (!files.has(path)) throw new Error(`${file}: missing or nonlocal resource ${ref}`);
    }
  }
}

// Check the destinations used by native buttons, the contextual F1 functions
// and built-in Canvas. Runtime links from search come from the catalog itself.
export function checkNativeRoutes(root) {
  const ids = new Set(JSON.parse(read(root, 'help/index.json')).flatMap(group => group.articles));
  const check = (file, id) => {
    if (id && !ids.has(id.split('#')[0])) throw new Error(file + ': unknown native Help destination ' + id);
  };
  const handlers = 'crates/app/src/browser/help.rs';
  const base = 'crates/app/src/browser';
  const files = readdirSync(join(root, base), { recursive: true })
    .filter(file => file.endsWith('.rs')).map(file => base + '/' + file.replaceAll('\\', '/'));
  for (const file of [browser, ...files]) {
    const source = read(root, file);
    for (const [, id] of source.matchAll(/\.open_help\(\s*"([^"]*)"/g)) check(file, id);
    for (const [, , body] of source.matchAll(/^([ \t]*)[^\n{]*\bfn (?:help_context|settings_page|permission_guide)\([^\n]*\{([\s\S]*?)^\1\}/gm)) {
      for (const [, id] of body.matchAll(/"([^"]*)"/g)) check(file, id);
    }
  }
  const home = 'site/canvas/js/home.js';
  for (const [, id] of read(root, home).matchAll(/https:\/\/help\.ternlet\.invalid\/([^"']*)/g)) check(home, id);
  const actions = JSON.parse(read(root, 'help/actions.json'));
  const dispatch = read(root, handlers).match(/\bmatch\s+name\s*\{([\s\S]*?)_\s*=>\s*return/);
  const implemented = new Set(Array.from(dispatch?.[1].matchAll(/"([a-z0-9-]+)"\s*=>/g) ?? [], m => m[1]));
  if (!Array.isArray(actions) || !actions.length || new Set(actions).size !== actions.length
      || implemented.size !== actions.length || !actions.every(id => implemented.has(id))) {
    throw new Error('Help action registry and the native handlers in ' + handlers + ' must agree.');
  }
}

export function readRegistry(root, { validate = true } = {}) {
  const features = JSON.parse(read(root, registry));
  if (!validate) return features;
  const articles = new Set(JSON.parse(read(root, 'help/index.json')).flatMap(group => group.articles));
  const methods = new Set([...read(root, browser).matchAll(/\bfn\s+(\w+)\b/g)].map(match => match[1]));
  const strings = list => Array.isArray(list) && list.every(s => typeof s === 'string' && s.trim());
  const covered = new Set();
  for (const [id, feature] of Object.entries(features)) {
    if (!/^[a-z][a-z0-9-]*$/.test(id) || !strings(feature.articles)
        || !strings(feature.browser ?? []) || !strings(feature.paths ?? []) || !feature.articles.includes(feature.context)
        || !(feature.paths?.length || feature.browser?.length)) {
      throw new Error(`${registry}: ${id} needs a source mapping and context in its article list`);
    }
    for (const name of feature.browser ?? []) {
      if (!methods.has(name)) throw new Error(`${registry}: ${id} targets missing function ${name} in ${browser}`);
    }
    for (const article of feature.articles) {
      if (!articles.has(article) || !existsSync(join(root, articleFile(article)))) {
        throw new Error(`${registry}: ${id} refers to missing or unlisted article ${article}`);
      }
      covered.add(article);
    }
  }
  for (const article of articles) {
    if (!covered.has(article)) throw new Error(`Add ${article} to ${registry}`);
  }
  return features;
}

function previousRegistry(root, base) {
  // A deleted feature may only be present in the old registry.
  return git(root, 'ls-tree', '--name-only', base, '--', registry).trim()
    ? JSON.parse(git(root, 'show', `${base}:${registry}`)) : {};
}

export function version(root) {
  const value = read(root, 'Cargo.toml').match(/\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!value) throw new Error('Cannot read workspace.package.version');
  return value;
}

export function baseCommit(root, ref, release) {
  if (!ref && release) {
    // Limit the comparison to stable ancestors. Rebuilding an old tag must
    // neither select itself nor compare against a later release.
    const target = version(root);
    ref = git(root, 'tag', '--merged', 'HEAD', '--sort=-version:refname')
      .split('\n').find(tag => /^v\d+\.\d+\.\d+$/.test(tag)
        && tag.slice(1).localeCompare(target, 'en', { numeric: true }) < 0);
    if (!ref) throw new Error('No previous release found. Fetch tags and full history or pass --base REF.');
  }
  if (!ref) {
    const main = git(root, 'branch', '-r', '--list', 'origin/main').trim();
    ref = main ? git(root, 'merge-base', 'HEAD', 'origin/main').trim() : 'HEAD';
  }
  return git(root, 'rev-parse', '--verify', '--end-of-options', `${ref}^{commit}`).trim();
}

function changedFiles(root, base) {
  // --no-renames reports both sides, even for an unstaged move.
  const changed = git(root, 'diff', '--name-only', '-z', '--no-renames', base, '--');
  const added = git(root, 'ls-files', '--others', '--exclude-standard', '-z');
  return new Set((changed + added).split('\0').filter(Boolean));
}

function patch(root, base, file) {
  return git(root, 'diff', '--no-color', '--no-ext-diff', '-U0', base, '--', file);
}

// browser.rs contains many unrelated features. Resolve changed line ranges
// against function names on both sides, including pure deletions.
function browserFunctions(root, base) {
  const functions = new Set();
  const diff = patch(root, base, browser);
  if (!diff) return functions;
  const old = /^new file mode /m.test(diff) ? '' : git(root, 'show', `${base}:${browser}`);
  const current = existsSync(join(root, browser)) ? read(root, browser) : '';
  const ranges = [...diff.matchAll(/^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/gm)];
  for (const [slot, source] of [[1, old], [3, current]]) {
    let name = '', indent = '', i = 0;
    const lines = source.split('\n');
    for (const match of ranges) {
      const first = Number(match[slot]) - 1;
      const end = first + Number(match[slot + 1] ?? 1);
      while (i < end && i < lines.length) {
        const fn = lines[i].match(/^( {0,4})(?:pub(?:\(.*?\))? )?(?:async )?fn (\w+)/);
        if (fn) [, indent, name] = fn;
        // The empty name marks a changed declaration outside a function.
        if (i >= first && lines[i].trim()) functions.add(name);
        if (lines[i].startsWith(indent + '}')) name = '';
        ++i;
      }
    }
  }
  return functions;
}

function isProductSource(path) {
  return /^(?:crates\/[^/]+\/src\/|site\/(?:canvas|playground)\/|extensions\/|fixtures\/|help\/ui\/|installer\/.*\.iss$)/.test(path);
}

function classify(root, base, features, changes) {
  const old = previousRegistry(root, base);
  const rules = [...Object.entries(features), ...Object.entries(old)];
  const touched = new Map();
  for (const file of changes) {
    if (/(?:\/tests?\/|\/tests\.rs$|_tests\.rs$|\.md$)/.test(file)) continue;
    if (file === 'Cargo.toml' && !/^[+-]version\s*=/m.test(patch(root, base, file))) continue;
    if (file === 'extensions/edge-handoff/manifest.json' || file === 'installer/ternlet.iss') {
      const lines = patch(root, base, file).split('\n').filter(line => /^[+-](?![+-])/.test(line));
      if (lines.length && lines.every(line => /^[+-]\s*(?:"version"\s*:|#define MyAppVersion )/.test(line))) continue;
    }
    const names = file === browser ? browserFunctions(root, base) : new Set();
    const matches = rules.filter(([, feature]) => feature.browser?.some(name => names.has(name)));
    // A mapped change, e.g. a shortcut, must not hide another change in
    // the same file, such as a new control or a new, unregistered method.
    const known = new Set(matches.flatMap(([, feature]) => feature.browser));
    if (!matches.length || [...names].some(name => !known.has(name))) {
      matches.push(...rules.filter(([, feature]) => feature.paths?.some(glob => posix.matchesGlob(file, glob))));
    }
    if (!matches.length && isProductSource(file)) {
      // Ignore deletions that predate the introduction of the registry.
      if (!Object.keys(old).length && !existsSync(join(root, file))) continue;
      matches.push(['unmapped', { articles: [] }]);
    }
    for (const [id, feature] of matches) {
      if (!touched.has(id)) touched.set(id, { id, paths: new Set(), articles: new Set() });
      const entry = touched.get(id);
      entry.paths.add(file);
      // Use the current guide list. A retired association with another
      // still-live guide must not let an unrelated edit satisfy this feature.
      for (const article of (features[id] ?? feature).articles) entry.articles.add(article);
      for (const article of feature.articles) {
        if (!existsSync(join(root, articleFile(article)))) entry.articles.add(article);
      }
    }
  }
  return touched;
}

function reviews(root, base, features, touched, local) {
  const format = /^([a-z][a-z0-9-]*)\s+[-—]\s+(\S.*)$/;
  const accepted = new Map();
  for (const line of local) {
    const match = line.match(format);
    if (!match) throw new Error(`Expected "feature-id - specific reason", got ${line}`);
    if (!touched.has(match[1])) throw new Error(`No changed feature named ${match[1]}`);
    accepted.set(match[1], match[2]);
  }
  // Only actual trailers count. Quoted examples in a message body or a
  // malformed historical trailer must not waive or break unrelated changes.
  const history = git(root, 'log', '--grep=^Help-reviewed: ',
    '--format=%H%x00%(trailers:key=Help-reviewed,valueonly,unfold)%x00', `${base}..HEAD`).split('\0');
  for (let i = 0; i + 1 < history.length; i += 2) {
    const commit = history[i].trim();
    let later;
    for (const line of history[i + 1].split('\n')) {
      const match = line.match(format);
      if (!match) continue;
      const [, id, why] = match;
      if (!touched.has(id) || accepted.has(id)) continue;
      // A prior refactor explanation cannot cover newer changes to that area.
      later ??= classify(root, commit, features, changedFiles(root, commit));
      if (!later.has(id)) accepted.set(id, `${commit.slice(0, 8)} ${why}`);
    }
  }
  return accepted;
}

export function impact(root, base, features, local = []) {
  const changes = changedFiles(root, base);
  const touched = classify(root, base, features, changes);
  const reviewed = reviews(root, base, features, touched, local);
  const rows = [];
  for (const { id, paths, articles } of touched.values()) {
    const assets = new Set();
    for (const article of articles) {
      if (!existsSync(join(root, articleFile(article)))) continue;
      const text = read(root, articleFile(article));
      for (const match of text.matchAll(/!\[[^\]]*\]\((assets\/[^)]+)\)/g)) assets.add('help/' + match[1]);
    }
    const evidence = [...[...articles].map(articleFile), ...assets].filter(file => changes.has(file));
    rows.push({
      id, paths: [...paths], articles: [...articles], context: features[id]?.context,
      assets: [...assets], evidence, reason: reviewed.get(id)
    });
  }
  return rows.sort((a, b) => a.id.localeCompare(b.id));
}

export function checkRelease(root, base, requested) {
  const current = version(root);
  if (requested && requested !== current) throw new Error(`Release ${requested} differs from workspace ${current}`);
  const notes = articleFile('whats-new');
  const headings = read(root, notes).split(/\r?\n/).filter(line => line.startsWith('## '));
  if (!headings.some(line => line.match(/\d+\.\d+\.\d+/g)?.includes(current))) {
    throw new Error(`Add a ## heading for ${current} in ${notes}`);
  }
  if (!read(root, 'CHANGELOG.md').split(/\r?\n/).some(line => line.startsWith(`## [${current}]`))) {
    throw new Error(`Add ${current} to CHANGELOG.md`);
  }
  if (!changedFiles(root, base).has(notes)) throw new Error(`Update ${notes} for ${current}`);
}
