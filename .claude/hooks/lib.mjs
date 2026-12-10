// Utilidades compartidas por los hooks de FOOD OS. Solo Node estándar (sin dependencias).
import fs from 'node:fs';
import path from 'node:path';

export const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();

export async function readInput() {
  let data = '';
  for await (const chunk of process.stdin) data += chunk;
  try { return JSON.parse(data || '{}'); } catch { return {}; }
}

// Cambios OpenSpec activos (excluye archive), leyendo el sistema de ficheros (no requiere CLI).
export function activeChanges() {
  const dir = path.join(root, 'openspec', 'changes');
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true })
    .filter((d) => d.isDirectory() && d.name !== 'archive')
    .map((d) => {
      const cdir = path.join(dir, d.name);
      const tasksFile = path.join(cdir, 'tasks.md');
      let done = 0, todo = 0;
      if (fs.existsSync(tasksFile)) {
        const t = fs.readFileSync(tasksFile, 'utf8');
        done = (t.match(/^\s*- \[[xX]\]/gm) || []).length;
        todo = (t.match(/^\s*- \[ \]/gm) || []).length;
      }
      return {
        id: d.name, done, todo,
        hasTasks: fs.existsSync(tasksFile),
        awaitingApproval: fs.existsSync(path.join(cdir, '.awaiting-approval')),
      };
    });
}

export function rel(p) {
  if (!p) return '';
  const abs = path.isAbsolute(p) ? p : path.join(root, p);
  return path.relative(root, abs).split(path.sep).join('/');
}

export function out(obj) { process.stdout.write(JSON.stringify(obj)); }
