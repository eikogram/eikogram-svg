// Assembles one npm package from wasm-pack's web and nodejs outputs.
//
// Usage: node assemble.mjs [pkgDir] [outDir]
//   pkgDir  holds web/ and nodejs/ from wasm-pack (default: <repo>/pkg)
//   outDir  receives the package (default: <pkgDir>/npm)
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
const pkgDir = resolve(process.argv[2] ?? join(root, 'pkg'));
const outDir = resolve(process.argv[3] ?? join(pkgDir, 'npm'));

const skip = new Set(['package.json', '.gitignore', 'README.md', 'LICENSE', 'LICENSE.txt']);
const required = ['vectory_wasm.js', 'vectory_wasm.d.ts', 'vectory_wasm_bg.wasm'];

const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8');
const version = /^\[workspace\.package\][^[]*?^version\s*=\s*"([^"]+)"/ms.exec(cargo)?.[1];
if (!version) throw new Error('workspace version not found in Cargo.toml');

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
for (const [source, target] of [['web', 'web'], ['nodejs', 'node']]) {
  const from = join(pkgDir, source);
  for (const file of required) {
    if (!existsSync(join(from, file))) throw new Error(`missing ${join(from, file)}; run wasm-pack first`);
  }
  cpSync(from, join(outDir, target), {
    recursive: true,
    filter: path => !skip.has(path.split(/[\\/]/).pop()),
  });
}

// wasm-pack's web output is ESM; the root package is commonjs, so web/ must say so itself.
writeFileSync(join(outDir, 'web', 'package.json'), `${JSON.stringify({ type: 'module' }, null, 2)}\n`);

const manifest = JSON.parse(readFileSync(join(here, 'package.json'), 'utf8'));
manifest.version = version;
writeFileSync(join(outDir, 'package.json'), `${JSON.stringify(manifest, null, 2)}\n`);
for (const name of ['LICENSE.txt', 'README.md']) {
  if (existsSync(join(root, name))) cpSync(join(root, name), join(outDir, name));
}
console.log(`assembled vectory-wasm@${version} in ${outDir}`);
