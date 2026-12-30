// Vite substitutes the number for browser code. Playwright and release scripts run directly in Node.
function fromTree() {
  const fs = process.getBuiltinModule('node:fs');
  const dir = new URL(/* @vite-ignore */ '../crates/core/rules-changes/', import.meta.url);
  const base = Number(fs.readFileSync(new URL('BASE', dir), 'utf8'));
  let count = 0;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (!entry.isFile()) throw new Error(`Not a regular rules file: ${entry.name}`);
    if (entry.name === 'BASE') continue;
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*\.md$/.test(entry.name)) throw new Error(`Invalid rules entry: ${entry.name}`);
    count++;
  }
  if (!Number.isSafeInteger(base) || base < 1 || base + count > 0xffffffff) throw new Error('Invalid rules version');
  return base + count;
}

export const rulesVersion = typeof __RULES_VERSION__ === 'number' ? __RULES_VERSION__ : fromTree();
