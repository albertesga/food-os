// PostToolUse (Edit|Write|MultiEdit): formatea el fichero editado si el formateador está disponible. Nunca bloquea.
import { readInput, root, rel } from './lib.mjs';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
const input = await readInput();
const f = (input.tool_input || {}).file_path;
if (!f || !fs.existsSync(f)) process.exit(0);
const run = (cmd, args) => spawnSync(cmd, args, { cwd: root, stdio: 'ignore', timeout: 20000 });
if (f.endsWith('.rs')) run('rustfmt', ['--edition', '2021', f]);
else if (/\.(ts|tsx|js|jsx|css|json|md)$/.test(f) && !rel(f).startsWith('openspec/')) {
  const prettier = path.join(root, 'node_modules', '.bin', 'prettier');
  if (fs.existsSync(prettier)) run(prettier, ['--write', f]);
}
process.exit(0);
