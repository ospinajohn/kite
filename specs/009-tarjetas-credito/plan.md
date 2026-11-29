# Implementation Plan: Tarjetas de crédito

**Branch**: `experimento/ui-ux` (work-units propios) | **Date**: 2026-11-21
**Spec**: [spec.md](spec.md)
**Predecessors**: 002 (pago atómico, notificaciones), 003 (libre de la quincena), 008 (patrón de recordatorio)

## Resumen

Dos entidades nuevas —`Tarjeta` y `ConsumoTarjeta`— más una derivada, el **resumen** por
(tarjeta, período `YYYY-MM`), y un registro de pagos `tarjeta_pagos` con `UNIQUE(tarjeta, período)`.
Los consumos **no** son movimientos: `movements` sigue siendo la caja y las tarjetas el crédito, así
el doble conteo es estructuralmente imposible. El único gasto real es el pago del resumen, que crea
un `Movement::Gasto` en una transacción. El resumen cerrado impago entra al cálculo del libre de 003
en la quincena de su vencimiento, y notifica a 3 días y el día.

## Riesgo declarado

- **Item 3 (alto)**: se modifica `planificacion/service.rs` (cálculo del libre, usado por el
  dashboard, la pestaña Planificación y el simulador de 006) y el loop de notificaciones de
  `main.rs` (compartido con 002 y 008). Mitigación: el resumen entra como **una línea nueva y
  aditiva** (`resumenes_tarjeta`) con su propia resta; los tests existentes de 003 (26) deben seguir
  verdes sin tocarlos, y se agregan tests que prueban que sin tarjetas el cálculo es idéntico al
  anterior. La notificación se añade al mismo loop con prefijo propio (`resumen:`) y predicado de
  saneamiento propio, testeado.
- **Item 1 (bajo, no aplica como alto)**: tablas nuevas con validación; no se migran ni reescriben
  datos existentes. La migración 006 es idempotente y se prueba sobre una base 005 real.

## Decisiones técnicas

1. **Módulos espejo de 002/008**: `models/tarjeta.rs` (dominio, cálculos de período/vencimiento y
   derivados, todo puro y testeable con `hoy` inyectado) y
   `tarjetas/{mod,port,service,sqlite_impl}.rs`. Se registra en `lib.rs` y `AppState`.
2. **Esquema (migración 006, `user_version = 6`, idempotente)**:

   ```sql
   CREATE TABLE IF NOT EXISTS tarjetas (
     id TEXT PRIMARY KEY,
     nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
     dia_corte INTEGER NOT NULL CHECK(dia_corte BETWEEN 1 AND 28),
     dia_vencimiento INTEGER NOT NULL CHECK(dia_vencimiento BETWEEN 1 AND 28),
     cupo_centavos INTEGER CHECK(cupo_centavos IS NULL OR cupo_centavos > 0),
     cargo_fijo_mensual_centavos INTEGER NOT NULL DEFAULT 0 CHECK(cargo_fijo_mensual_centavos >= 0),
     activa INTEGER NOT NULL DEFAULT 1,
     creado_en TEXT NOT NULL,
     actualizado_en TEXT NOT NULL
   );
   CREATE TABLE IF NOT EXISTS tarjeta_consumos (
     id TEXT PRIMARY KEY,
     tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
     concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
     monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
     fecha TEXT NOT NULL,
     cuotas INTEGER NOT NULL CHECK(cuotas >= 1),
     cuota_centavos INTEGER NOT NULL CHECK(cuota_centavos > 0),
     creado_en TEXT NOT NULL,
     actualizado_en TEXT NOT NULL
   );
   CREATE INDEX IF NOT EXISTS idx_consumos_tarjeta ON tarjeta_consumos(tarjeta_id, fecha);
   CREATE TABLE IF NOT EXISTS tarjeta_pagos (
     id TEXT PRIMARY KEY,
     tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
     periodo TEXT NOT NULL,
     total_resumen_centavos INTEGER NOT NULL CHECK(total_resumen_centavos >= 0),
     monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
     saldo_impago_centavos INTEGER NOT NULL DEFAULT 0 CHECK(saldo_impago_centavos >= 0),
     fecha TEXT NOT NULL,
     movimiento_id TEXT NOT NULL REFERENCES movements(id),
     creado_en TEXT NOT NULL,
     UNIQUE(tarjeta_id, periodo)
   );
   PRAGMA user_version = 6;
   ```
3. **Reglas de fecha (puras, en el dominio).**
   - `periodo_de_consumo(fecha, dia_corte) -> "YYYY-MM"`: `fecha.day() <= dia_corte` → mes de la
     fecha; si no, mes siguiente.
   - `periodo_de_cuota(periodo_inicial, n) -> "YYYY-MM"`: suma `n-1` meses.
   - `fecha_corte(periodo, dia_corte)`, `fecha_vencimiento(periodo, dia_corte, dia_vencimiento)`:
     el **primer** `dia_vencimiento` estrictamente posterior al corte (si es ≤ corte, cae en el mes
     siguiente), con clamp de fin de mes solo donde ya lo hace 002.
4. **Resumen derivado** (`service.rs`, sin tabla): por (tarjeta, período) junta las cuotas cuyo
   período coincide, el `cargo_fijo_mensual` y el `saldo_impago` del período anterior si existe pago
   parcial; calcula `total`, `interes_incluido` (Σ `cuota − capital_imputado` de las cuotas del
   resumen, con imputación lineal del capital: `monto / cuotas` redondeado y ajuste en la última),
   `interes_pendiente` (Σ cuotas futuras − capital pendiente), `meses_restantes`, estado
   (`abierto` / `cerrado` / `vencido` / `pagado`) y días para vencer. **Nunca** afirma coincidir con
   el extracto del banco.
