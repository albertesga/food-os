// PreToolUse (Edit|Write|MultiEdit|NotebookEdit): protege el flujo spec-driven y ficheros sensibles.
import { readInput, activeChanges, rel, out, root } from './lib.mjs';
import fs from 'node:fs';
import path from 'node:path';
const input = await readInput();
const ti = input.tool_input || {};
const file = rel(ti.file_path || ti.notebook_path || '');
const deny = (reason) => { out({ hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: reason } }); process.exit(0); };

if (!file || file.startsWith('..')) process.exit(0);

// Secretos y claves
if (/(^|\/)\.env(\.|$)/.test(file) || /\.(key|pem|p12)$/.test(file)) deny(`FOOD OS: ${file} es un fichero de secretos; no se edita desde Claude.`);

// Specs vivas y archivo: solo vía archive/sync
const syncing = () => {
  const sub = file.slice('openspec/specs/'.length);
  return activeChanges().some((c) => fs.existsSync(path.join(root, 'openspec', 'changes', c.id, 'specs', sub)));
};
if (file.startsWith('openspec/specs/') && !syncing()) deny('FOOD OS: openspec/specs/ no se edita a mano; solo se sincroniza desde un delta existente en un cambio activo (openspec-sync-specs / openspec-archive-change). Escribe primero el delta en openspec/changes/<id>/specs/.');
if (file.startsWith('openspec/changes/archive/')) deny('FOOD OS: los cambios archivados son inmutables.');

// Código de la app: requiere un cambio OpenSpec activo y no pendiente de aprobación
const appCode = /^(src\/|src-tauri\/(src|capabilities|migrations)\/|src-tauri\/tauri\.conf\.json$|src-tauri\/Cargo\.toml$|package\.json$|index\.html$|vite\.config\.)/;
if (appCode.test(file)) {
  const ch = activeChanges();
  if (ch.length === 0) deny(`FOOD OS: no hay ningún cambio OpenSpec activo. Antes de editar ${file}, sigue la skill spec-driven-flow: crea el cambio (openspec-propose), y luego implementa.`);
  if (ch.every((c) => c.awaitingApproval)) deny(`FOOD OS: el cambio ${ch.map((c) => c.id).join(', ')} espera aprobación del usuario (.awaiting-approval). Pide el OK antes de tocar código.`);
}
process.exit(0);
