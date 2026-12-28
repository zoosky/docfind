// Runs a test binary of the target wasm32-wasip1 with the WASI of Node.js.
//
// Use it as the runner of cargo:
//
//   CARGO_TARGET_WASM32_WASIP1_RUNNER="node --no-warnings scripts/wasi-test-runner.mjs" \
//     cargo test --target wasm32-wasip1 -- --test-threads 1
//
// A panic stops the binary on this target, so the tests after a failed
// test do not run.
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';

const [file, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: 'preview1', args: [file, ...args], env: {} });
const module = await WebAssembly.compile(await readFile(file));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
process.exitCode = wasi.start(instance);
