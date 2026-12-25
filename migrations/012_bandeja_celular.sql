-- Migración 012: bandeja de gastos del celular.
-- Documentación: la aplica `SqliteBandejaStorage::migrate` al arrancar, la
-- última. Solo crea la tabla nueva; no toca ninguna otra.

CREATE TABLE IF NOT EXISTS bandeja_celular (
    id TEXT PRIMARY KEY,
    fecha TEXT NOT NULL,
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    detalle TEXT NOT NULL,
    origen TEXT NOT NULL,
    estado TEXT NOT NULL DEFAULT 'pendiente'
        CHECK(estado IN ('pendiente','importado','descartado')),
    sincronizado INTEGER NOT NULL DEFAULT 0 CHECK(sincronizado IN (0, 1))
);

-- La aplicación sube la versión a 12 solo si es menor (nunca la baja).
PRAGMA user_version = 12;
