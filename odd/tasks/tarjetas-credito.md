# Feature: Tarjetas de crédito

Spec del producto: `specs/009-tarjetas-credito/spec.md`.
Plan técnico: `specs/009-tarjetas-credito/plan.md`.
Tarjetas con resumen mensual, cuotas y pago; el consumo no resta, resta el pago del resumen.

## Specs

- S1: «me gustaria agregar lo de la tarjeta de credito, que propones para esta opcion» — petición original (2026-11-21).
- S2: C1 — «Al pagar el resumen»: el consumo con tarjeta no afecta el libre de la quincena; el resumen cerrado impago resta en la quincena de su vencimiento. [APROBADO 2026-11-21]
- S3: C2 — Cuotas desde la primera versión: una compra en N cuotas produce N cuotas, una por resumen mensual. [APROBADO 2026-11-21]
- S4: C3 — Pago total por defecto; pagar menos es opción secundaria con costo visible (interés y cargos ya incluidos, interés pendiente, meses restantes, saldo que arrastra). [APROBADO 2026-11-21]
- S5: C4 — «Varias tarjetas + cupo»: cada tarjeta con corte, vencimiento y cupo propios; se muestra cupo usado y disponible. [APROBADO 2026-11-21]
- S6: C5 — La cuota la carga el usuario (valor del banco); la app deriva el interés (`cuota × N − monto`). Sin TEA ni sistema francés. [APROBADO 2026-11-21]
- S7: C6 — No se modela «pago mínimo» porcentual ni revolving ni mora: en Colombia el mínimo es la suma de las cuotas diferidas + cargos, que en este modelo coincide con el total. [APROBADO con evidencia]
- S8: C7 — Pestaña propia «Tarjetas» + línea propia en el desglose del libre en Planificación. [APROBADO 2026-11-21]
- S9: FR-T01/T02/T03 — Validación de tarjeta y consumos; período por día de corte; vencimiento como el primer día de vencimiento posterior al corte.
- S10: FR-T04 — Derivados del consumo: interés total, período de cada cuota, meses restantes; N = 1 sin interés.
- S11: FR-T05 — Resumen derivado por (tarjeta, período): líneas, cargo fijo, saldo anterior, total, estados abierto/cerrado/vencido/pagado, días para vencer.
- S12: FR-T06/T07 — Pago atómico e idempotente que crea el único gasto de caja; los consumos no son movimientos (sin doble conteo por diseño).
- S13: FR-T08/T09 — El resumen cerrado impago resta del libre en la quincena de su vencimiento sin alterar el cálculo vigente (regresión de 003 exigida); notificación a 3 días y el día sin romper 002 ni 008.
- S14: FR-T10/T11 — Cupo usado/disponible opcional; migración `006_tarjetas.sql` idempotente, `user_version = 6`, sin pérdida de datos.

## Tasks

- T1 [S1-S14] Spec 009 + plan técnico con decisiones C1–C7, contrato Tauri fijo y evidencia de la investigación. ✓
- T2 [S1-S14] Doc ODD, espejo en Engram y `todo` visible. ✓
- T3 [S9,S10,S11,S12,S14] Dominio `models/tarjeta.rs` (fechas de período/vencimiento, derivados, interés, cupo), migración 006, puerto y adaptador SQLite con `pagar_resumen_atomico` — tests de dominio, puerto y migración. ✓ 13 dominio + 7 puerto + 4 migración
- T4 [S9-S12,S14] Servicio `tarjetas/service.rs`: vistas de tarjeta y resumen, agrupación por período, estados, saldo anterior, cupo y contrato camelCase — tests. ✓ 9 tests
- T5 [S12,S14] Comandos Tauri + `AppState` + registro del handler. ✓ 7 comandos
- T6 [S2,S4,S8,S13] Integración: `planificacion/service.rs` resta los resúmenes cerrados impagos en la quincena de su vencimiento (regresión de 003) y recordatorio en el loop de `main.rs` con prefijo `resumen:` — tests. ✓ `plan_de_estado_con_tarjetas` + `plan_de_estado` como wrapper intacto; 6 tests en `test_tarjetas_planificacion.rs`
- T7 [S5,S6,S8] UI: pestaña «Tarjetas» (lista con cupo, detalle del resumen, alta/edición, alta de consumo con interés derivado, pago total / parcial con costo visible) y línea de resúmenes en Planificación. ✓ 985 líneas aditivas; `node --check` OK
- T8 [S1-S14] Regresión completa, README/ROADMAP, verificación independiente y revisión nativa según decisión del líder. ✓ `CARGO_TARGET_DIR=../target/tmpverify cargo test --workspace`: 256 passed / 0 failed; clippy `-D warnings` verde

