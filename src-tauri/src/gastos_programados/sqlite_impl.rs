use crate::gastos_programados::port::{
    ConfirmacionGasto, GastosProgramadosError, GastosProgramadosPort,
};
use crate::models::{
    EstadoGasto, GastoProgramado, GastoProgramadoFila, Movement, MovementOrigin, MovementType,
};
use chrono::{DateTime, Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct SqliteGastosProgramadosStorage {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteGastosProgramadosStorage {
    pub fn new(db_path: &Path) -> Result<Self, GastosProgramadosError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Replica el DDL de migrations/005_gastos_programados.sql (igual que en
    /// compromisos: las migraciones no se aplican solas en runtime).
    fn init_schema(&self) -> Result<(), GastosProgramadosError> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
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
            "#,
        )?;
        Ok(())
    }

    /// Mapea una fila al modelo. Igual que en compromisos: devuelve
    /// `rusqlite::Error` para funcionar con `query_row(...).optional()` y
    /// `query_map`; los errores de integridad viajan como `ToSqlConversionFailure`.
    fn row_to_gasto(row: &rusqlite::Row) -> Result<GastoProgramado, rusqlite::Error> {
        row_to_gasto_impl(row).map_err(|e: GastosProgramadosError| match e {
            GastosProgramadosError::Database(db) => db,
            other => rusqlite::Error::ToSqlConversionFailure(Box::new(other)),
        })
    }

    fn insertar_movimiento(
        tx: &rusqlite::Transaction<'_>,
        movimiento: &Movement,
    ) -> Result<(), GastosProgramadosError> {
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

    /// Lee el estado actual dentro de la transacción: NotFound si no existe.
    fn estado_en_tx(
        tx: &rusqlite::Transaction<'_>,
        id: Uuid,
    ) -> Result<EstadoGasto, GastosProgramadosError> {
        let estado_str: String = tx
            .query_row(
                "SELECT estado FROM gastos_programados WHERE id = ?1",
                params![id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(GastosProgramadosError::NotFound(id))?;
        match estado_str.as_str() {
            "pendiente" => Ok(EstadoGasto::Pendiente),
            "confirmado" => Ok(EstadoGasto::Confirmado),
            "descartado" => Ok(EstadoGasto::Descartado),
            _ => Err(GastosProgramadosError::Integrity(
                "estado de gasto programado inválido".into(),
            )),
        }
    }
}

fn row_to_gasto_impl(row: &rusqlite::Row) -> Result<GastoProgramado, GastosProgramadosError> {
    let id: Uuid = Uuid::parse_str(&row.get::<_, String>("id")?).map_err(|_| {
        GastosProgramadosError::Integrity("UUID de gasto programado inválido".into())
    })?;
    let concepto: String = row.get("concepto")?;
    let monto_centavos: i64 = row.get("monto_centavos")?;
    let fecha = parse_fecha(&row.get::<_, String>("fecha")?)?;
    let estado_str: String = row.get("estado")?;
    let estado = match estado_str.as_str() {
        "pendiente" => EstadoGasto::Pendiente,
        "confirmado" => EstadoGasto::Confirmado,
        "descartado" => EstadoGasto::Descartado,
        _ => {
            return Err(GastosProgramadosError::Integrity(
                "estado de gasto programado inválido".into(),
            ))
        }
    };
    let movimiento_id: Option<String> = row.get("movimiento_id")?;
    let movimiento_id = movimiento_id
        .map(|s| Uuid::parse_str(&s))
        .transpose()
        .map_err(|_| GastosProgramadosError::Integrity("UUID de movimiento inválido".into()))?;
    Ok(GastoProgramado::desde_fila(GastoProgramadoFila {
        id,
        concepto,
        monto_centavos,
        fecha,
        estado,
        movimiento_id,
        creado_en: parse_timestamp(&row.get::<_, String>("creado_en")?)?,
        actualizado_en: parse_timestamp(&row.get::<_, String>("actualizado_en")?)?,
    }))
}

impl GastosProgramadosPort for SqliteGastosProgramadosStorage {
    fn save(&self, gasto: GastoProgramado) -> Result<GastoProgramado, GastosProgramadosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            r#"
            INSERT INTO gastos_programados (
                id, concepto, monto_centavos, fecha, estado, movimiento_id, creado_en, actualizado_en
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                gasto.id.to_string(),
                gasto.concepto,
                gasto.monto_centavos,
                gasto.fecha.format("%Y-%m-%d").to_string(),
                gasto.estado.as_str(),
                gasto.movimiento_id.map(|id| id.to_string()),
                gasto.creado_en.to_rfc3339(),
                gasto.actualizado_en.to_rfc3339(),
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                GastosProgramadosError::Integrity(
                    "El gasto programado viola una regla de la base".into(),
                )
            }
            other => GastosProgramadosError::Database(other),
        })?;
        tx.commit()?;
        Ok(gasto)
    }

    fn update(&self, gasto: GastoProgramado) -> Result<GastoProgramado, GastosProgramadosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let affected = tx.execute(
            r#"
            UPDATE gastos_programados SET
                concepto = ?2, monto_centavos = ?3, fecha = ?4, estado = ?5,
                movimiento_id = ?6, actualizado_en = ?7
            WHERE id = ?1
            "#,
            params![
                gasto.id.to_string(),
                gasto.concepto,
                gasto.monto_centavos,
                gasto.fecha.format("%Y-%m-%d").to_string(),
                gasto.estado.as_str(),
                gasto.movimiento_id.map(|id| id.to_string()),
                gasto.actualizado_en.to_rfc3339(),
            ],
        )?;
        if affected == 0 {
            return Err(GastosProgramadosError::NotFound(gasto.id));
        }
        tx.commit()?;
        Ok(gasto)
    }

    fn get_by_id(&self, id: Uuid) -> Result<Option<GastoProgramado>, GastosProgramadosError> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT * FROM gastos_programados WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_gasto,
            )
            .optional()?;
        Ok(row)
    }

    fn list_pendientes(&self) -> Result<Vec<GastoProgramado>, GastosProgramadosError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT * FROM gastos_programados WHERE estado = 'pendiente' ORDER BY fecha ASC, creado_en ASC",
        )?;
        let rows = stmt
            .query_map([], Self::row_to_gasto)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn list_por_estado(
        &self,
        estado: EstadoGasto,
    ) -> Result<Vec<GastoProgramado>, GastosProgramadosError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT * FROM gastos_programados WHERE estado = ?1 ORDER BY fecha ASC, creado_en ASC",
        )?;
        let rows = stmt
            .query_map(params![estado.as_str()], Self::row_to_gasto)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn confirmar_gasto_atomico(
        &self,
        id: Uuid,
        movimiento: Movement,
    ) -> Result<ConfirmacionGasto, GastosProgramadosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // La confirmación solo procede desde pendiente (FR-G03/C7): confirmar
        // tarde un atrasado sí; reconfirmar o confirmar un descartado, no.
        match Self::estado_en_tx(&tx, id)? {
            EstadoGasto::Pendiente => {}
            EstadoGasto::Confirmado => {
                return Err(GastosProgramadosError::Integrity(
                    "El gasto programado ya fue confirmado".into(),
                ))
            }
            EstadoGasto::Descartado => {
                return Err(GastosProgramadosError::Integrity(
                    "El gasto programado ya fue descartado".into(),
                ))
            }
        }

        Self::insertar_movimiento(&tx, &movimiento)?;

        let affected = tx.execute(
            "UPDATE gastos_programados SET estado = 'confirmado', movimiento_id = ?2, actualizado_en = ?3 WHERE id = ?1",
            params![
                id.to_string(),
                movimiento.id.to_string(),
                Local::now().to_rfc3339(),
            ],
        )?;
        if affected == 0 {
            return Err(GastosProgramadosError::NotFound(id));
        }

        // Recarga dentro de la misma transacción: get_by_id tomaría el mismo
        // lock (deadlock), igual que en set_estado de compromisos.
        let recargado = tx
            .query_row(
                "SELECT * FROM gastos_programados WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_gasto,
            )
            .optional()?
            .ok_or(GastosProgramadosError::NotFound(id))?;
        tx.commit()?;
        Ok(ConfirmacionGasto {
            gasto: recargado,
            movimiento,
        })
    }

    fn descartar(&self, id: Uuid) -> Result<GastoProgramado, GastosProgramadosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // FR-G06: solo desde pendiente.
        match Self::estado_en_tx(&tx, id)? {
            EstadoGasto::Pendiente => {}
            EstadoGasto::Confirmado | EstadoGasto::Descartado => {
                return Err(GastosProgramadosError::Integrity(
                    "Solo se puede descartar un gasto programado pendiente".into(),
                ))
            }
        }

        let affected = tx.execute(
            "UPDATE gastos_programados SET estado = 'descartado', actualizado_en = ?2 WHERE id = ?1",
            params![id.to_string(), Local::now().to_rfc3339()],
        )?;
        if affected == 0 {
            return Err(GastosProgramadosError::NotFound(id));
        }

        let recargado = tx
            .query_row(
                "SELECT * FROM gastos_programados WHERE id = ?1",
                params![id.to_string()],
                Self::row_to_gasto,
            )
            .optional()?
            .ok_or(GastosProgramadosError::NotFound(id))?;
        tx.commit()?;
        Ok(recargado)
    }

    fn migrate(&self) -> Result<(), GastosProgramadosError> {
        self.init_schema()?;
        let conn = self.conn.lock().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 5 {
            conn.execute("PRAGMA user_version = 5", [])?;
        }
        Ok(())
    }
}

fn parse_fecha(s: &str) -> Result<NaiveDate, GastosProgramadosError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| GastosProgramadosError::Integrity(format!("Fecha inválida: {s}")))
}

fn parse_timestamp(s: &str) -> Result<DateTime<Local>, GastosProgramadosError> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Local))
        .map_err(|_| GastosProgramadosError::Integrity(format!("Timestamp inválido: {s}")))
}
