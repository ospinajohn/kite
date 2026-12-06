-- Migración 008 (feature categorías, S3): categoría opcional en cada
-- movimiento. Claves estables de una lista fija; la UI muestra el nombre.
--
-- Documentación del esquema: como 006 y 007, las migraciones no se aplican
-- solas en runtime. SqliteStorage::migrate replica este DDL y, como ADD
-- COLUMN no es idempotente, agrega la columna solo si no existe (consulta
-- pragma_table_info). Los movimientos existentes quedan sin categoría (NULL);
-- no se pierde ningún dato.

ALTER TABLE movements ADD COLUMN categoria TEXT
    CHECK(categoria IS NULL OR categoria IN
        ('alimentacion', 'transporte', 'vivienda', 'ocio', 'salud', 'ingreso', 'otro'));

PRAGMA user_version = 8;
