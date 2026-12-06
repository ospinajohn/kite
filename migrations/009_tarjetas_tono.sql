-- 009: colores reales en la cara de la tarjeta (feature colores-tarjeta, S3).
-- Documentación: la migración real vive en SqliteTarjetasStorage::migrate.
--
-- El CHECK de `tarjetas.color` solo acepta la paleta de Kite y SQLite no
-- permite ampliarlo sin reconstruir la tabla. Reconstruirla borraría en
-- cascada `tarjeta_consumos` y `tarjeta_pagos` (ON DELETE CASCADE), así que se
-- agrega una columna nueva y `color` queda en desuso.
-- Solo si la columna no existe:
ALTER TABLE tarjetas ADD COLUMN tono TEXT NOT NULL DEFAULT 'grafito'
  CHECK(tono IN ('grafito', 'azul', 'porcelana', 'morado', 'rojo', 'verde',
                 'marino', 'negro', 'dorado', 'plateado', 'naranja', 'fucsia'));
UPDATE tarjetas SET tono = color;  -- una sola vez, al crear la columna
PRAGMA user_version = 9;