## Log

- L1 (2026-11-21): «me gustaria agregar lo de la tarjeta de credito, que propones para esta opcion».
- L2 (2026-11-21): Propuesta presentada (resumen diferido, 3 alternativas, reuso de 002/003/006/008) con 4 decisiones; el líder eligió pagar el resumen, cuotas desde F1, varias tarjetas con cupo, y pidió investigar el pago parcial: «me gustaria que investiguemos mas sobre esto sobre internet para dejarlo con algo que de valor y ayuda al usuairo».
- L3 (2026-11-21): Investigación cerrada (SFC Resolución 1707/2026: IBC 18,89% EA, usura 28,34% EA; contratos Nu/Bancolombia: mínimo = cuotas diferidas + cargos; a 1 cuota sin interés; ninguna app de referencia proyecta revolving; evidencia behavioral Stewart 2008 / Navarro-Martinez 2011 / Keys & Wang NBER 22742 / FCA 2018). Decisión C3: total por defecto, parcial con costo visible; C6: sin revolving ni mora. C5: la cuota la carga el usuario.
- L4 (2026-11-21): T1 ✓ spec 009 + plan (contrato fijo, riesgo item 3 declarado sobre 003 y el loop de notificaciones). T2 ✓ doc ODD, Engram y `todo` antes del primer cambio de código.
- L5 (2026-11-21): T3–T5 ✓ backend. **Defecto encontrado y corregido por el padre**: `pagar_resumen_atomico` aceptaba el resumen **abierto**, y entonces las cuotas que entraran después en ese período quedaban impagables (el `UNIQUE(tarjeta, período)` bloquea un segundo pago). Ahora exige corte vencido, con mensaje propio, y un test `pago_del_resumen_abierto_rechazado_sin_movimientos`; el test preexistente que asumía lo contrario se ajustó a un período cerrado. 34 tests en el módulo.
- L6 (2026-11-21): T7 ✓ UI: pestaña «Tarjetas» en la isla, detalle de resúmenes y consumos, modales de tarjeta y consumo con interés derivado en vivo, pago **total** como botón primario y parcial en modal aparte con el costo visible (C3), línea `resumenesTarjeta` en Planificación. Sin `plan.resumenesTarjeta` en el cliente no hay aritmética: el backend resta.
- L7 (2026-11-21): T6 ✓ integración: `plan_de_estado_con_tarjetas` (aditivo) y `plan_de_estado` como wrapper para no romper 003 ni el simulador de 006; recordatorio en el loop con prefijo `resumen:` y saneamiento propio. 6 tests nuevos; 256 tests en total, clippy verde. Nota de entorno: la app está en ejecución (`kite.exe`) y bloquea `target/debug`, por eso la suite se corre con `CARGO_TARGET_DIR=../target/tmpverify`.
- L8 (2026-11-21): T8 ✓ regresión completa, README y ROADMAP actualizados. `rustfmt` del worker había reformateado `simulacion_deuda/service.rs` (fuera del slice): revertido para no ensuciar la revisión.
- L9 (2026-11-21): Verificación independiente: 6 de 7 puntos OK y **un hallazgo bloqueante** — `editar_tarjeta` permitía cambiar el `dia_corte` después de haber pagado: como los períodos de las cuotas se derivan del corte, mover el corte reasignaba cuotas ya pagadas (plata pagada reapareciendo como deuda y otra cuota «cubierta» sin haberla pagado). Reproducido con una sonda del verificador. Corregido en `tarjetas/service.rs`: con resúmenes pagados el cambio de corte se rechaza con mensaje explícito (sin tocar la tarjeta), y sigue permitido antes del primer pago o cambiando nombre/vencimiento/cupo/cargo. Dos tests nuevos: `cambiar_el_dia_de_corte_rechazado_si_hay_resumenes_pagados` y `saneamiento_del_loop_cubre_las_tres_familias` (compone el `retain` real de `main.rs` con las claves de 002, 008 y 009). 258 tests verdes, clippy verde.

