/**
 * v0.17.3 补丁断言（C31 / C32 / C34）：
 * 仓库无既有测试框架，按现有 Node .mjs 脚本风格，用一个轻量自定义 loader
 * 把对应 TS 模块转译后在 Node 内加载，注入桩替代重依赖（blockly / @cobbox/project 等）。
 *
 * 运行：node tools/verify-cobbox-patch.mjs
 * 退出码：全部断言通过为 0，任一失败为 1。
 */
import { register } from 'node:module';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const tsLib = path.join(root, 'node_modules', 'typescript', 'lib', 'typescript.js');

const loaderSource = `
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import ts from ${JSON.stringify(tsLib)};

const STUB_SOURCES = {
  '@cobbox/project': \`
    export function parseProject() {
      return {
        ok: true,
        project: {
          schemaVersion: 1,
          meta: { id: 'p1', name: '测试工程', updatedAt: '2026-01-01T00:00:00.000Z' },
          stage: { width: 960, height: 540, background: '#0d0f12' },
          assets: [],
          variables: [],
          sprites: [],
          scripts: {},
          input: { bindings: {}, buttons: [] },
        },
      };
    }
  \`,
  '@cobbox/blocks': \`
    export function compileProject() { return { scripts: {} }; }
  \`,
};

export async function resolve(specifier, context, nextResolve) {
  if (STUB_SOURCES[specifier]) return { url: 'stub:' + specifier, shortCircuit: true };
  return nextResolve(specifier, context);
}

export async function load(url, context, nextLoad) {
  if (url.startsWith('stub:')) {
    return { format: 'module', source: STUB_SOURCES[url.slice(5)], shortCircuit: true };
  }
  if (url.endsWith('.ts')) {
    const source = readFileSync(fileURLToPath(url), 'utf8');
    const js = ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
    }).outputText;
    return { format: 'module', source: js, shortCircuit: true };
  }
  return nextLoad(url, context);
}
`;

const loaderPath = path.join(root, 'tools', '.verify-patch-loader.mjs');
import { writeFileSync, rmSync } from 'node:fs';
writeFileSync(loaderPath, loaderSource, 'utf8');

register(pathToFileURL(loaderPath).href, import.meta.url);

const failures = [];
function assert(condition, message) {
  if (condition) {
    console.log(`  ✓ ${message}`);
  } else {
    failures.push(message);
    console.log(`  ✗ ${message}`);
  }
}

function loadModule(relPath) {
  return import(pathToFileURL(path.join(root, relPath)).href);
}

// ── C31：localStorage 静默安全读写 ──────────────────────────
console.log('\n[C31] safe-storage 静默安全读写');
const storage = await loadModule('apps/editor/src/safe-storage.ts');

// 正常路径：读写删行为不变
const memory = new Map();
globalThis.localStorage = {
  getItem: (key) => (memory.has(key) ? memory.get(key) : null),
  setItem: (key, value) => memory.set(key, String(value)),
  removeItem: (key) => memory.delete(key),
};
storage.safeSetItem('cobbox.theme', 'light');
assert(storage.safeGetItem('cobbox.theme') === 'light', '正常写入后可读回原值');
storage.safeRemoveItem('cobbox.theme');
assert(storage.safeGetItem('cobbox.theme') === null, '正常删除后回退 null');

// 抛错路径：读回 null，写 / 删不抛错
const throwingStorage = {
  getItem: () => { throw new Error('SecurityError: access is disabled'); },
  setItem: () => { throw new Error('QuotaExceededError'); },
  removeItem: () => { throw new Error('QuotaExceededError'); },
};
globalThis.localStorage = throwingStorage;
let threw = false;
try {
  const value = storage.safeGetItem('cobbox.theme');
  if (value !== null) throw new Error('读失败应回退 null');
  storage.safeSetItem('cobbox.theme', 'dark');
  storage.safeRemoveItem('cobbox.theme');
} catch (error) {
  threw = true;
  console.log(`    异常：${error.message}`);
}
assert(!threw, '存储抛错时读回 null、写/删静默忽略，均不向外抛错');

