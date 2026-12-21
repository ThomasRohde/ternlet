import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { baseCommit, checkNativeRoutes, checkRelease, checkShell, impact, readRegistry, version } from './help-impact.mjs';

const root = resolve(import.meta.dirname, '..');
const usage = `node scripts/help.mjs impact [--base REF]
node scripts/help.mjs check [--base REF] [--review "feature-id - specific reason"]
node scripts/help.mjs audit [--base REF] [--version X.Y.Z]

impact reports affected guides, check enforces the review and runs tests.
audit adds release checks against the previous reachable release.
See docs/help-maintenance.md for how to record a no-impact review in Git.`;

function main() {
  const { positionals, values } = parseArgs({
    options: {
      base: { type: 'string' },
      version: { type: 'string' },
      review: { type: 'string', multiple: true },
      help: { type: 'boolean', short: 'h' }
    }, allowPositionals: true
  });
  const [command] = positionals;
  if (values.help) return console.log(usage);
  if (!['impact', 'check', 'audit'].includes(command) || positionals.length !== 1) throw new Error(usage);
  if (values.review && (command !== 'check' || process.env.CI)) {
    throw new Error('Temporary reviews are only valid for a local check. Record a Help-reviewed trailer.');
  }
  if (values.version && command !== 'audit') throw new Error('--version applies to audit only');

  const base = baseCommit(root, values.base, command === 'audit');
  console.log(`Ternlet Help ${version(root)} | ${command} against ${base.slice(0, 12)}`);
  const rows = impact(root, base, readRegistry(root, { validate: command !== 'impact' }), values.review);
  const missing = [];
  if (!rows.length) console.log('No product areas flagged.');
  for (const row of rows) {
    console.log(`\n[${row.id}] ${row.paths.join(', ')}`);
    if (row.context) console.log(`  Context: ternlet://help/${row.context}`);
    if (row.articles.length) console.log(`  Review: ${row.articles.join(', ')}`);
    if (row.assets.length) console.log(`  Images: ${row.assets.join(', ')}`);
    if (row.evidence.length) console.log(`  Updated: ${row.evidence.join(', ')}`);
    else if (row.reason) console.log(`  Reviewed: ${row.reason}`);
    else {
      console.log(row.id === 'unmapped' ? '  Add source mapping in help/features.json.' : '  Help review required.');
      missing.push(row.id);
    }
  }
  if (command === 'impact') return;
  if (missing.length) {
    throw new Error(`Update the affected guides or record a specific Help-reviewed reason for ${missing.join(', ')}. See docs/help-maintenance.md.`);
  }
  if (command === 'audit') checkRelease(root, base, values.version);
  checkShell(root);
  checkNativeRoutes(root);

  const run = (binary, args) => execFileSync(binary, args, { cwd: root, windowsHide: true, stdio: 'inherit' });
  if (process.env.CI || command === 'audit') {
    run(process.execPath, ['--test', 'tests/help/maintenance.test.mjs', 'tests/help/ask-provider.test.mjs']);
  }
  run('cargo', ['test', '-p', 'ternlet-help', '--locked']);

  console.log('Help validation passed. Verify actual steps, screenshots and terminology in Ternlet.');
  if (command === 'audit') console.log(`Verify the packaged binary with dist/ternlet.exe --verify-help ${version(root)}`);
}

try {
  main();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
