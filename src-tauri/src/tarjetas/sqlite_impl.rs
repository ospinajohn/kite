use crate::models::tarjeta::{
    calcular_resumen, periodo_anterior, periodo_de_consumo, ColorTarjeta, ConsumoTarjeta,
    ConsumoTarjetaFila, PagoResumen, Tarjeta, TarjetaFila,
};
use crate::models::{Movement, MovementOrigin, MovementType};
use crate::gastos_programados::service::formatear_monto_centavos;
use crate::tarjetas::port::{ConfirmacionPagoResumen, TarjetasError, TarjetasPort};
use chrono::{DateTime, Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// `2026-12` → `diciembre 2026`, para mensajes que lee el usuario. Una clave
/// que no tenga esa forma se devuelve tal cual.
fn nombre_periodo(periodo: &str) -> String {
    const MESES: [&str; 12] = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    match periodo.split_once('-') {
        Some((anio, mes)) => match mes.parse::<usize>() {
            Ok(m) if (1..=12).contains(&m) => format!("{} {anio}", MESES[m - 1]),
            _ => periodo.to_string(),
        },
        None => periodo.to_string(),
    }
}

pub struct SqliteTarjetasStorage {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteTarjetasStorage {
    pub fn new(db_path: &Path) -> Result<Self, TarjetasError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Replica el DDL de migrations/006_tarjetas.sql y 007 (igual que en gastos
    /// programados: las migraciones no se aplican solas en runtime). Una
    /// instalación nueva ya nace con `ultimos4` y `color`.
    fn init_schema(&self) -> Result<(), TarjetasError> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS tarjetas (
                id TEXT PRIMARY KEY,
                nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
                dia_corte INTEGER NOT NULL CHECK(dia_corte BETWEEN 1 AND 28),
                dia_vencimiento INTEGER NOT NULL CHECK(dia_vencimiento BETWEEN 1 AND 28),
                cupo_centavos INTEGER CHECK(cupo_centavos IS NULL OR cupo_centavos > 0),
                cargo_fijo_mensual_centavos INTEGER NOT NULL DEFAULT 0 CHECK(cargo_fijo_mensual_centavos >= 0),
                activa INTEGER NOT NULL DEFAULT 1,
                creado_en TEXT NOT NULL,
                actualizado_en TEXT NOT NULL,
                ultimos4 TEXT CHECK(ultimos4 IS NULL OR (length(ultimos4) = 4 AND ultimos4 GLOB '[0-9][0-9][0-9][0-9]')),
                color TEXT NOT NULL DEFAULT 'grafito' CHECK(color IN ('grafito', 'azul', 'porcelana')),
                tono TEXT NOT NULL DEFAULT 'grafito' CHECK(tono IN ('grafito', 'azul', 'porcelana', 'morado', 'rojo', 'verde', 'marino', 'negro', 'dorado', 'plateado', 'naranja', 'fucsia'))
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
            "#,
        )?;
        Ok(())
    }

    /// Mapea una fila al modelo. Igual que en compromisos/gastos: devuelve
    /// `rusqlite::Error` para funcionar con `query_row(...).optional()` y
    /// `query_map`; los errores de integridad viajan como `ToSqlConversionFailure`.
    fn row_to_tarjeta(row: &rusqlite::Row) -> Result<Tarjeta, rusqlite::Error> {
        row_to_tarjeta_impl(row).map_err(|e: TarjetasError| match e {
            TarjetasError::Database(db) => db,
            other => rusqlite::Error::ToSqlConversionFailure(Box::new(other)),
        })
    }

    fn row_to_consumo(row: &rusqlite::Row) -> Result<ConsumoTarjeta, rusqlite::Error> {
        row_to_consumo_impl(row).map_err(|e: TarjetasError| match e {
            TarjetasError::Database(db) => db,
            other => rusqlite::Error::ToSqlConversionFailure(Box::new(other)),
        })
    }

    fn row_to_pago(row: &rusqlite::Row) -> Result<PagoResumen, rusqlite::Error> {
        row_to_pago_impl(row).map_err(|e: TarjetasError| match e {
            TarjetasError::Database(db) => db,
            other => rusqlite::Error::ToSqlConversionFailure(Box::new(other)),
        })
    }

    fn insertar_movimiento(
        tx: &rusqlite::Transaction<'_>,
        movimiento: &Movement,
    ) -> Result<(), TarjetasError> {
        let tipo_str = match movimiento.tipo {
            MovementType::Ingreso => "ingreso",
            MovementType::Gasto => "gasto",
            MovementType::Aporte => "aporte",
        };
        let origen_str = match movimiento.origen {
            MovementOrigin::Formulario => "formulario",
            MovementOrigin::Mensaje => "mensaje",
        };
        tx.execute(
            r#"
            INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                movimiento.id.to_string(),
                tipo_str,
                movimiento.monto_centavos,
                movimiento.concepto,
                movimiento.fecha.format("%Y-%m-%d").to_string(),
                origen_str,
                movimiento.meta_id.map(|id| id.to_string()),
                movimiento.creado_en.to_rfc3339(),
                movimiento.actualizado_en.to_rfc3339(),
            ],
        )?;
        Ok(())
    }
}

fn parse_fecha(s: &str) -> Result<NaiveDate, TarjetasError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| TarjetasError::Integrity(format!("Fecha inválida: {s}")))
}