5. **Pago atómico** (`pagar_resumen_atomico`): una `Transaction` que valida (resumen existe, cerrado
   o vencido, sin pago previo, `0 < monto <= total`), inserta el `Movement::Gasto`, inserta
   `tarjeta_pagos` con `saldo_impago = total − monto`, y devuelve el resumen recalculado. Un segundo
   pago viola el `UNIQUE` y se rechaza sin efectos. Mismo patrón que `confirmar_pago_atomico` (002).
6. **Integración con 003 (aditiva).** `plan_de_estado` recibe el puerto de tarjetas y añade a
   `PlanQuincena` una lista `resumenes_tarjeta` con los resúmenes **cerrados impagos** cuyo
   vencimiento cae en el rango (o antes del rango → atrasados, misma regla que compromisos). `libre_quincena`
   resta esos vencimientos del rango y `libre_real` resta los atrasados. Sin tarjetas configuradas el
   resultado es **idéntico** al actual (test de regresión explícito).
7. **Recordatorio.** En el loop de 60 s, después de compromisos y gastos programados: resúmenes
   cerrados impagos que vencen hoy (`Kite · Resumen de tarjeta vence hoy`) o en exactamente 3 días
   (`Kite · Resumen de tarjeta vence en 3 días`), cuerpo `«{tarjeta} · {periodo}» — {monto}`.
   Dedupe `resumen:{tarjeta_id}:{periodo}:{hoy|anticipado}` en el mismo `HashSet`; el saneamiento
   acepta también ese prefijo (función `clave_resumen_vigente` en `tarjetas`, testeada).
8. **Contrato Tauri** (snake_case + `rename_all = "camelCase"` en todas las respuestas):

   ```
   add_tarjeta(nombre, diaCorte, diaVencimiento, cupoCentavos?, cargoFijoMensualCentavos?) -> TarjetaVista
   update_tarjeta(id, nombre, diaCorte, diaVencimiento, cupoCentavos?, cargoFijoMensualCentavos?) -> TarjetaVista
   get_tarjetas() -> { tarjetas: [TarjetaVista] }
   get_resumenes_tarjeta(tarjetaId) -> { resumenes: [ResumenVista], consumos: [ConsumoTarjetaVista] }
   add_consumo_tarjeta(tarjetaId, concepto, montoCentavos, fecha, cuotas, cuotaCentavos) -> ConsumoTarjetaVista
   delete_consumo_tarjeta(id) -> ()
   pagar_resumen_tarjeta(tarjetaId, periodo, montoCentavos, fecha) -> { pago, movimiento, resumen }
   ```

   ```
   TarjetaVista {
     id, nombre, diaCorte, diaVencimiento, cupoCentavos?, cargoFijoMensualCentavos, activa,
     cupoUsadoCentavos, cupoDisponibleCentavos?, resumenAbiertoTotalCentavos,
     resumenCerradoImpagoCentavos, badge, proximoCorte, proximoVencimiento
   }
   ResumenVista {
     tarjetaId, periodo, fechaCorte, fechaVencimiento,
     estado: "abierto"|"cerrado"|"vencido"|"pagado",
     totalCentavos, cuotas: [{ consumoId, concepto, cuotaNumero, cuotasTotales, cuotaCentavos }],
     cargoFijoCentavos, saldoAnteriorCentavos, interesIncluidoCentavos,
     interesPendienteCentavos, mesesRestantes, diasParaVencer, pagadoCentavos?, fechaPago?
   }
   ConsumoTarjetaVista {
     id, tarjetaId, concepto, montoCentavos, fecha, cuotas, cuotaCentavos,
     interesTotalCentavos, periodoInicial, cuotasPagadas, cuotasRestantes
   }
   ```
9. **UI: pestaña propia «Tarjetas»** en la isla de navegación, con el sistema visual existente
   (`.card`, `.compromiso-badge`, `.panel-note`, modales `modal-overlay`/`modal-card`, `escapeHtml`,
   `formatMoney`, `toast`, `confirmarAccion`). Contenido: lista de tarjetas con cupo (barra usada /
   disponible, badge de resúmenes impagos), detalle con resumen abierto y anteriores, alta/edición de
   tarjeta, alta de consumo (monto, cuotas, valor de cuota, con vista previa del interés derivado) y
   pago del resumen: **botón principal «Pagar total»**, secundario «Pagar otro monto» que abre el
   costo visible antes de confirmar (C3). En Planificación, los resúmenes cerrados impagos aparecen
   como línea propia en el desglose del libre.
10. **Tests.** Dominio: período/vencimiento/derivados e interés (≥ 10). Puerto: CRUD, pago atómico,
    doble pago rechazado, pago parcial arrastra saldo, borrar consumo con cuotas pagadas rechazado,
    cupo (≥ 6). Servicio: resúmenes por período, estados, líneas, saldo anterior, predicho de
    recordatorio (≥ 8). Planificación: resumen resta en la quincena de su vencimiento, atrasado va a
    `libre_real`, y **regresión: sin tarjetas el plan es idéntico** (≥ 4). Migración: idempotencia y
    `user_version = 6` sobre base 005 (≥ 3). Regresión global `cargo test --workspace` +
    `cargo clippy --workspace -- -D warnings`.
11. **Orden**: backend (T3–T5) y UI (T6) en paralelo con superficies disjuntas contra el contrato
    fijo del punto 8; la UI no toca Rust y el backend no toca `dist/index.html`.
