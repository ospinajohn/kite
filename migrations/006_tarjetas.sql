-- Kite Database Schema v6
-- Feature 009: tarjetas de crédito (tarjetas, consumos en cuotas y pagos de
-- resumen). Tablas nuevas: no toca movements; el único gasto de caja es el
-- pago del resumen (C1/FR-T07). Idempotente y compatible con bases 001-005
-- (FR-T11). El init_schema del adaptador replica este DDL: las migraciones no
-- se aplican solas en runtime.

CREATE TABLE IF NOT EXISTS tarjetas (
    id TEXT PRIMARY KEY,
    nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
    dia_corte INTEGER NOT NULL CHECK(dia_corte BETWEEN 1 AND 28),
    dia_vencimiento INTEGER NOT NULL CHECK(dia_vencimiento BETWEEN 1 AND 28),
    cupo_centavos INTEGER CHECK(cupo_centavos IS NULL OR cupo_centavos > 0),
    cargo_fijo_mensual_centavos INTEGER NOT NULL DEFAULT 0 CHECK(cargo_fijo_mensual_centavos >= 0),
    activa INTEGER NOT NULL DEFAULT 1,
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tarjeta_consumos (
    id TEXT PRIMARY KEY,
    tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
    concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    fecha TEXT NOT NULL,
    cuotas INTEGER NOT NULL CHECK(cuotas >= 1),
    cuota_centavos INTEGER NOT NULL CHECK(cuota_centavos > 0),
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_consumos_tarjeta ON tarjeta_consumos(tarjeta_id, fecha);

CREATE TABLE IF NOT EXISTS tarjeta_pagos (
    id TEXT PRIMARY KEY,
    tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
    periodo TEXT NOT NULL,
    total_resumen_centavos INTEGER NOT NULL CHECK(total_resumen_centavos >= 0),
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    saldo_impago_centavos INTEGER NOT NULL DEFAULT 0 CHECK(saldo_impago_centavos >= 0),
    fecha TEXT NOT NULL,
    movimiento_id TEXT NOT NULL REFERENCES movements(id),
    creado_en TEXT NOT NULL,
    UNIQUE(tarjeta_id, periodo)
);

PRAGMA user_version = 6;