fn parse_timestamp(s: &str) -> Result<DateTime<Local>, TarjetasError> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Local))
        .map_err(|_| TarjetasError::Integrity(format!("Timestamp inválido: {s}")))
}

fn parse_uuid(s: &str) -> Result<Uuid, TarjetasError> {
    Uuid::parse_str(s).map_err(|_| TarjetasError::Integrity(format!("UUID inválido: {s}")))
}

fn row_to_tarjeta_impl(row: &rusqlite::Row) -> Result<Tarjeta, TarjetasError> {
    let activa: i64 = row.get("activa")?;
    Ok(Tarjeta::desde_fila(TarjetaFila {
        id: parse_uuid(&row.get::<_, String>("id")?)?,
        nombre: row.get("nombre")?,
        dia_corte: u8::try_from(row.get::<_, i64>("dia_corte")?)
            .map_err(|_| TarjetasError::Integrity("día de corte fuera de rango".into()))?,
        dia_vencimiento: u8::try_from(row.get::<_, i64>("dia_vencimiento")?)
            .map_err(|_| TarjetasError::Integrity("día de vencimiento fuera de rango".into()))?,
        cupo_centavos: row.get("cupo_centavos")?,
        cargo_fijo_mensual_centavos: row.get("cargo_fijo_mensual_centavos")?,
        ultimos4: row.get("ultimos4")?,
        color: ColorTarjeta::parse(&row.get::<_, String>("tono")?)
            .map_err(|_| TarjetasError::Integrity("color de tarjeta desconocido".into()))?,
        activa: activa != 0,
        creado_en: parse_timestamp(&row.get::<_, String>("creado_en")?)?,
        actualizado_en: parse_timestamp(&row.get::<_, String>("actualizado_en")?)?,
    }))
}

fn row_to_consumo_impl(row: &rusqlite::Row) -> Result<ConsumoTarjeta, TarjetasError> {
    Ok(ConsumoTarjeta::desde_fila(ConsumoTarjetaFila {
        id: parse_uuid(&row.get::<_, String>("id")?)?,
        tarjeta_id: parse_uuid(&row.get::<_, String>("tarjeta_id")?)?,
        concepto: row.get("concepto")?,
        monto_centavos: row.get("monto_centavos")?,
        fecha: parse_fecha(&row.get::<_, String>("fecha")?)?,
        cuotas: u32::try_from(row.get::<_, i64>("cuotas")?)
            .map_err(|_| TarjetasError::Integrity("cuotas fuera de rango".into()))?,
        cuota_centavos: row.get("cuota_centavos")?,
        creado_en: parse_timestamp(&row.get::<_, String>("creado_en")?)?,
        actualizado_en: parse_timestamp(&row.get::<_, String>("actualizado_en")?)?,
    }))
}

fn row_to_pago_impl(row: &rusqlite::Row) -> Result<PagoResumen, TarjetasError> {
    Ok(PagoResumen {
        id: parse_uuid(&row.get::<_, String>("id")?)?,
        tarjeta_id: parse_uuid(&row.get::<_, String>("tarjeta_id")?)?,
        periodo: row.get("periodo")?,
        total_resumen_centavos: row.get("total_resumen_centavos")?,
        monto_centavos: row.get("monto_centavos")?,
        saldo_impago_centavos: row.get("saldo_impago_centavos")?,
        fecha: parse_fecha(&row.get::<_, String>("fecha")?)?,
        movimiento_id: parse_uuid(&row.get::<_, String>("movimiento_id")?)?,
        creado_en: parse_timestamp(&row.get::<_, String>("creado_en")?)?,
    })
}

