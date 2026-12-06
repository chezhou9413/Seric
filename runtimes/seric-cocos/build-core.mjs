//将同一份已发行的求解器转换成 Creator 可直接导入的独立 ES 模块。
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const root = path.dirname(fileURLToPath(import.meta.url));
const temp = mkdtempSync(path.join(tmpdir(), 'seric-cocos-'));
const core = path.join(temp, 'core.mjs');
try {
  execFileSync(process.execPath, [path.join(root, 'node_modules/binaryen/bin/wasm2js'),
    path.join(root, '../seric-web/seric_ffi.wasm'), '-O2', '--all-features', '-o', core], { stdio: 'inherit' });
  await build({
    stdin: { resolveDir: root, contents:
      "import { SericPose, SericWebPlayer } from '../seric-web/src/player.js';\n" +
      "import * as api from " + JSON.stringify(core) + ";\n" +
      "export function openSericSkeleton(bytes) { return new SericPose(bytes, api); }\n" +
      "export function openSericPreview(bytes) { return new SericWebPlayer(bytes, api); }" },
    bundle: true, format: 'esm', target: 'es2020', platform: 'neutral', minify: true,
    banner: { js: '//由 Seric 骨架核心生成，使用 build-core.mjs 重新构建。' },
    outfile: path.join(root, 'assets/seric/seric-runtime.mjs'),
  });
} finally {
  rmSync(temp, { recursive: true, force: true });
}
