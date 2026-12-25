use crate::bandeja::domain::{EstadoPendiente, GastoCelular};
use crate::bandeja::port::{BandejaError, BandejaPort};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

pub struct SqliteBandejaStorage {
    conn: Mutex<Connection>,
}

impl SqliteBandejaStorage {
    pub fn new(db_path: &Path) -> Result<Self, BandejaError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Migración 012 (migrations/012_bandeja_celular.sql): solo crea la tabla
    /// si falta. Sube `user_version` a 12 sin bajarlo nunca. Corre la última.
    pub fn migrate(&self) -> Result<(), BandejaError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute_batch(
            r#"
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
            "#,
        )?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 12 {
            tx.execute_batch("PRAGMA user_version = 12;")?;
        }
        tx.commit()?;
        Ok(())
    }
}

impl BandejaPort for SqliteBandejaStorage {
    fn list_pendientes(&self) -> Result<Vec<GastoCelular>, BandejaError> {
        let conn = self.conn.lock().unwrap();
        let mut st = conn.prepare(
            "SELECT id, fecha, monto_centavos, detalle, origen FROM bandeja_celular
             WHERE estado = 'pendiente' ORDER BY fecha DESC, rowid DESC",
        )?;
        let filas = st.query_map([], |r| {
            Ok(GastoCelular {
                id: r.get(0)?,
                fecha: r.get(1)?,
                monto_centavos: r.get(2)?,
                detalle: r.get(3)?,
                origen: r.get(4)?,
            })
        })?;
        Ok(filas.collect::<Result<_, _>>()?)
    }

    fn guardar_nuevos(&self, gastos: &[GastoCelular]) -> Result<usize, BandejaError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut nuevos = 0;
        for g in gastos {
            nuevos += tx.execute(
                "INSERT INTO bandeja_celular (id, fecha, monto_centavos, detalle, origen)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO NOTHING",
                params![g.id, g.fecha, g.monto_centavos, g.detalle, g.origen],
            )?;
        }
        tx.commit()?;
        Ok(nuevos)
    }

    fn cerrar(&self, id: &str, estado: EstadoPendiente) -> Result<bool, BandejaError> {
        let conn = self.conn.lock().unwrap();
        let filas = conn.execute(
            "UPDATE bandeja_celular SET estado = ?2, sincronizado = 0
             WHERE id = ?1 AND estado = 'pendiente'",
            params![id, estado.as_str()],
        )?;
        Ok(filas == 1)
    }

    fn reabrir(&self, id: &str) -> Result<(), BandejaError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE bandeja_celular SET estado = 'pendiente', sincronizado = 0 WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    fn sin_sincronizar(&self) -> Result<Vec<(String, EstadoPendiente)>, BandejaError> {
        let conn = self.conn.lock().unwrap();
        let mut st = conn.prepare(
            "SELECT id, estado = 'importado' FROM bandeja_celular
             WHERE estado <> 'pendiente' AND sincronizado = 0 ORDER BY id",
        )?;
        let filas = st.query_map([], |r| {
            let estado = if r.get(1)? {
                EstadoPendiente::Importado
            } else {
                EstadoPendiente::Descartado
            };
            Ok((r.get(0)?, estado))
        })?;
        Ok(filas.collect::<Result<_, _>>()?)
    }

    fn marcar_sincronizados(
        &self,
        marcas: &[(String, EstadoPendiente)],
    ) -> Result<(), BandejaError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        for (id, estado) in marcas {
            // El estado en el WHERE evita dar por avisado uno que cambió
            // mientras el envío estaba en camino.
            tx.execute(
                "UPDATE bandeja_celular SET sincronizado = 1 WHERE id = ?1 AND estado = ?2",
                params![id, estado.as_str()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
