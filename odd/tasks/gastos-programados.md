# Feature: Gastos programados con recordatorio

Spec del producto: `specs/008-gastos-programados/spec.md`.
Plan técnico: `specs/008-gastos-programados/plan.md`.
Entidad nueva de una sola vez con recordatorio; no modifica el cálculo del libre (003).

## Specs

- S1: «Hola me gustaria agregar lo de programar un gasto porque puede que la proxima quincena quiera comrpar algo o algo parecido, y seria interesante tener recordatorio o notivifacion relacionado a eso» — petición original (2026-11-21).
- S2: C1 — Gasto programado = gasto de una sola vez con fecha futura (concepto, monto, fecha); no recurrente ni apartado. [APROBADO 2026-11-21]
- S3: C2 — No reserva dinero: mientras está pendiente no resta del «Libre de la quincena» ni del «Libre real»; solo avisa. Cita: «quiero que sea como que avise, pero el dia que llegue yo pueda hacer de generar el gasto para descontar porque puede ser que lo programe pero al final no lo haga realidad por x razon». [APROBADO 2026-11-21]
- S4: C3 — Confirmar genera el gasto real con monto editable (precargado y corregible). [APROBADO 2026-11-21]
- S5: C4 — Recordatorio el día y 3 días antes, con notificación de Windows + badge. [APROBADO 2026-11-21]
- S6: C5 — Sección dentro de la pestaña Planificación. [APROBADO 2026-11-21]
- S7: C6 — Programado vencido sin confirmar queda «atrasado», visible y sin efecto en los números; se puede confirmar tarde o descartar. [DERIVADO de C2]
- S8: FR-G01/G02 — Validación (concepto no vacío, monto > 0, fecha válida) y cero efecto en libre, resumen y metas.
- S9: FR-G03 — Confirmación: exactamente un `Movement::Gasto`, estado `confirmado` con referencia al movimiento, segunda confirmación rechazada sin efectos.
- S10: FR-G04 — Notificación hoy y a 3 días, una vez por día y por gasto, integrada al chequeo periódico de 002 sin romper los recordatorios de compromisos.
- S11: FR-G05/G06/G07 — Estados visuales, badge = atrasados + hoy, descartar sin movimiento, lista ordenada por fecha con nota de que no descuenta del libre y total pendiente informativo.
- S12: FR-G08 — Migración `005_gastos_programados.sql` idempotente, `user_version = 5`, sin pérdida de datos existentes.

## Tasks

- T1 [S1-S12] Spec 008 + plan técnico con decisiones C1–C6 y contrato Tauri fijo. ✓
- T2 [S1-S12] Doc ODD, espejo en Engram y `todo` visible. ✓
- T3 [S8,S12] Dominio `models/gasto_programado.rs` (validaciones, `ESTADO`/`estado_visual`, `VENTANA_RECORDATORIO_DIAS=3`), migración 005, puerto y adaptador SQLite con `confirmar_gasto_atomico` — tests de dominio + puerto + migración.
- T4 [S9] Servicio `gastos_programados/service.rs`: alta/edición/descartar/confirmar, ensamblado de `GastosProgramadosResponse` (grupos, badge, total informativo) — tests.
- T5 [S10,S11] Comandos Tauri en `app.rs` + `AppState`, registro en `main.rs` y recordatorio (hoy + 3 días) en el loop existente sin tocar la llamada de compromisos — tests de la regla de notificación.
- T6 [S5-S7,S11] UI: sección «Gastos programados» en Planificación (lista, badge, nota informativa, modales de alta/edición/confirmación con monto editable/descarte).
- T7 [S1-S12] Regresión `cargo test --workspace` + clippy, README/ROADMAP, verificación independiente (riesgo item 3) y revisión nativa.

## Log

- L1 (2026-11-21): «Hola me gustaria agregar lo de programar un gasto porque puede que la proxima quincena quiera comrpar algo o algo parecido, y seria interesante tener recordatorio o notivifacion relacionado a eso»
- L2 (2026-11-21): Exploración del repo: Compromisos (002) ya aporta recurrencia, notificación en `main.rs` (loop 60 s) y «Registrar pago» con monto editable; Planificación (003) calcula el libre. No existe ningún concepto de gasto futuro de una sola vez (0 coincidencias de «programado/planeado»).
- L3 (2026-11-21): Decisiones del líder — no reserva (solo avisa; el gasto se genera el día con monto editable), aviso el día + 3 días antes, sección en Planificación. C1–C6 fijadas; spec 008 + plan creados (T1 ✓).
- L4 (2026-11-21): T2 ✓ — doc ODD, espejo en Engram y `todo` visibles antes del primer cambio de código.
