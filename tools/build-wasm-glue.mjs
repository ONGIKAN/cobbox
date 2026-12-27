// 构建 WASM 胶水产物：cargo 编译 wasm32 cdylib → wasm-bindgen 生成 web 目标胶水 JS + bg.wasm。
// 产物输出到 packages/cobbox2/wasm/（胶水 JS 与 bg.wasm 必须同目录，该目录已在 .gitignore 忽略，不提交）。
// 用法：node tools/build-wasm-glue.mjs
import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync } from 'node:fs';
import path from 'node:path';

const root = process.cwd();
const wasmFile = path.join(root, 'target', 'wasm32-unknown-unknown', 'debug', 'cobbox_bindings_wasm.wasm');
const outDir = path.join(root, 'packages', 'cobbox2', 'wasm');
const cargoEnv = path.join(process.env.HOME, '.cargo', 'env');
const cli = path.join(process.env.HOME, '.cargo', 'bin', 'wasm-bindgen');

mkdirSync(outDir, { recursive: true });

console.log('[wasm-glue] cargo build --target wasm32-unknown-unknown -p cobbox-bindings-wasm …');
execFileSync(
  'bash',
  ['-c', `source '${cargoEnv}' && cargo build --target wasm32-unknown-unknown -p cobbox-bindings-wasm`],
  { stdio: 'inherit', cwd: root },
);

console.log('[wasm-glue] wasm-bindgen --target web --no-typescript …');
execFileSync(
  cli,
  [wasmFile, '--out-dir', outDir, '--target', 'web', '--no-typescript'],
  { stdio: 'inherit', cwd: root },
);

const files = readdirSync(outDir);
console.log(`[wasm-glue] 产物已输出到 ${path.relative(root, outDir)}：${files.join(', ')}`);
