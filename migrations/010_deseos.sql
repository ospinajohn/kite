-- Migración 010: lista de deseos (feature deseos, S6).
-- Documentación: la aplica `SqliteDeseosStorage::migrate` al arrancar,
-- después de tarjetas (009). Solo crea la tabla nueva; no toca ninguna otra.

CREATE TABLE IF NOT EXISTS deseos (
    id TEXT PRIMARY KEY,
    nombre TEXT NOT NULL CHECK(length(trim(nombre)) > 0),
    precio_centavos INTEGER NULL CHECK(precio_centavos IS NULL OR precio_centavos > 0),
    nota TEXT NULL,
    orden INTEGER NOT NULL,
    estado TEXT NOT NULL CHECK(estado IN ('activo','meta','programado','descartado')),
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    cerrado_en TEXT NULL
);
CREATE INDEX IF NOT EXISTS idx_deseos_estado_orden ON deseos(estado, orden);

-- Sube la versión solo si es menor (nunca la baja).
PRAGMA user_version = 10;
