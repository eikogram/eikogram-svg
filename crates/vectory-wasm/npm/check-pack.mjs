// Checks `npm pack --dry-run --json` output lists the web, node and types files.
// Usage: node check-pack.mjs <pack.json>
import { readFileSync } from 'node:fs';

const [report] = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const files = report.files.map(file => file.path);
const wanted = ['package.json', 'web/package.json'];
for (const dir of ['web', 'node']) {
  wanted.push(`${dir}/vectory_wasm.js`, `${dir}/vectory_wasm.d.ts`, `${dir}/vectory_wasm_bg.wasm`);
}
const missing = wanted.filter(path => !files.includes(path));
console.log(files.join('\n'));
if (missing.length > 0) {
  console.error(`missing from package: ${missing.join(', ')}`);
  process.exit(1);
}