## Slice y límites de revisión (2026-11-21)

- `07a5d7a` docs(009) spec 009 + plan + doc ODD.
- `9e7bb6b` feat(009) dominio + migración 006 + puerto/SQLite + servicio + 7 comandos — ~2.100 líneas (34 tests incluidos). Es el slice más grande; si se publica, conviene partir en «persistencia» y «aplicación + comandos».
- `3bfadb4` feat(009) UI: pestaña Tarjetas — 985 líneas aditivas, 0 borradas.
- `394354e` feat(009) integración: `planificacion/service.rs` + `main.rs` (recordatorio y registro de comandos) + 6 tests. Es el commit del riesgo item 3, aislado a propósito.
- `34c43ba` docs(009) README, ROADMAP y cierre del doc.
- `d22fed7` fix(009) hallazgo bloqueante de la verificación: cambio de día de corte con resúmenes pagados + los dos tests de regresión.
- El tramo de esta feature es `763472d..d22fed7`; la rama `experimento/ui-ux` acumula ~28.800 líneas sobre `origin/master` en 52 commits.
- L10 (2026-11-21): Cierre del slice sin revisión nativa. `gentle_review assess` sobre `763472d..HEAD` dio `risk: high` (escalada item 3 por `main.rs` y `planificacion/service.rs`) con `reviewDue: true`, pero no se inició lineage: el líder eligió como proceso «spec corta + doc ODD + commits por unidad + verificación independiente», sin revisión nativa. Candidato sin revisar: target `sha256:6cc16b4f…` (2 casos previos con el mismo criterio: 008 sin revisar, lineage `review-910ee504910f53b5` abandonada por timeout del relay). Si el slice se publica (push/PR), la revisión pasa a ser un paso obligatorio del guard de RDD y conviene hacerla por partes chicas, no sobre las ~5.700 líneas juntas.
- L11 (2026-11-21): Bug de UI reportado por el líder en la validación manual: el modal «Agregar consumo» no tenía scroll y el botón de guardar quedaba fuera de la ventana. Causa: una regla global `.modal-card { overflow: visible !important }` (puesta para que los popups del select flotante no se recorten) anula el `overflow-y: auto` de la card, así que los modales altos se desbordan sin scroll. Arreglo acotado: los tres modales de la feature (consumo, tarjeta y pago parcial) mueven el scroll al overlay (`align-items: flex-start; overflow-y: auto`), la card crece (`max-height: none`) y `margin: auto` la centra cuando sí entra, sin tocar el resto de los modales ni los popups.
- L12 (2026-11-21): Reporte del líder en la validación manual: la app rechazaba `$ 133.333 × 3 = $ 399.999` contra una compra de `$ 400.000`. Era un falso positivo del propio validador: los bancos redondean cada cuota y la suma puede quedar hasta un peso por cuota por debajo del capital. Corregido con tolerancia de redondeo (un peso por cuota) en los tres lugares: `ConsumoTarjeta::validar` (rechaza solo si falta capital de verdad), `interes_total_centavos` (0 cuando el desvío es redondeo; nuevo `ajuste_redondeo_centavos`) y la vista previa + submit de la UI (muestra «diferencia por redondeo» en vez de bloquear). `calcular_resumen` clampa `interes_incluido`/`interes_pendiente` en 0. 259 tests verdes, clippy verde. No se agrega TEA: la cuota la declara el banco (C5) y derivarla con una tasa la haría discrepar del extracto.
