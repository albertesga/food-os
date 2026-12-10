import { z } from 'zod';

// Validación inmediata en la UI (en SI). La validación autoritativa está en Rust.
export const profileSchema = z.object({
  nickname: z.string().trim().min(1, 'Escribe un nombre o apodo.').max(40),
  ageYears: z.number({ error: 'Indica tu edad.' }).int().min(18, 'FOOD OS está pensado para adultos. Si eres menor de edad, consulta a un profesional sanitario.').max(100, 'Debe estar entre 18 y 100 años.'),
  heightCm: z.number({ error: 'Indica tu altura.' }).min(120, 'Altura fuera de rango.').max(230, 'Altura fuera de rango.'),
  weightKg: z.number({ error: 'Indica tu peso.' }).min(30, 'Peso fuera de rango.').max(300, 'Peso fuera de rango.'),
  targetWeightKg: z.number().min(30, 'Peso fuera de rango.').max(300, 'Peso fuera de rango.').nullable(),
  waistCm: z.number().min(40, 'Cintura fuera de rango.').max(200, 'Cintura fuera de rango.').nullable(),
});
