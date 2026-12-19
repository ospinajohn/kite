# Feature: Categorías ampliadas y selector propio

Amplía la lista fija de categorías de 7 a 13 claves (migración 011) y reemplaza el `<select>` nativo del registro y la edición por un menú propio. Rama: `feat/categorias-ampliadas`. Entrega: ask-on-risk. Tests: `cargo test --workspace`; UI con verificación en el navegador (backend simulado).

## Specs

- S1: «si le doy por fuera del recuadro sale asi, como en el mismo nivel de las letras, por que es eso ?» → la lista de categorías del registro (y de la edición) se abre como menú propio con el estilo de la app, no como lista nativa de Windows.
- S2: «faltan categorias, por ejemplo si compro unas tenis en que categoria iria ?» → lista aprobada («adelante», 2026-12-19): Alimentación, Restaurantes y domicilios, Transporte, Vivienda y servicios, Suscripciones, Ropa y calzado, Cuidado personal, Salud, Educación, Ocio, Hogar, Otro (más `ingreso` para ingresos, sin cambios).
- S3: claves estables nuevas: `restaurantes`, `suscripciones`, `ropa`, `cuidado`, `educacion`, `hogar`; las existentes no cambian (`alimentacion`, `transporte`, `vivienda`, `ocio`, `salud`, `ingreso`, `otro`).
- S4: migración 011: la columna `movements.categoria` acepta la lista nueva; ningún movimiento existente cambia ni se pierde, tampoco los pagos de compromisos, de tarjetas ni los gastos programados que apuntan a movimientos; `user_version` sube a 11 sin bajar nunca; idempotente.
- S5 (supuesto): antes de reconstruir la tabla, la app deja una copia de la base junto al archivo (`kite-antes-de-011.db`), solo la primera vez.
- S6: la sugerencia automática por concepto conoce las categorías nuevas (por ejemplo «tenis» → Ropa y calzado; «Claude», «Netflix» → Suscripciones).
- S7: Historial, detalle y Resumen muestran el nombre de las categorías nuevas.

## Tasks

- T1 [S3-S5] Datos: enum `CategoriaMovimiento` con las 6 claves nuevas, CHECK nuevo para bases nuevas (008), reconstrucción 011 para bases existentes con respaldo, `user_version = 11`. Ruta: inline. Risk: item 1 (migración de datos guardados). Estado: pendiente.
- T2 [S1, S2, S6, S7] UI: menú propio de categoría en registro y edición, lista nueva, etiquetas, sugerencias, Resumen. Ruta: inline. Risk: item 6. Estado: pendiente.

## Log

- L1 (2026-12-19): «primero mira, si le doy por fuera del recuadro sale asi, como en el mismo nivel de las letras, por que es eso ? y otra cosa, faltan categorias, por ejemplo si compro unas tenis en que categoria iria ? falta categorias, podria indagar y proponer categorias por favor ?» → propuesta de 12 categorías → «adelante».
- L2: mapa: el CHECK de `categoria` está en la 008 (`storage/sqlite_impl.rs`); `compromisos_pagos.movimiento_id`, `tarjetas` (pagos) y `gastos_programados.movimiento_id ON DELETE SET NULL` apuntan a `movements(id)`: la reconstrucción va con `foreign_keys = OFF` fuera de la transacción y `foreign_key_check` al final, como la 004. Los demás módulos solo suben `user_version` (nunca lo bajan ni deciden DDL por él), así que `storage.migrate` puede dejarlo en 11. El JS de un selector propio (`custom-cat-*`) quedó huérfano: su markup no existe.
- L3: commit previo en la rama, ajeno a esta feature: 4ae1065 (Inicio: cuenta de la quincena y recarga al guardar).
