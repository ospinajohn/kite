//! Configuración clave/valor persistida (feature 003): por ahora `dia_corte`.
//! Mismo patrón que los storage de movimientos y compromisos: schema inline +
//! migrate con `PRAGMA user_version`.

use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Violación de integridad: {0}")]
    Integrity(String),
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("Error de migración: {0}")]
    Migration(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngresoRecurrente {
    pub id: String,
    pub concepto: String,
    pub monto_centavos: i64,
    pub frecuencia: String,
    pub dia_1: u32,
    pub dia_2: Option<u32>,
    pub ultimo_periodo_confirmado: Option<String>,
}

pub trait ConfigPort: Send + Sync {
    /// Valor persistido de una clave, o `None` si no existe.
    fn get(&self, clave: &str) -> Result<Option<String>, ConfigError>;
    /// Crea o actualiza la clave (upsert: una sola fila por clave).
    fn set(&self, clave: &str, valor: &str) -> Result<(), ConfigError>;
    fn list_ingresos_recurrentes(&self) -> Result<Vec<IngresoRecurrente>, ConfigError> {
        Ok(vec![])
    }
    fn add_ingreso_recurrente(&self, _item: &IngresoRecurrente) -> Result<(), ConfigError> {
        Ok(())
    }
    fn delete_ingreso_recurrente(&self, _id: &str) -> Result<(), ConfigError> {
        Ok(())
    }
    fn mark_ingreso_recurrente_confirmado(
        &self,
        _id: &str,
        _periodo_key: &str,
    ) -> Result<(), ConfigError> {
        Ok(())
    }
    /// Borra todos los registros de datos del usuario conservando el esquema y la configuración.
    fn reset_user_data(&self) -> Result<(), ConfigError> {
        Ok(())
    }
    fn migrate(&self) -> Result<(), ConfigError>;
}

pub struct SqliteConfigStorage {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteConfigStorage {
    pub fn new(db_path: &Path) -> Result<Self, ConfigError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn init_schema(&self) -> Result<(), ConfigError> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS configuracion (
                clave TEXT PRIMARY KEY,
                valor TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ingresos_recurrentes (
                id TEXT PRIMARY KEY,
                concepto TEXT NOT NULL,
                monto_centavos INTEGER NOT NULL CHECK (monto_centavos > 0),
                frecuencia TEXT NOT NULL CHECK (frecuencia IN ('quincenal', 'mensual')),
                dia_1 INTEGER NOT NULL CHECK (dia_1 BETWEEN 1 AND 31),
                dia_2 INTEGER CHECK (dia_2 IS NULL OR (dia_2 BETWEEN 1 AND 31)),
                ultimo_periodo_confirmado TEXT
            );
            "#,
        )?;
        Ok(())
    }
}

impl ConfigPort for SqliteConfigStorage {
    fn get(&self, clave: &str) -> Result<Option<String>, ConfigError> {
        let conn = self.conn.lock().unwrap();
        let valor = conn
            .query_row(
                "SELECT valor FROM configuracion WHERE clave = ?1",
                params![clave],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(valor)
    }

    fn set(&self, clave: &str, valor: &str) -> Result<(), ConfigError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"
            INSERT INTO configuracion (clave, valor) VALUES (?1, ?2)
            ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor
            "#,
            params![clave, valor],
        )?;
        Ok(())
    }

    fn list_ingresos_recurrentes(&self) -> Result<Vec<IngresoRecurrente>, ConfigError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, concepto, monto_centavos, frecuencia, dia_1, dia_2, ultimo_periodo_confirmado
             FROM ingresos_recurrentes ORDER BY dia_1 ASC, concepto ASC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(IngresoRecurrente {
                    id: row.get(0)?,
                    concepto: row.get(1)?,
                    monto_centavos: row.get(2)?,
                    frecuencia: row.get(3)?,
                    dia_1: row.get(4)?,
                    dia_2: row.get(5)?,
                    ultimo_periodo_confirmado: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn add_ingreso_recurrente(&self, item: &IngresoRecurrente) -> Result<(), ConfigError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO ingresos_recurrentes (id, concepto, monto_centavos, frecuencia, dia_1, dia_2, ultimo_periodo_confirmado)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id,
                item.concepto,
                item.monto_centavos,
                item.frecuencia,
                item.dia_1,
                item.dia_2,
                item.ultimo_periodo_confirmado
            ],
        )?;
        Ok(())
    }

    fn delete_ingreso_recurrente(&self, id: &str) -> Result<(), ConfigError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM ingresos_recurrentes WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    fn mark_ingreso_recurrente_confirmado(
        &self,
        id: &str,
        periodo_key: &str,
    ) -> Result<(), ConfigError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE ingresos_recurrentes SET ultimo_periodo_confirmado = ?2 WHERE id = ?1",
            params![id, periodo_key],
        )?;
        Ok(())
    }

    fn reset_user_data(&self) -> Result<(), ConfigError> {
        let mut conn = self.conn.lock().unwrap();
        let tablas = [
            "tarjeta_pagos",
            "tarjeta_consumos",
            "tarjetas",
            "compromisos_pagos",
            "compromisos",
            "gastos_programados",
            "ingresos_recurrentes",
            "deseos",
            "movements",
            "metas",
        ];
        let tx = conn.transaction()?;
        for tabla in tablas {
            let existe: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                params![tabla],
                |row| row.get(0),
            )?;
            if existe {
                tx.execute(&format!("DELETE FROM {tabla}"), [])?;
            }
        }
        // Los gastos del celular siguen en la hoja: si se borraran sus ID,
        // volverían a entrar. Se vacían sus datos y se descarta lo pendiente.
        let hay_bandeja: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'bandeja_celular')",
            [],
            |row| row.get(0),
        )?;
        if hay_bandeja {
            tx.execute_batch(
                "UPDATE bandeja_celular SET estado = 'descartado', sincronizado = 0
                 WHERE estado = 'pendiente';
                 UPDATE bandeja_celular SET detalle = '', monto_centavos = 1;",
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn migrate(&self) -> Result<(), ConfigError> {
        // init_schema toma y suelta el lock antes de volver a tomarlo aquí:
        // nunca se llama a un método que toma el lock dentro de otro que ya lo tiene.
        self.init_schema()?;
        let conn = self.conn.lock().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 3 {
            conn.execute("PRAGMA user_version = 3", [])?;
        }
        Ok(())
    }
}