impl TarjetasPort for SqliteTarjetasStorage {
    fn save_tarjeta(&self, tarjeta: Tarjeta) -> Result<Tarjeta, TarjetasError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            r#"
            INSERT INTO tarjetas (
                id, nombre, dia_corte, dia_vencimiento, cupo_centavos,
                cargo_fijo_mensual_centavos, activa, creado_en, actualizado_en,
                ultimos4, color, tono
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            "#,
            params![
                tarjeta.id.to_string(),
                tarjeta.nombre,
                i64::from(tarjeta.dia_corte),
                i64::from(tarjeta.dia_vencimiento),
                tarjeta.cupo_centavos,
                tarjeta.cargo_fijo_mensual_centavos,
                i64::from(tarjeta.activa),
                tarjeta.creado_en.to_rfc3339(),
                tarjeta.actualizado_en.to_rfc3339(),
                tarjeta.ultimos4,
                tarjeta.color.color_heredado(),
                tarjeta.color.as_str(),
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                TarjetasError::Integrity("La tarjeta viola una regla de la base".into())
            }
            other => TarjetasError::Database(other),
        })?;
        tx.commit()?;
        Ok(tarjeta)
    }

    fn update_tarjeta(&self, tarjeta: Tarjeta) -> Result<Tarjeta, TarjetasError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let affected = tx.execute(
            r#"
            UPDATE tarjetas SET
                nombre = ?2, dia_corte = ?3, dia_vencimiento = ?4, cupo_centavos = ?5,
                cargo_fijo_mensual_centavos = ?6, activa = ?7, actualizado_en = ?8,
                ultimos4 = ?9, color = ?10, tono = ?11
            WHERE id = ?1
            "#,
            params![
                tarjeta.id.to_string(),
                tarjeta.nombre,
                i64::from(tarjeta.dia_corte),
                i64::from(tarjeta.dia_vencimiento),
                tarjeta.cupo_centavos,
                tarjeta.cargo_fijo_mensual_centavos,
                i64::from(tarjeta.activa),
                tarjeta.actualizado_en.to_rfc3339(),
                tarjeta.ultimos4,
                tarjeta.color.color_heredado(),
                tarjeta.color.as_str(),
            ],
        )?;
        if affected == 0 {
            return Err(TarjetasError::NotFound(tarjeta.id));
        }
        tx.commit()?;
        Ok(tarjeta)
    }

    fn get_tarjeta(&self, id: Uuid) -> Result<Option<Tarjeta>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT * FROM tarjetas WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_tarjeta,
            )
            .optional()?;
        Ok(row)
    }

    fn list_tarjetas(&self) -> Result<Vec<Tarjeta>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT * FROM tarjetas ORDER BY creado_en ASC, nombre ASC")?;
        let rows = stmt
            .query_map([], Self::row_to_tarjeta)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn save_consumo(&self, consumo: ConsumoTarjeta) -> Result<ConsumoTarjeta, TarjetasError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            r#"
            INSERT INTO tarjeta_consumos (
                id, tarjeta_id, concepto, monto_centavos, fecha, cuotas, cuota_centavos,
                creado_en, actualizado_en
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                consumo.id.to_string(),
                consumo.tarjeta_id.to_string(),
                consumo.concepto,
                consumo.monto_centavos,
                consumo.fecha.format("%Y-%m-%d").to_string(),
                i64::from(consumo.cuotas),
                consumo.cuota_centavos,
                consumo.creado_en.to_rfc3339(),
                consumo.actualizado_en.to_rfc3339(),
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                TarjetasError::Integrity(
                    "El consumo viola una regla de la base (tarjeta inexistente o datos inválidos)"
                        .into(),
                )
            }
            other => TarjetasError::Database(other),
        })?;
        tx.commit()?;
        Ok(consumo)
    }

    fn get_consumo(&self, id: Uuid) -> Result<Option<ConsumoTarjeta>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT * FROM tarjeta_consumos WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_consumo,
            )
            .optional()?;
        Ok(row)
    }

    fn list_consumos(&self, tarjeta_id: Uuid) -> Result<Vec<ConsumoTarjeta>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT * FROM tarjeta_consumos WHERE tarjeta_id = ?1 ORDER BY fecha ASC, creado_en ASC",
        )?;
        let rows = stmt
            .query_map(params![tarjeta_id.to_string()], Self::row_to_consumo)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn delete_consumo(&self, id: Uuid, hoy: NaiveDate) -> Result<(), TarjetasError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let consumo = tx
            .query_row(
                "SELECT * FROM tarjeta_consumos WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_consumo,
            )
            .optional()?
            .ok_or(TarjetasError::NotFound(id))?;
        let tarjeta = tx
            .query_row(
                "SELECT * FROM tarjetas WHERE id = ?1",
                params![consumo.tarjeta_id.to_string()],
                Self::row_to_tarjeta,
            )
            .optional()?
            .ok_or(TarjetasError::NotFound(consumo.tarjeta_id))?;

        // S7: si alguna cuota cayó en un período cerrado, ya fue facturada en
        // un resumen y borrar el consumo alteraría lo que debe el banco.
        let vencidas = consumo.cuotas_vencidas(tarjeta.dia_corte, hoy);
        if vencidas > 0 {
            return Err(TarjetasError::Integrity(format!(
                "El consumo «{}» ya tiene {vencidas} cuota(s) incluidas en resúmenes cerrados y no se puede eliminar",
                consumo.concepto
            )));
        }

        tx.execute(
            "DELETE FROM tarjeta_consumos WHERE id = ?1",
            params![id.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn pago_de_periodo(
        &self,
        tarjeta_id: Uuid,
        periodo: &str,
    ) -> Result<Option<PagoResumen>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT * FROM tarjeta_pagos WHERE tarjeta_id = ?1 AND periodo = ?2",
                params![tarjeta_id.to_string(), periodo],
                Self::row_to_pago,
            )
            .optional()?;
        Ok(row)
    }

    fn pagos_de_tarjeta(&self, tarjeta_id: Uuid) -> Result<Vec<PagoResumen>, TarjetasError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT * FROM tarjeta_pagos WHERE tarjeta_id = ?1 ORDER BY periodo ASC")?;
        let rows = stmt
            .query_map(params![tarjeta_id.to_string()], Self::row_to_pago)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn pagar_resumen_atomico(
        &self,
        tarjeta_id: Uuid,
        periodo: &str,
        monto_centavos: i64,
        fecha: NaiveDate,
        hoy: NaiveDate,
    ) -> Result<ConfirmacionPagoResumen, TarjetasError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // Regla 6: la tarjeta debe existir.
        let tarjeta = tx
            .query_row(
                "SELECT * FROM tarjetas WHERE id = ?1",
                params![tarjeta_id.to_string()],
                Self::row_to_tarjeta,
            )
            .optional()?
            .ok_or(TarjetasError::NotFound(tarjeta_id))?;

        if crate::models::parse_periodo(periodo).is_none() {
            return Err(TarjetasError::Integrity(
                "Período inválido: se esperaba el formato YYYY-MM".into(),
            ));
        }

        // «Resumen existente y cerrado»: no se paga un resumen que todavía no
        // abrió ni el que sigue abierto. Pagar el abierto dejaría impagables las
        // cuotas que entren después en ese mismo período, porque
        // UNIQUE(tarjeta, período) bloquea un segundo pago (FR-T06).
        let abierto = periodo_de_consumo(hoy, tarjeta.dia_corte);
        if periodo > abierto.as_str() {
            return Err(TarjetasError::Integrity(format!(
                "El período {periodo} todavía no tiene resumen"
            )));
        }
        if periodo == abierto.as_str() {
            return Err(TarjetasError::Integrity(format!(
                "El resumen {periodo} todavía está abierto: se paga después del corte"
            )));
        }

        // No pagado: idempotencia por (tarjeta, período), sin efectos.
        let ya_pagado = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM tarjeta_pagos WHERE tarjeta_id = ?1 AND periodo = ?2)",
            params![tarjeta_id.to_string(), periodo],
            |row| row.get::<_, i64>(0),
        )? != 0;
        if ya_pagado {
            return Err(TarjetasError::Integrity(format!(
                "El período {periodo} ya tiene un pago registrado"
            )));
        }

        // El total se calcula dentro de la misma transacción (FR-T05/T06).
        let consumos = tx
            .prepare(
                "SELECT * FROM tarjeta_consumos WHERE tarjeta_id = ?1 ORDER BY fecha ASC, creado_en ASC",
            )?
            .query_map(params![tarjeta_id.to_string()], Self::row_to_consumo)?
            .collect::<Result<Vec<_>, _>>()?;
        let saldo_anterior = match periodo_anterior(periodo) {
            Some(anterior) => tx
                .query_row(
                    "SELECT saldo_impago_centavos FROM tarjeta_pagos WHERE tarjeta_id = ?1 AND periodo = ?2",
                    params![tarjeta_id.to_string(), anterior],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?
                .unwrap_or(0),
            None => 0,
        };
        let resumen = calcular_resumen(&tarjeta, periodo, &consumos, saldo_anterior, None, hoy)
            .ok_or_else(|| {
                TarjetasError::Integrity("Período inválido: se esperaba el formato YYYY-MM".into())
            })?;

        if resumen.total_centavos <= 0 {
            return Err(TarjetasError::Integrity(format!(
                "El resumen {periodo} está vacío: no hay nada que pagar"
            )));
        }
        if monto_centavos <= 0 {
            return Err(TarjetasError::Integrity(
                "El monto debe ser mayor que cero".into(),
            ));
        }
        if monto_centavos > resumen.total_centavos {
            return Err(TarjetasError::Integrity(format!(
                "El monto supera el total del resumen de {} ({})",
                nombre_periodo(periodo),
                formatear_monto_centavos(resumen.total_centavos)
            )));
        }

        // C1/FR-T06: el pago es el único gasto de caja de la tarjeta.
        let movimiento = Movement::new(
            MovementType::Gasto,
            monto_centavos,
            format!("Pago tarjeta {} {}", tarjeta.nombre, periodo),
            fecha,
            MovementOrigin::Formulario,
        )
        .map_err(|e| TarjetasError::Integrity(e.to_string()))?;
        Self::insertar_movimiento(&tx, &movimiento)?;

        let pago = PagoResumen {
            id: Uuid::new_v4(),
            tarjeta_id,
            periodo: periodo.to_string(),
            total_resumen_centavos: resumen.total_centavos,
            monto_centavos,
            saldo_impago_centavos: resumen.total_centavos - monto_centavos,
            fecha,
            movimiento_id: movimiento.id,
            creado_en: Local::now(),
        };
        tx.execute(
            r#"
            INSERT INTO tarjeta_pagos (
                id, tarjeta_id, periodo, total_resumen_centavos, monto_centavos,
                saldo_impago_centavos, fecha, movimiento_id, creado_en
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                pago.id.to_string(),
                pago.tarjeta_id.to_string(),
                pago.periodo,
                pago.total_resumen_centavos,
                pago.monto_centavos,
                pago.saldo_impago_centavos,
                pago.fecha.format("%Y-%m-%d").to_string(),
                pago.movimiento_id.to_string(),
                pago.creado_en.to_rfc3339(),
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                TarjetasError::Integrity(format!(
                    "El período {periodo} ya tiene un pago registrado"
                ))
            }
            other => TarjetasError::Database(other),
        })?;

        tx.commit()?;
        Ok(ConfirmacionPagoResumen { pago, movimiento })
    }

    fn migrate(&self) -> Result<(), TarjetasError> {
        self.init_schema()?;
        let mut conn = self.conn.lock().unwrap();
        // 007 (rediseño B, S9): una base 006 no tiene `ultimos4` ni `color`.
        // ADD COLUMN no es idempotente, así que se decide por la existencia
        // de cada columna (una instalación nueva ya las trae del CREATE).
        let tx = conn.transaction()?;
        let tiene = |col: &str| -> Result<bool, rusqlite::Error> {
            tx.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('tarjetas') WHERE name = ?1",
                [col],
                |row| row.get::<_, i64>(0),
            )
            .map(|n| n > 0)
        };
        if !tiene("ultimos4")? {
            tx.execute_batch(
                "ALTER TABLE tarjetas ADD COLUMN ultimos4 TEXT \
                 CHECK(ultimos4 IS NULL OR (length(ultimos4) = 4 AND ultimos4 GLOB '[0-9][0-9][0-9][0-9]'));",
            )?;
        }
        if !tiene("color")? {
            tx.execute_batch(
                "ALTER TABLE tarjetas ADD COLUMN color TEXT NOT NULL DEFAULT 'grafito' \
                 CHECK(color IN ('grafito', 'azul', 'porcelana'));",
            )?;
        }
        // 009 (colores reales, S3): el CHECK de `color` no se puede ampliar sin
        // reconstruir la tabla, y borrarla dispararía el borrado en cascada de
        // compras y pagos. Columna nueva `tono` con la lista ampliada; el color
        // actual se copia una sola vez, al crearla.
        if !tiene("tono")? {
            tx.execute_batch(
                "ALTER TABLE tarjetas ADD COLUMN tono TEXT NOT NULL DEFAULT 'grafito'                  CHECK(tono IN ('grafito', 'azul', 'porcelana', 'morado', 'rojo', 'verde', 'marino', 'negro', 'dorado', 'plateado', 'naranja', 'fucsia'));                  UPDATE tarjetas SET tono = color;",
            )?;
        }
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 9 {
            tx.execute("PRAGMA user_version = 9", [])?;
        }
        tx.commit()?;
        Ok(())
    }
}
