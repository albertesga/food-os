// Stop: si hay una implementación a medias (tareas hechas y pendientes), pide continuar una vez.
import { readInput, activeChanges, out } from './lib.mjs';
const input = await readInput();
if (input.stop_hook_active) process.exit(0); // evita bucles
const inProgress = activeChanges().filter((c) => !c.awaitingApproval && c.done > 0 && c.todo > 0);
if (inProgress.length === 0) process.exit(0);
const list = inProgress.map((c) => `${c.id} (${c.done}/${c.done + c.todo})`).join(', ');
out({ decision: 'block', reason: `Implementación a medias en ${list}. Continúa con las tareas pendientes (skill spec-driven-flow). Si estás bloqueado o necesitas al usuario, explica por qué y qué falta, y termina.` });
