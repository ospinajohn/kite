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
- T3 [S8,S12] Dominio `models/gasto_programado.rs` (validaciones, `ESTADO`/`estado_visual`, `VENTANA_RECORDATORIO_DIAS=3`), migración 005, puerto y adaptador SQLite con `confirmar_gasto_atomico` — tests de dominio + puerto + migración. ✓ `cargo test --workspace` verde (9 dominio, 5 puerto, 4 migración)
- T4 [S9] Servicio `gastos_programados/service.rs`: alta/edición/descartar/confirmar, ensamblado de `GastosProgramadosResponse` (grupos, badge, total informativo) — tests. ✓ 7 tests en `test_gastos_programados_service.rs`
- T5 [S10,S11] Comandos Tauri en `app.rs` + `AppState`, registro en `main.rs` y recordatorio (hoy + 3 días) en el loop existente sin tocar la llamada de compromisos — tests de la regla de notificación. ✓ 5 comandos registrados; llamada de compromisos movida verbatim
- T6 [S5-S7,S11] UI: sección «Gastos programados» en Planificación (lista, badge, nota informativa, modales de alta/edición/confirmación con monto editable/descarte). ✓ `node --check` sobre el `<script>` extraído: OK; 0 ids duplicados
- T7 [S1-S12] Regresión `cargo test --workspace` + clippy, README/ROADMAP, verificación independiente (riesgo item 3) y revisión nativa. ✓ `cargo test --workspace`: 214 passed, 0 failed; `cargo clippy --workspace -- -D warnings`: verde (nota future-incompat preexistente de `proc-macro-error2`)

## Log

- L1 (2026-11-21): «Hola me gustaria agregar lo de programar un gasto porque puede que la proxima quincena quiera comrpar algo o algo parecido, y seria interesante tener recordatorio o notivifacion relacionado a eso»
- L2 (2026-11-21): Exploración del repo: Compromisos (002) ya aporta recurrencia, notificación en `main.rs` (loop 60 s) y «Registrar pago» con monto editable; Planificación (003) calcula el libre. No existe ningún concepto de gasto futuro de una sola vez (0 coincidencias de «programado/planeado»).
- L3 (2026-11-21): Decisiones del líder — no reserva (solo avisa; el gasto se genera el día con monto editable), aviso el día + 3 días antes, sección en Planificación. C1–C6 fijadas; spec 008 + plan creados (T1 ✓).
- L4 (2026-11-21): T2 ✓ — doc ODD, espejo en Engram y `todo` visibles antes del primer cambio de código.
- L5 (2026-11-21): T3–T5 ✓ — backend completo: `models/gasto_programado.rs` (+9 tests de dominio), `gastos_programados/{mod,port,service,sqlite_impl}.rs`, `migrations/005_gastos_programados.sql` (`user_version=5`), 5 comandos Tauri y recordatorio en el loop de 60 s (compromisos intacto). 16 tests de integración nuevos. `cargo test --workspace` 214 passed / 0 failed; clippy `-D warnings` verde.
- L6 (2026-11-21): T6 ✓ — sección «Gastos programados» en Planificación (`#card-gastos-programados`, líneas 5866-5892), modales en 6684-6779, lógica JS 9040-9275 y hook de refresco en `cargarPlanificacion` (8983). Verificación estructural: `node --check` OK, sin ids duplicados.
- L7 (2026-11-21): Slice cerrado en 4 commits: `8599aba` docs(008) spec/plan/ODD, `9cea795` backend, `282e498` recordatorio en el loop compartido, `0dd2e37` UI. Nota: `0dd2e37` arrastra el modal genérico `confirmarAccion` que ya estaba sin commitear en `index.html` de una sesión previa (el nuevo código lo usa para descartar). Riesgo declarado item 3 (main.rs compartido) → verificación independiente + revisión nativa.
- L8 (2026-11-21): Verificación independiente (`gentle-ai-verify`) sin blockers; un advisory: el retorno de `add_/update_gasto_programado` salía en snake_case. Corregido en `520bfdd` con `rename_all = "camelCase"` en `GastoProgramado` (+ test de serialización) y extracción de la regla de saneamiento del loop a `clave_notificada_vigente(k, hoy)` con test de regresión que cubre el riesgo item 3 (transición de día y que la clave anticipada no reprima el aviso del día).
- L9 (2026-11-21): Revisión nativa (`gentle_review`) — assess `risk: high` con escalada item 3 y `reviewDue: true`; lineage `review-910ee504910f53b5` (target `sha256:249f3d5d…`, 2.670 líneas en 19 archivos). La corrida del reviewer de 4 lentes excedió el límite del relay: 1.034.734 ms vs 1.034.681 ms con prompt materializado de 156.914 bytes (`opencode-go/mimo-v2.6-flash`). La lineage quedó viva en estado `reviewing` con los 4 slots reofrecidos y `automatic_retry: false`. **Decisión del líder: dejar el slice sin revisión nativa por ahora** (no se desactiva RDD). Queda pendiente la validación manual con `cargo tauri dev`.

## Slice y límites de revisión (2026-11-21)

- `8599aba` docs(008) spec 008 + plan + doc ODD (~200 líneas).
- `9cea795` feat(008) dominio, migración 005, puerto, SQLite con `confirmar_gasto_atomico`, servicio y 5 comandos Tauri — 19 archivos nuevos / ~1.100 líneas + 16 tests de integración. Es el slice más grande del pedido: si se publica, conviene partirlo en «persistencia» y «aplicación + comandos».
- `282e498` feat(008) recordatorio en el loop compartido de `main.rs` (~80 líneas) — el único punto de riesgo item 3, aislado en su propio commit.
- `0dd2e37` feat(008) UI en `dist/index.html` (~377 líneas netas + el refactor `confirmarAccion` previo, sin commitear).
- `3eb2f8d` docs(008) README + ROADMAP + cierre ODD; `520bfdd` fix(008) camelCase + saneamiento con test.
- La rama `experimento/ui-ux` acumula ~23.000 líneas sobre `origin/master` en 45 commits: este slice es solo el tramo `e419f77..520bfdd`.
