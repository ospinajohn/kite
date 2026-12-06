use crate::deseos::domain::{Deseo, Direccion, EstadoDeseo};
use crate::deseos::port::{DeseosError, DeseosPort};
use chrono::{DateTime, Local};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct SqliteDeseosStorage {
    conn: Arc<Mutex<Connection>>,
}

const COLUMNAS: &str =
    "id, nombre, precio_centavos, nota, orden, estado, creado_en, actualizado_en, cerrado_en";

impl SqliteDeseosStorage {
    pub fn new(db_path: &Path) -> Result<Self, DeseosError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Migración 010 (migrations/010_deseos.sql): solo crea la tabla `deseos`
    /// si falta; no toca ninguna otra. Sube `user_version` a 10 sin bajarlo
    /// nunca. Corre después de tarjetas (009) al arrancar.
    pub fn migrate(&self) -> Result<(), DeseosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute_batch(
            r#"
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
            "#,
        )?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 10 {
            tx.execute_batch("PRAGMA user_version = 10;")?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn fecha(texto: &str) -> Result<DateTime<Local>, DeseosError> {
    DateTime::parse_from_rfc3339(texto)
        .map(|f| f.with_timezone(&Local))
        .map_err(|_| DeseosError::Integrity(format!("fecha inválida: {texto}")))
}

fn fila_a_deseo(row: &Row) -> Result<Deseo, DeseosError> {
    let id: String = row.get("id")?;
    let estado: String = row.get("estado")?;
    let cerrado: Option<String> = row.get("cerrado_en")?;
    Ok(Deseo {
        id: Uuid::parse_str(&id).map_err(|_| DeseosError::Integrity("id inválido".into()))?,
        nombre: row.get("nombre")?,
        precio_centavos: row.get("precio_centavos")?,
        nota: row.get("nota")?,
        orden: row.get("orden")?,
        estado: EstadoDeseo::desde_str(&estado)
            .ok_or_else(|| DeseosError::Integrity(format!("estado inválido: {estado}")))?,
        creado_en: fecha(&row.get::<_, String>("creado_en")?)?,
        actualizado_en: fecha(&row.get::<_, String>("actualizado_en")?)?,
        cerrado_en: cerrado.as_deref().map(fecha).transpose()?,
    })
}

fn obtener_en(conn: &Connection, id: Uuid) -> Result<Option<Deseo>, DeseosError> {
    let mut st = conn.prepare(&format!("SELECT {COLUMNAS} FROM deseos WHERE id = ?1"))?;
    let mut rows = st.query(params![id.to_string()])?;
    match rows.next()? {
        Some(row) => Ok(Some(fila_a_deseo(row)?)),
        None => Ok(None),
    }
}

/// El deseo existe y sigue en la lista; si no, el error que corresponde.
fn activo_en(conn: &Connection, id: Uuid) -> Result<Deseo, DeseosError> {
    let deseo = obtener_en(conn, id)?.ok_or(DeseosError::NotFound(id))?;
    if deseo.estado != EstadoDeseo::Activo {
        return Err(DeseosError::Cerrado(id));
    }
    Ok(deseo)
}

impl DeseosPort for SqliteDeseosStorage {
    fn insertar(&self, deseo: Deseo) -> Result<Deseo, DeseosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let orden: i64 =
            tx.query_row("SELECT COALESCE(MAX(orden), 0) + 1 FROM deseos", [], |r| {
                r.get(0)
            })?;
        tx.execute(
            &format!("INSERT INTO deseos ({COLUMNAS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
            params![
                deseo.id.to_string(),
                deseo.nombre,
                deseo.precio_centavos,
                deseo.nota,
                orden,
                deseo.estado.as_str(),
                deseo.creado_en.to_rfc3339(),
                deseo.actualizado_en.to_rfc3339(),
                deseo.cerrado_en.map(|f| f.to_rfc3339()),
            ],
        )?;
        tx.commit()?;
        Ok(Deseo { orden, ..deseo })
    }

    fn actualizar_datos(&self, deseo: &Deseo) -> Result<(), DeseosError> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE deseos SET nombre = ?2, precio_centavos = ?3, nota = ?4, actualizado_en = ?5 WHERE id = ?1",
            params![
                deseo.id.to_string(),
                deseo.nombre,
                deseo.precio_centavos,
                deseo.nota,
                deseo.actualizado_en.to_rfc3339(),
            ],
        )?;
        if n == 0 {
            return Err(DeseosError::NotFound(deseo.id));
        }
        Ok(())
    }

    fn obtener(&self, id: Uuid) -> Result<Option<Deseo>, DeseosError> {
        let conn = self.conn.lock().unwrap();
        obtener_en(&conn, id)
    }

    fn listar_activos(&self) -> Result<Vec<Deseo>, DeseosError> {
        let conn = self.conn.lock().unwrap();
        let mut st = conn.prepare(&format!(
            "SELECT {COLUMNAS} FROM deseos WHERE estado = 'activo' ORDER BY orden, creado_en"
        ))?;
        let mut rows = st.query([])?;
        let mut deseos = Vec::new();
        while let Some(row) = rows.next()? {
            deseos.push(fila_a_deseo(row)?);
        }
        Ok(deseos)
    }

    fn mover(&self, id: Uuid, direccion: Direccion) -> Result<(), DeseosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let deseo = activo_en(&tx, id)?;
        let sql = match direccion {
            Direccion::Arriba => {
                "SELECT id, orden FROM deseos WHERE estado = 'activo' AND orden < ?1 ORDER BY orden DESC LIMIT 1"
            }
            Direccion::Abajo => {
                "SELECT id, orden FROM deseos WHERE estado = 'activo' AND orden > ?1 ORDER BY orden ASC LIMIT 1"
            }
        };
        let vecino: Option<(String, i64)> = tx
            .query_row(sql, params![deseo.orden], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        if let Some((vecino_id, vecino_orden)) = vecino {
            tx.execute(
                "UPDATE deseos SET orden = ?2 WHERE id = ?1",
                params![id.to_string(), vecino_orden],
            )?;
            tx.execute(
                "UPDATE deseos SET orden = ?2 WHERE id = ?1",
                params![vecino_id, deseo.orden],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn cerrar(
        &self,
        id: Uuid,
        estado: EstadoDeseo,
        ahora: DateTime<Local>,
    ) -> Result<Deseo, DeseosError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let deseo = activo_en(&tx, id)?;
        tx.execute(
            "UPDATE deseos SET estado = ?2, cerrado_en = ?3, actualizado_en = ?3 WHERE id = ?1",
            params![id.to_string(), estado.as_str(), ahora.to_rfc3339()],
        )?;
        tx.commit()?;
        Ok(Deseo {
            estado,
            cerrado_en: Some(ahora),
            actualizado_en: ahora,
            ..deseo
        })
    }

    fn eliminar(&self, id: Uuid) -> Result<(), DeseosError> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute("DELETE FROM deseos WHERE id = ?1", params![id.to_string()])?;
        if n == 0 {
            return Err(DeseosError::NotFound(id));
        }
        Ok(())
    }

    fn total_descartado_en_anio(&self, anio: i32) -> Result<i64, DeseosError> {
        let conn = self.conn.lock().unwrap();
        let total: i64 = conn.query_row(
            "SELECT COALESCE(SUM(precio_centavos), 0) FROM deseos
             WHERE estado = 'descartado' AND substr(cerrado_en, 1, 4) = ?1",
            params![format!("{anio:04}")],
            |r| r.get(0),
        )?;
        Ok(total)
    }
}
