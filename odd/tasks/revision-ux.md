# revision-ux — corregir los hallazgos de la revisión unslop-anything
Objetivo: arreglar los errores encontrados en la revisión de toda la app (código, sin correr la app).
Rama: `fix/revision-ux` (desde `feat/categorias-ampliadas`). Entrega: ask-on-risk. Tests: `cargo test` (backend); frontend sin runner → verificación en navegador con mock de `__TAURI__` + `node --check`.

## Specs

Alcance: la lista consolidada de la revisión que se le mostró al usuario (L2). Excluido: punto 9 ("Tienes hoy" no arrastra saldo, decisión de producto) y los restos de "look generado" (cambio visual: según la regla del usuario, requiere opciones en canvas antes).

- S1 — `showToast` no existe y se llama en 10 lugares: cada llamada debe mostrar su aviso con `toast` y seguir con lo que viene después (refrescar lista, `renderDashboard`, `switchTab('inicio')` tras "Empezar de cero").
- S2 — "un segundo clic registra el ingreso dos veces": `confirmar_ingreso_recurrente` debe rechazar un período ya confirmado sin guardar otro movimiento.
- S3 — "Ningún botón de guardar se desactiva mientras espera la respuesta": todo submit/pago que llama al backend queda desactivado hasta que responde.
- S4 — "Cuando una carga falla, la pantalla muestra $0 o 'al día'": Pagos, anillo de metas, Resumen, Para hoy, Planificación e Inicio muestran un estado de error (no $0 ni "al día") cuando su carga falla; el anillo de metas no arranca en 45% violeta.
- S5 — "La tasa de ahorro baja cuando ahorras": Análisis no cuenta los apartados a metas como gastos.
- S6 — "Gasto diario promedio sale mal con el filtro 'Todo'".
- S7 — "Si la app no reconoce el concepto, pone Alimentación en vez de Otro".
- S8 — "'Aparta $X por quincena' en metas es una estimación gruesa": calcular con las quincenas reales (día de corte).
- S9 — Mensajes con datos crudos: errores de pago de tarjeta en pesos (no "centavos"), períodos con nombre legible (no "2026-12-Q1"), Registro rápido sin "interpretar con IA" / "Kite AI Engine".
- S10 — "Los movimientos no se pueden abrir con teclado": filas abribles con teclado.
- S11 — Modales: el lector de pantalla los ve abiertos (aria-hidden), el foco entra, queda dentro (Tab), vuelve al cerrar, y Escape cierra todos.
- S12 — "El diálogo de confirmar borrado pone el foco en 'Aceptar'": foco en Cancelar.
- S13 — "Los avisos (toast) no llegan al lector de pantalla y desaparecen en 2,2 segundos".
- S14 — Menores: voseo → tú en onboarding y Ajustes; quitar el código muerto de Inicio y sus 2 llamadas extra antes de "¿Te alcanza?".

## Tasks

| ID | Specs | Ruta | Estado | Commit |
|---|---|---|---|---|
| T0 | — | inline | hecho (rediseño Planificación B, pendiente de antes) | 8f5a4a9 |
| T1 | S1, S13 | inline | hecho (navegador: reset y nombre con error, sin ReferenceError) | 657f113 |
| T2 | S2 | inline | hecho (RED: no compila; GREEN: test_ingreso_recurrente 4/4) | b3cef87 |
| T3 | S3 | inline | hecho (navegador: 3 envíos → 1 register_expense; 3 clics → 1) | 7bb085a |
| T4 | S4 (+ código muerto de S14) | inline | hecho (navegador: 5 cargas fallando → errores con Reintentar; reintento OK) | 9e2dc7c |
| T5 | S5, S6 | inline | hecho (navegador: tasa 19% en vez de 14%; promedio Todo = 50 días) | 2058cf8 |
| T6 | S7, S9 | inline | hecho (RED/GREEN test_tarjetas_port; navegador: Otro, períodos legibles) | 04ae7de |
| T7 | S8 | inline | hecho (node: hoy 20 dic → 30 jun = 13 quincenas reales, antes 12; fecha pasada → aviso) | e058635 |
| T8 | S10, S11, S12 | inline | hecho (navegador con teclas reales: foco entra, Tab y Shift+Tab dan la vuelta, Escape cierra solo el de arriba, foco vuelve; Enter/Espacio abren la fila; confirmar → Cancelar) | b0c1260 |
| T9 | S14 | inline | hecho (12 frases: onboarding, Ajustes, Pagos, tarjetas; backend sin voseo) | 97b246c |

Ruta: todo inline. Un solo archivo de frontend compartido por todas las tareas (no hay unidades con superficies disjuntas → sin trigger de writer paralelo).

## Log

- L1 (2026-12-20) usuario: "si me gustaria corregirlos todo en una nueva rama por favor"
- L2 (2026-12-20) contexto: el usuario pidió "por todo por favor por si depronto hay algunos erroes"; dos revisores (código, sin correr la app) auditaron Inicio/Movimientos y Pagos/Metas/Ajustes/onboarding/simulador con la skill unslop-anything. Verificado por el padre: `showToast` sin definir (10 llamadas) y `confirmar_ingreso_recurrente` (src-tauri/src/app.rs:944) sin chequeo de período ya confirmado.
- L3 (2026-12-20) T0: el rediseño de Planificación (opción B) estaba sin commit en `feat/categorias-ampliadas`; se commiteó como primer commit de esta rama para separar los arreglos.
- L4 (2026-12-20) T8: el foco inicial fallaba porque el modal sigue en visibility: hidden al empezar la transición; se reintenta por cuadros. El foco inicial salta botones .btn-danger (el detalle caía en «Eliminar»).
- L5 (2026-12-20) cierre: `cargo test --no-fail-fast` → 42 binarios, 373 pasan, 1 falla: `v8_real_sube_a_9_sin_tocar_nada_mas` (test_migration_009_probes.rs:323), ya fallaba antes de esta rama. Sin probar en la app real (solo navegador con mock). Pendiente del usuario: push/PR; punto 9 y "look generado" siguen fuera de alcance.
