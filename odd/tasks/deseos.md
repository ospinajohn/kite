# Feature: Lista de deseos

Lista de cosas que el líder quiere comprar a futuro, antes de decidir si son meta, compra programada o nada. Rama: `experimento/pagos-gastos-programados`. Entrega: `ask-on-risk`, dos unidades (datos + UI). Tests: `cargo test --workspace`; UI con verificación en el navegador (copia con backend simulado).

## Specs

- S1: «es algo de lista de deseos. por ejemplo ahi plantear lo que quiero comprar a futuro y luego ver si lo pongo como meta o algo asi» → forma aceptada («adelante»): lista dentro de la pestaña Metas, sección «Deseos». Cada deseo tiene nombre (obligatorio), precio aproximado y una nota o link. (Supuesto: precio y nota opcionales, para anotar rápido.)
- S2: cada deseo muestra cuánto lleva en la lista: «lleva 23 días en tu lista» (regla de los 30 días contra la compra impulsiva).
- S3: tres salidas: «Convertir en meta» (pasa a Metas con nombre y monto ya cargados), «Programar la compra» (pasa a Gastos programados con fecha) y «Ya no lo quiero» (se descarta y suma a «Descartaste deseos por $ 680.000 este año»). Un deseo convertido o descartado sale de la lista. (Supuesto: también «Eliminar» para errores de carga; no suma a lo descartado.)
- S4: un deseo no resta del libre ni aparece en la quincena; es solo una lista de ideas.
- S5: «creo que seria tambien interesante agregarle lo de prioridad (Alta / Media / Baja) que opinas o no da valor realmente» → decidido («adelante»): sin prioridad. La lista es el ranking, ordenada a mano (subir/bajar); solo el primero muestra la estimación «con lo que te sobra por quincena, lo tendrías en unas 3 quincenas».
- S6: migración 010: tabla nueva `deseos`, sin tocar las existentes; `user_version = 10`; idempotente. Con `cargo tauri dev` cerrado, respaldo previo de la base real y verificador independiente.

## Tasks

- T1 [S1-S3, S5, S6] Datos: modelo `Deseo`, migración 010, storage, servicio (alta, edición, mover, cerrar como meta/programado/descartado, eliminar, total descartado del año) y comandos. Ruta: inline. Risk: item 1 (migración). RED: `test_deseos` y `test_migration_010` no compilaban (no existía `kite::deseos`); GREEN: 11 + 4. Suite completa verde salvo el test de fecha ya conocido (`test_tarjetas_planificacion.rs:334`); clippy `-D warnings` limpio. Verificador independiente: pendiente.
- T2 [S1-S5] UI: sección «Deseos» en Metas, formulario, contador de días, subir/bajar, estimación del primero, tres salidas reutilizando los formularios de meta y de gasto programado, total descartado del año; spec y docs. Ruta: inline. Pendiente.

## Log

- L1 (2026-12-06): pedido del líder, textual: «me gustaria agregar algo, que tengo pensado pero no se si sirve o no, es algo de lista de deseos. por ejemplo ahi plantear lo que quiero comprar a futuro y luego ver si lo pongo como meta o algo asi, no se que opinas». Propuesta aceptada: lista en Metas, contador de días, tres salidas, sin afectar la plata.
- L2 (2026-12-06): «creo que seria tambien interesante agregarle lo de prioridad (Alta / Media / Baja) que opinas o no da valor realmente. se sincero y valida con valor real». Respuesta: con 5 a 15 deseos la etiqueta se infla (todo termina en «Alta») y se pisa con el contador de días; el orden manual obliga a elegir y alimenta la estimación del primero. Líder: «adelante».
- L3 (2026-12-06): `cargo tauri dev` cerrado antes de tocar la migración. Respaldo de la base real en `%APPDATA%\Kite\respaldo-antes-de-010-2026-12-06` (Kite.db + wal + shm): `user_version` 9, `integrity_check` ok, 15 movimientos, 1 tarjeta.
- L4 (T1): módulo `src/deseos` (dominio, puerto, SQLite, servicio) con la forma de gastos programados. La 010 vive en `SqliteDeseosStorage::migrate`, corre última al arrancar (después de tarjetas), crea `deseos` con `CREATE TABLE IF NOT EXISTS` y sube `user_version` a 10 solo si es menor, en una transacción. Comandos: `list_deseos`, `add_deseo`, `update_deseo`, `mover_deseo` (`arriba`/`abajo`), `cerrar_deseo` (`meta`/`programado`/`descartado`), `eliminar_deseo`. Lo descartado del año se suma por el año de `cerrado_en`; un deseo sin precio suma 0. Los tests de versión de 006-009 no cambian: no corren la 010.
