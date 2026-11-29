-- Kite Database Schema v5
-- Feature 008: gastos programados (gasto de una sola vez con recordatorio).
-- Tabla nueva: no toca movements ni el cálculo del libre (C2). Idempotente y
-- compatible con bases 001-004 (FR-G08). El init_schema del adaptador replica
-- este DDL: las migraciones no se aplican solas en runtime.

CREATE TABLE IF NOT EXISTS gastos_programados (
    id TEXT PRIMARY KEY,
    concepto TEXT NOT NULL CHECK(length(trim(concepto)) > 0),
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    fecha TEXT NOT NULL,
    estado TEXT NOT NULL CHECK(estado IN ('pendiente','confirmado','descartado')),
    movimiento_id TEXT NULL REFERENCES movements(id) ON DELETE SET NULL,
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_gastos_programados_estado_fecha ON gastos_programados(estado, fecha);

PRAGMA user_version = 5;
