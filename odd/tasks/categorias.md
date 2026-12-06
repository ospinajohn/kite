# Feature: Categorías de movimientos

Cada movimiento guarda una categoría opcional elegida en el registro y editable; Historial y Resumen la usan. Rama: `experimento/ui-ux`. Entrega: dos unidades (datos + UI). Tests: `cargo test --workspace`; UI con verificación manual en el navegador (copia con backend simulado).

## Specs

- S1: «El selector "Categoría" del registro nunca guardó nada: Kite no tiene categorías en el backend. ¿Qué hacemos?» → «Implementar categorías»: «Guardar la categoría en cada movimiento: migración de la base (campo nuevo, los movimientos existentes quedan sin categoría), comando y lista del Historial. Habilita después un análisis por categoría. Es una feature con su riesgo de migración.» (2026-12-05)
- S2: categorías fijas, las del selector actual: Alimentación, Transporte, Vivienda, Ocio, Salud, Ingreso, Otro. Se guardan como claves estables (`alimentacion`, `transporte`, `vivienda`, `ocio`, `salud`, `ingreso`, `otro`); la UI las muestra con su nombre.
- S3: migración 008: columna `movements.categoria` opcional, con CHECK de la lista, agregada solo si falta; `user_version = 8`; los movimientos existentes quedan sin categoría y no se pierde ningún dato.
- S4: el registro rápido guarda la categoría elegida (gasto con efectivo o débito); un ingreso guarda `ingreso`. Un gasto no puede tener la categoría `ingreso` ni un ingreso otra que no sea `ingreso`.
- S5: editar un movimiento permite cambiar su categoría; los errores de la edición llegan a la UI (hoy se pierden, como pasaba en el registro).
- S6: Historial muestra la categoría de cada movimiento; Resumen agrupa por categoría guardada y, para los movimientos sin categoría, usa la misma lista de claves deducida del concepto (sin partir una categoría en dos nombres).
- S7 (supuesto): los movimientos automáticos (pago de compromisos, gastos programados, pago de resúmenes, apartados) quedan sin categoría en esta entrega.

## Tasks

- T1 [S2-S5] Datos: dominio `CategoriaMovimiento`, migración 008, storage, `registrar_movimiento`, comandos de registro y edición con `categoria` opcional; la edición devuelve sus errores. Ruta: inline. Risk: item 1 (migración de datos guardados). RED: `test_categorias` y `test_migration_008` no compilaban; GREEN: 8 + 3, `test_registrar_movimiento` 4. Verificador independiente: sin bloqueantes; sus 8 probes quedan como `test_migration_008_probes`.
- T2 [S4-S6] UI: registro envía la categoría, edición con selector, Historial con la categoría, Resumen con claves unificadas. Ruta: inline. Verificación manual con mock: gasto manda la clave elegida, ingreso manda `ingreso` y oculta el selector, con tarjeta se oculta, Historial y detalle muestran el nombre, edición carga y manda la categoría (solo en gastos) y muestra el error real, Resumen deduce los movimientos sin categoría con las mismas claves. Risk: item 6. Hecho.

## Log

- L1 (2026-12-05): «El selector "Categoría" del registro nunca guardó nada: Kite no tiene categorías en el backend. ¿Qué hacemos?» → «Implementar categorías».
- L2: mapa de un explorador de solo lectura: `Movement` sin categoría; 86 llamadas a `Movement::new` en tests (se agrega el campo con `None` por defecto y un `con_categoria`, sin cambiar la firma de `new`); `storage.migrate` reconstruye `movements` solo por debajo de la versión 4 con columnas explícitas (no pisa una columna nueva); Resumen ya lee `g.categoria` y si no hay, deduce del concepto con nombres que no coinciden con el selector.
- L3 (T1): la 008 vive en `SqliteStorage::migrate` (dueño de `movements`), después de los dos caminos de la 004, protegida por existencia de columna, en transacción, `user_version = 8`. Como `storage.migrate` corre primero al arrancar, las aserciones de versión final de los tests 004-007 y de los probes de la 007 pasan a 8 (las que miden una base antes de migrar no cambian). Los probes siguen probando lo mismo: idempotencia y conservación. `edit_movement` ahora devuelve sus errores (antes los imprimía y respondía OK). Fallo previo ajeno: `sin_tarjetas_el_plan_es_identico_con_y_sin_puerto` (feature 009) depende de la fecha y falla los primeros días del mes, igual sin estos cambios.
- L4 (2026-12-05): el verificador independiente de T1 se cortó por el límite de uso de la cuenta (se renueva 21:40 hora de Bogotá); queda pendiente retomarlo. Usuario: «si por fa» a probar y commitear T2 mientras tanto.
- L5 (T2): el selector del registro pasa a claves estables y deja de ofrecer «Ingreso» para un gasto; los apartados van a su propio grupo en Resumen («Apartados a metas») en vez de caer en «Otros». Mismo detalle que en el registro: `.form-row` le ganaba a `hidden` en el modal de edición.
- L6 (2026-12-05): verificador independiente de T1 retomado: S2, S3 y S5 cumplidos, S4 parcial: un ingreso registrado sin categoría (registro escribiendo, `handle_new_income`) quedaba NULL. Arreglado: `registrar_movimiento` guarda `ingreso` para un ingreso sin categoría (RED `un_ingreso_sin_categoria_se_guarda_como_ingreso`, GREEN). Migración real del líder 6 → 8 con respaldo previo en `%APPDATA%\Kite\respaldo-antes-de-008-2026-12-05`: 11 movimientos, `integrity_check` ok. Nota del verificador: los tests 005/006/007-probes ahora miden la versión final 8 y ya no ven la subida de su propia migración; la cobertura de 008 la dan los probes.