// ── C32：.gproj 20MB 大小上限 ──────────────────────────────
console.log('\n[C32] .gproj 导入大小上限');
const projectFile = await loadModule('apps/editor/src/project-file.ts');

const MAX = 20 * 1024 * 1024;
assert(projectFile.MAX_PROJECT_BYTES === MAX, `上限常量为 20MB（${MAX} 字节）`);

function makeFile(size, text) {
  let textCalled = false;
  return {
    size,
    text: () => {
      textCalled = true;
      return Promise.resolve(text);
    },
    get textCalled() { return textCalled; },
  };
}

// 超限：直接拒绝，不读入文本
const hugeFile = makeFile(MAX + 1, '{}');
const tooLarge = await projectFile.readProjectFile(hugeFile);
assert(!tooLarge.ok && tooLarge.error === 'project file too large', '超过 20MB 被拒并返回可读失败原因');
assert(!hugeFile.textCalled, '超限文件未调用 text() 读入内存');

// 边界：恰好等于上限不拦（走原有解析路径）
const boundaryFile = makeFile(MAX, JSON.stringify({ format: 'cobbox', version: 1, project: {}, workspaces: {} }));
const boundary = await projectFile.readProjectFile(boundaryFile);
assert(boundary.ok === true, '恰好 20MB 不被误拦，走原有解析路径');

// 非法 JSON：既有行为不变
const badFile = makeFile(12, '{not-json');
const bad = await projectFile.readProjectFile(badFile);
assert(!bad.ok && bad.error === 'file is not valid JSON', '非法 JSON 仍返回原有错误串（行为不变）');

// ── C34：导出 HTML 标题槽位转义 ────────────────────────────
console.log('\n[C34] 导出单文件 HTML 工程名转义');
const exportHtml = await loadModule('apps/editor/src/export-html.ts');

const maliciousName = '</title><script>alert(1)</script>&"quoted"\'apostrophe\'';
const escaped = exportHtml.escapeHtml(maliciousName);
assert(!escaped.includes('<') && !escaped.includes('>'), '转义结果不含裸 < / >');
assert(escaped.includes('&lt;/title&gt;'), '</title> 被转义为 &lt;/title&gt;');
assert(escaped.includes('&lt;script&gt;'), '<script> 被转义为 &lt;script&gt;');
assert(escaped.includes('&quot;') && escaped.includes('&#39;'), '" 与 \' 被转义为实体');

// 与真实模板做替换，验证标题槽位不会被打断
const template = readFileSync(path.join(root, 'tools', 'standalone', 'template.html'), 'utf8');
const html = template
  .replaceAll('__COBBOX_PROJECT__', '{"scripts":{}}')
  .replaceAll('__COBBOX_TITLE__', escaped);

// 标题槽位：恶意闭合标签不得作为原始标签出现
const titleLine = html.split('\n').find((line) => line.includes('<title>'));
assert(titleLine !== undefined && !titleLine.includes('</title><script>'), '模板标题槽位注入后无原始 <script> 标签');
const strongLine = html.split('\n').find((line) => line.includes('<strong>'));
assert(strongLine !== undefined && strongLine.includes('&lt;script&gt;'), 'strong 槽位中的工程名同样为实体串');

// 解码后与原名一致（实体反转义）
function decodeEntities(text) {
  return text
    .replaceAll('&amp;', '&')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&#39;', "'");
}
assert(decodeEntities(escaped) === maliciousName, '实体反转义后与原工程名一致');

// 清理临时 loader
rmSync(loaderPath, { force: true });

if (failures.length > 0) {
  console.log(`\n断言失败 ${failures.length} 项：`);
  for (const item of failures) console.log(`  - ${item}`);
  process.exit(1);
}
console.log('\n全部断言通过：C31 / C32 / C34');
