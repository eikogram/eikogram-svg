// Run after the package is assembled, packed and installed (see wasm.yml):
//   node crates/vectory-wasm/npm/assemble.mjs
//   npm pack ./pkg/npm --pack-destination pkg
//   npm install --prefix pkg/consumer "$PWD"/pkg/vectory-wasm-*.tgz   (absolute: a bare pkg/x.tgz is read as a GitHub repo)
// The package is imported by name from VECTORY_CONSUMER_DIR (default pkg/consumer).
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const consumer = process.env.VECTORY_CONSUMER_DIR ?? fileURLToPath(new URL('../../../pkg/consumer', import.meta.url));
const entry = createRequire(join(consumer, 'noop.js')).resolve('vectory-wasm');
assert.ok(entry.includes(join('node_modules', 'vectory-wasm', 'node')), `node entry not selected: ${entry}`);
const installed = join(consumer, 'node_modules', 'vectory-wasm');

// Import by bare specifier, as a user would. The probe files live in the consumer
// directory so Node resolves 'vectory-wasm' through the package exports map.
const probe = (name, source) => {
  const file = join(consumer, name);
  writeFileSync(file, source);
  return import(pathToFileURL(file).href);
};
const { parse, svg_to_vim, capabilities } = await probe('probe-node.mjs', "export * from 'vectory-wasm';\n");
for (const fn of [parse, svg_to_vim, capabilities]) assert.equal(typeof fn, 'function');

// The web entry is ESM under a commonjs root package, so web/ must declare itself a module.
assert.deepEqual(JSON.parse(readFileSync(join(installed, 'web', 'package.json'), 'utf8')), { type: 'module' });
const web = await probe('probe-web.mjs', "export * from 'vectory-wasm/web'; export { default } from 'vectory-wasm/web';\n");
assert.equal(typeof web.default, 'function', 'web entry exports the init function');
assert.equal(typeof web.initSync, 'function');
assert.equal(typeof web.parse, 'function');
const fixture = name => readFileSync(new URL(`../../vectory-svg/tests/fixtures/${name}.svg`, import.meta.url), 'utf8');

const document = parse(fixture('primitives'));
try {
  const result = JSON.parse(svg_to_vim(document));
  assert.equal(result.drawing.width, 120);
  assert.equal(result.drawing.height, 90);
  assert.equal(result.drawing.shapes.length, 7);
  for (const shape of result.drawing.shapes) {
    assert.ok(Array.isArray(shape.geometry.Path));
    assert.ok(shape.geometry.Path.length > 0);
  }
  assert.deepEqual(result.drawing.shapes[6].geometry.Path, [
    { MoveTo: { x: 10, y: 10 } },
    { LineTo: { x: 20, y: 20 } },
  ]);
  assert.deepEqual(result.losses, []);
  assert.deepEqual(JSON.parse(svg_to_vim(document)), result, 'document is reusable');
} finally {
  document.free();
}

const unsupported = parse(fixture('unsupported'));
try {
  const { losses } = JSON.parse(svg_to_vim(unsupported));
  assert.ok(losses.some(loss => loss.subject === 'foreignObject' && loss.kind === 'unsupported element'));
  assert.ok(losses.every(loss => typeof loss.detail === 'string' && loss.detail.length > 0));
} finally {
  unsupported.free();
}

for (const name of ['malformed-xml', 'malformed-path', 'malformed-transform']) {
  assert.throws(() => parse(fixture(name)), Error);
}
assert.throws(() => parse('<g/>'), Error);
const missingViewport = parse(fixture('minimal'));
try {
  assert.throws(() => svg_to_vim(missingViewport), Error);
} finally {
  missingViewport.free();
}

const declarations = JSON.parse(capabilities());
assert.equal(Object.keys(declarations.svg).length, 8);
assert.deepEqual(Object.keys(declarations.svg), Object.keys(declarations.vim));
assert.equal(declarations.svg.text_semantics, 'partial');
assert.equal(declarations.vim.text_semantics, 'partial');
assert.equal(declarations.vim['color_spaces.srgb'], 'full');
assert.equal(declarations.vim['shadings.linear'], 'partial');
console.log('WASM Node smoke test passed');
