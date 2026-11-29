# Implementation Plan: Gastos programados con recordatorio

**Branch**: `experimento/ui-ux` (work-units propios) | **Date**: 2026-11-21
**Spec**: [spec.md](spec.md)
**Predecessors**: 002 (compromisos + notificaciones), 003 (planificación/libre), 005 (metas/apartados)

## Resumen

Nueva entidad de una sola vez, `GastoProgramado` (concepto, monto, fecha, estado), con
persistencia SQLite propia (migración 005), servicio + puerto + adaptador siguiendo el patrón de
002, comandos Tauri y una sección dentro de la pestaña **Planificación**. El recordatorio se
integra al loop de 60 s ya existente en `main.rs` (notifica el día y 3 días antes, deduplicado
por día). **No** se modifica el cálculo de «Libre de la quincena» / «Libre real»: el programado
pendiente no reserva dinero (C2). Confirmar crea un `Movement::Gasto` real con monto editable.

## Riesgo declarado

**Item 3 (alto)**: se toca código compartido que también usa comportamiento no pedido —
el loop de notificaciones de `main.rs` (recordatorios de compromisos, 002) y el registro de
comandos. Un error podría romper los recordatorios de compromisos o el arranque de la app.
Mitigación: la notificación de gastos programados se agrega al mismo loop **sin** alterar la
llamada existente de compromisos, con dedupe en el mismo `HashSet` bajo prefijo propio
(`gasto:`), tests del servicio de notificación por fuera de la UI, y verificación independiente
+ revisión nativa al cerrar. **No** se toca `planificacion/service.rs`: el libre queda intacto.

**Item 1 (bajo, no aplica)**: se agrega una tabla nueva con validación; no se migran ni
reescriben datos existentes.

## Decisiones técnicas

1. **Módulo espejo de 002.** `models/gasto_programado.rs` (dominio + validaciones + estado
   visual derivado) y `gastos_programados/{mod,port,service,sqlite_impl}.rs`. El puerto
   (`GastosProgramadosPort`) expone `save/update/get_by_id/list_pendientes/list_por_estado/
   confirmar/descartar/migrate`, con una operación atómica `confirmar_gasto_atomico` que en una
   sola transacción crea el movimiento y marca el programado (mismo patrón que
   `confirmar_pago_atomico` de 002).
2. **Esquema (migración 005).** Tabla `gastos_programados`:
   `id TEXT PRIMARY KEY`, `concepto TEXT NOT NULL CHECK(length(trim(concepto))>0)`,
   `monto_centavos INTEGER NOT NULL CHECK(monto_centavos>0)`,
   `fecha TEXT NOT NULL` (ISO `YYYY-MM-DD`),
   `estado TEXT NOT NULL CHECK(estado IN ('pendiente','confirmado','descartado'))`,
   `movimiento_id TEXT NULL REFERENCES movements(id) ON DELETE SET NULL`,
   `creado_en TEXT NOT NULL`, `actualizado_en TEXT NOT NULL`.
   Índice `idx_gastos_programados_estado_fecha (estado, fecha)`. `PRAGMA user_version = 5`.
   El `init_schema` del adaptador replica el DDL igual que en 002 (las migraciones no se aplican
   solas en runtime).
3. **Sin cambios en 003.** `planificacion/service.rs` no se toca. La sección lee
   `get_gastos_programados` por separado, así el libre no puede desviarse por accidente.
4. **Contrato Tauri** (nombres snake_case; argumentos camelCase como el resto de la app):

   ```
   add_gasto_programado(concepto: String, montoCentavos: i64, fecha: String) -> GastoProgramado
   update_gasto_programado(id: String, concepto: String, montoCentavos: i64, fecha: String) -> GastoProgramado
   get_gastos_programados() -> GastosProgramadosResponse
   confirmar_gasto_programado(id: String, montoCentavos: i64, fecha: String) -> ConfirmacionGastoResponse
   descartar_gasto_programado(id: String) -> ()
   ```

   ```
   GastoProgramadoVista { id, concepto, montoCentavos, fecha, estado, estadoVisual,
                          movimientoId?, creadoEn, actualizadoEn }
     estadoVisual ∈ {"atrasado","hoy","proximo","pendiente","confirmado","descartado"}
   GastosProgramadosResponse {
     pendientes: Vec<GastoProgramadoVista>,   // estado=pendiente, orden fecha ASC
     atrasados: u32, hoy: u32, proximos: u32,
     badge: u32,                              // atrasados + hoy
     totalPendienteCentavos: i64              // informativo, NO resta del libre
   }
   ConfirmacionGastoResponse { gasto: GastoProgramadoVista, movimiento: Movement }
   ```

5. **Cálculo de estado visual.** `VENTANA_RECORDATORIO_DIAS = 3`. `atrasado` si `fecha < hoy`,
   `hoy` si `fecha == hoy`, `proximo` si `0 < fecha - hoy <= 3`, `pendiente` si falta más.
   Lógica pura en el dominio, testeable sin DB ni UI.
6. **Recordatorio.** Único thread de 60 s en `main.rs`: después de la llamada existente de
   compromisos, se consultan los programados pendientes; se notifica `hoy` y `proximo con
   días == 3` con `tauri-plugin-notification`, deduplicado por `gasto:{id}:{fecha}:{hoy|
   anticipado}` en el mismo `Mutex<HashSet>` con la misma limpieza de claves viejas y el mismo
   manejo de error no fatal que 002 (nunca tumba el loop).
7. **UI (sección en Planificación).** Card en `#tab-planificacion` con: cabecera + badge,
   botón «Programar gasto», lista (concepto, monto, fecha, estado visual, acciones
   «Generar gasto» / «Editar» / «Descartar»), nota «no descuenta del libre hasta que lo
   generes». Modales nuevos siguiendo el patrón existente (`modal-overlay` + `modal-card`,
   `abrirX()/cerrarX()`), reutilizando `escapeHtml`, `$()`, formato de moneda y clases
   `.card`, `.compromiso-badge`, `.panel-note`. El modal de confirmación precarga el monto
   programado y la fecha de hoy, ambos editables.
8. **Tests.** Dominio: validaciones y estados visuales (`#[cfg(test)]`).
   Puerto/contrato: roundtrip CRUD + confirmación atómica + doble confirmación rechazada
   (`src-tauri/tests/test_gastos_programados_port.rs`). Servicio: agrupación/badge/total
   informativo y regla de notificación (`test_gastos_programados_service.rs`).
   Migración: idempotencia y `user_version = 5` (`test_migration_005.rs`).
   Regresión: `cargo test --workspace` y `cargo clippy --workspace -- -D warnings`.
9. **Orden de trabajo.** Backend (T3–T5) y UI (T6) son unidades tiles con superficies
   disjuntas: la UI se escribe contra el contrato fijo del punto 4. Cierre con regresión,
   docs (README/ROADMAP) y verificación independiente por el riesgo item 3.
