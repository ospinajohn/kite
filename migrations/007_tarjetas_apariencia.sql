-- Migración 007 (rediseño B, etapa 2 — S9): apariencia de la tarjeta en la
-- billetera. Dos columnas nuevas en `tarjetas`:
--   * ultimos4: últimos 4 dígitos del plástico, opcionales (NULL o 4 dígitos).
--   * color: 'grafito' | 'azul' | 'porcelana', por defecto 'grafito'.
--
-- Documentación del esquema: igual que 006, las migraciones no se aplican
-- solas en runtime. SqliteTarjetasStorage::migrate replica este DDL y, como
-- ADD COLUMN no es idempotente, agrega cada columna solo si no existe
-- (consulta pragma_table_info). Las tarjetas existentes quedan en 'grafito'
-- y sin dígitos; no se pierde ningún dato.

ALTER TABLE tarjetas ADD COLUMN ultimos4 TEXT
    CHECK(ultimos4 IS NULL OR (length(ultimos4) = 4 AND ultimos4 GLOB '[0-9][0-9][0-9][0-9]'));

ALTER TABLE tarjetas ADD COLUMN color TEXT NOT NULL DEFAULT 'grafito'
    CHECK(color IN ('grafito', 'azul', 'porcelana'));

PRAGMA user_version = 7;
