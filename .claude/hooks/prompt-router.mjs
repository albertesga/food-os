// UserPromptSubmit: si el mensaje parece pedir un cambio en la app, recuerda el flujo spec-driven.
import { readInput, activeChanges, out } from './lib.mjs';
const input = await readInput();
const p = String(input.prompt || '').toLowerCase();
if (p.startsWith('/')) process.exit(0); // comandos explícitos: no tocar
const change = /\b(añad|anad|agreg|crea|implement|constru|desarroll|cambi|modific|arregl|corrig|fix|elimin|quit|borra|refactoriz|migr|integr|quiero que|haz que|pon |mete |add|build|implement|change|remove|refactor)/;
const question = /^(qué|que|cómo|como|por qué|porque|cuál|cual|explica|what|how|why)(\s|\?|$)/;
if (!change.test(p) || question.test(p.trim())) process.exit(0);
const ch = activeChanges();
const active = ch.length ? ` Cambios activos: ${ch.map((c) => c.id).join(', ')}.` : '';
out({ hookSpecificOutput: { hookEventName: 'UserPromptSubmit', additionalContext:
  `Este mensaje puede ser una petición de cambio de la app. Si lo es, la skill spec-driven-flow aplica de forma automática (proponer → implementar → verificar → archivar, con la política de pausa de CLAUDE.md).${active}` } });
