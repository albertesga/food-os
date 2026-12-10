// SessionStart: informa del estado OpenSpec al iniciar/reanudar.
import { readInput, activeChanges, out } from './lib.mjs';
await readInput();
const ch = activeChanges();
let ctx = 'FOOD OS usa flujo spec-driven automático (skill spec-driven-flow): cualquier petición de cambio de la app pasa por OpenSpec sin que el usuario invoque propose/apply.';
if (ch.length === 0) ctx += '\nCambios OpenSpec activos: ninguno.';
else {
  ctx += '\nCambios OpenSpec activos:';
  for (const c of ch) {
    ctx += `\n- ${c.id}: ${c.hasTasks ? `${c.done}/${c.done + c.todo} tareas` : 'sin tasks.md'}${c.awaitingApproval ? ' (esperando aprobación del usuario)' : ''}`;
  }
}
out({ hookSpecificOutput: { hookEventName: 'SessionStart', additionalContext: ctx } });
