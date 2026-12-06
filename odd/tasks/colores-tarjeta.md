# Feature: Colores reales en la cara de la tarjeta

Cada tarjeta puede llevar el color de su plástico real (morado Nu, rojo, verde, dorado, etc.) solo en su cara (billetera, detalle, selector del registro); el resto de la app sigue con la paleta de Kite. Rama: `experimento/ui-ux`. Entrega: dos unidades (datos + UI). Tests: `cargo test --workspace`; UI con verificación en el navegador (copia con backend simulado).

## Specs

- S1: «Me gustaria que segun la tarjeta pueda seleciuonar colores, creo que seria bueno buscar que colores tienen que tarjetas, por ejemplo la de nu es morada, bancolombia tiene otros colores etc» → elegido: «Colores reales en la tarjeta (Recomendado)»: «Lista corta de colores de plásticos reales (morado Nu, rojo, verde, azul oscuro, negro, dorado, plateado, naranja) solo en la cara de la tarjeta; el resto de la app sigue con la paleta de Kite. Requiere migración 009.» (2026-12-06)
- S2: lista fija con claves estables: las tres actuales (`grafito`, `azul`, `porcelana`) más `morado`, `rojo`, `verde`, `marino`, `negro`, `dorado`, `plateado`, `naranja`, `fucsia`. Sin logos ni nombres de marca; solo el color. (Supuesto: `fucsia` por Nequi/Movii de la lista que pegó el líder.)
- S3: migración 009 sin reconstruir `tarjetas` (borrarla dispararía el borrado en cascada de compras y pagos): columna nueva `tono` con la lista de S2, agregada solo si falta, que copia el color actual de cada tarjeta una sola vez; `user_version = 9`; ninguna tarjeta, compra ni pago se pierde. La columna `color` queda en desuso (se sigue escribiendo con un valor que su CHECK acepte).
- S4: el contrato no cambia de forma: los comandos y la UI siguen usando el campo `color`; solo se amplían los valores aceptados.
- S5: el texto de la tarjeta se lee sobre cada color (contraste AA, ≥ 4.5:1 para el texto principal), en claro y en oscuro.

## Tasks

- T1 [S2-S4] Datos: `ColorTarjeta` con la lista nueva, migración 009 (`tono`), storage lee `tono` y escribe ambas columnas. Ruta: inline. Risk: item 1 (migración de datos guardados). RED: `test_migration_009` y los colores nuevos de `test_tarjetas_apariencia` no compilaban; GREEN: 3 + 8. Verificador independiente pendiente.
- T2 [S2, S5] UI: estilos de cada color con contraste comprobado, selector del formulario con la lista nueva, billetera/detalle/registro aceptan los colores nuevos. Ruta: inline. Risk: item 6. Verificación en el navegador con backend simulado: caras morado y dorado en la billetera (con «Cupo casi lleno»), selector 4 × 3 simétrico con muestras de 22 px, editar manda `color: "fucsia"`. Contraste del texto principal ≥ 4.5:1 en los 12 colores (mínimo: dorado 5.40, naranja 4.73, verde 4.75). Hecho.

## Log

- L1 (2026-12-06): pedido del líder (S1, textual). Contexto: el 2026-11-29 el líder pidió «solo la paleta de Kite, sin dorado»; se le mostró el choque y eligió colores reales solo en la cara de la tarjeta.
- L2: la columna `color` tiene `CHECK(color IN ('grafito','azul','porcelana'))` (tarjetas/sqlite_impl.rs:45, :588). SQLite no permite cambiar un CHECK sin reconstruir la tabla, y `tarjeta_consumos`/`tarjeta_pagos` tienen `ON DELETE CASCADE` hacia `tarjetas`: reconstruirla con las claves foráneas activas borraría compras y pagos. Decisión técnica: columna nueva `tono` con `ADD COLUMN` (mismo patrón seguro de la 007).
- L3 (T1): `ColorTarjeta` con 12 colores y `color_heredado()` (lo que se escribe en la columna vieja: la paleta de Kite o «grafito»). La 009 vive en `SqliteTarjetasStorage::migrate` después de la 007: agrega `tono` solo si falta y copia `color` en el mismo paso, así un segundo arranque no pisa un color nuevo. Storage lee `tono` y escribe ambas. Como tarjetas corre último al arrancar, las aserciones de versión final de 006, 007, 007-probes y 008-probes pasan a 9; el volcado de los probes de la 008 compara `tarjetas` con sus columnas de antes de la 009 (igual que ya hacía con `movements`). El test de dominio que rechazaba «dorado» ahora rechaza «amarillo neón»: aceptar dorado es el pedido.
- L4 (2026-12-06): `cargo tauri dev` estaba abierto y recompiló con la 009: la base real del líder pasó de 8 a 9 sin respaldo específico. Comprobado después: `user_version` 9, la tarjeta «Nu Banck» conserva su color (`porcelana` → `tono`), 2 compras, 15 movimientos, `integrity_check` ok, sin claves foráneas rotas. Lección: cerrar `cargo tauri dev` y respaldar antes de tocar una migración.
- L5 (T2): selector en grilla de 4 columnas (3 en pantallas angostas) para que quede simétrico; una lista `COLORES_TARJETA` compartida entre billetera y registro. Primer intento: las muestras se encogían en las celdas angostas (`flex: none` lo arregló).
