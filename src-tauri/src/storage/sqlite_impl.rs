use crate::models::{CategoriaMovimiento, Movement, MovementOrigin, MovementType, PeriodSummary};
use crate::storage::port::{StorageError, StoragePort};
use chrono::{DateTime, Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub struct SqliteStorage {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteStorage {
    pub fn new(db_path: &Path) -> Result<Self, StorageError> {
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn row_to_movement(row: &rusqlite::Row) -> Result<Movement, rusqlite::Error> {
        let tipo_str: String = row.get("tipo")?;
        let origen_str: String = row.get("origen")?;
        let creado_en_str: String = row.get("creado_en")?;
        let actualizado_en_str: String = row.get("actualizado_en")?;

        let meta_id: Option<String> = row.get("meta_id")?;

        Ok(Movement {
            id: Uuid::parse_str(&row.get::<_, String>("id")?).map_err(|_| {
                rusqlite::Error::InvalidColumnType(0, "id".into(), rusqlite::types::Type::Text)
            })?,
            tipo: Self::parse_movement_type(&tipo_str)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            monto_centavos: row.get("monto_centavos")?,
            concepto: row.get("concepto")?,
            fecha: NaiveDate::parse_from_str(&row.get::<_, String>("fecha")?, "%Y-%m-%d").map_err(
                |_| {
                    rusqlite::Error::InvalidColumnType(
                        0,
                        "fecha".into(),
                        rusqlite::types::Type::Text,
                    )
                },
            )?,
            origen: Self::parse_origin(&origen_str)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            meta_id: meta_id
                .map(|s| Uuid::parse_str(&s))
                .transpose()
                .map_err(|_| {
                    rusqlite::Error::InvalidColumnType(
                        0,
                        "meta_id".into(),
                        rusqlite::types::Type::Text,
                    )
                })?,
            categoria: row
                .get::<_, Option<String>>("categoria")?
                .map(|c| CategoriaMovimiento::parse(&c))
                .transpose()
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
            creado_en: DateTime::parse_from_rfc3339(&creado_en_str)
                .map_err(|_| {
                    rusqlite::Error::InvalidColumnType(
                        0,
                        "creado_en".into(),
                        rusqlite::types::Type::Text,
                    )
                })?
                .with_timezone(&Local),
            actualizado_en: DateTime::parse_from_rfc3339(&actualizado_en_str)
                .map_err(|_| {
                    rusqlite::Error::InvalidColumnType(
                        0,
                        "actualizado_en".into(),
                        rusqlite::types::Type::Text,
                    )
                })?
                .with_timezone(&Local),
        })
    }

    fn row_to_movement_storage(&self, row: &rusqlite::Row) -> Result<Movement, StorageError> {
        let tipo_str: String = row.get("tipo").map_err(StorageError::Database)?;
        let origen_str: String = row.get("origen").map_err(StorageError::Database)?;
        let creado_en_str: String = row.get("creado_en").map_err(StorageError::Database)?;
        let actualizado_en_str: String =
            row.get("actualizado_en").map_err(StorageError::Database)?;

        let meta_id: Option<String> = row.get("meta_id").map_err(StorageError::Database)?;

        Ok(Movement {
            id: Uuid::parse_str(&row.get::<_, String>("id").map_err(StorageError::Database)?)
                .map_err(|_| StorageError::Integrity("Invalid UUID".into()))?,
            tipo: Self::parse_movement_type(&tipo_str)?,
            monto_centavos: row.get("monto_centavos").map_err(StorageError::Database)?,
            concepto: row.get("concepto").map_err(StorageError::Database)?,
            fecha: NaiveDate::parse_from_str(
                &row.get::<_, String>("fecha")
                    .map_err(StorageError::Database)?,
                "%Y-%m-%d",
            )
            .map_err(|_| StorageError::Integrity("Invalid date format".into()))?,
            origen: Self::parse_origin(&origen_str)?,
            meta_id: meta_id
                .map(|s| Uuid::parse_str(&s))
                .transpose()
                .map_err(|_| StorageError::Integrity("Invalid meta_id".into()))?,
            categoria: row
                .get::<_, Option<String>>("categoria")
                .map_err(StorageError::Database)?
                .map(|c| CategoriaMovimiento::parse(&c))
                .transpose()
                .map_err(|_| StorageError::Integrity("Invalid categoria".into()))?,
            creado_en: DateTime::parse_from_rfc3339(&creado_en_str)
                .map_err(|_| StorageError::Integrity("Invalid created_at format".into()))?
                .with_timezone(&Local),
            actualizado_en: DateTime::parse_from_rfc3339(&actualizado_en_str)
                .map_err(|_| StorageError::Integrity("Invalid updated_at format".into()))?
                .with_timezone(&Local),
        })
    }
}

impl StoragePort for SqliteStorage {
    fn save(&self, movement: Movement) -> Result<Movement, StorageError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let id_str = movement.id.to_string();
        let tipo_str = Self::map_movement_type(movement.tipo);
        let origen_str = Self::map_origin(movement.origen);
        let fecha_str = movement.fecha.format("%Y-%m-%d").to_string();
        let creado_en_str = movement.creado_en.to_rfc3339();
        let actualizado_en_str = movement.actualizado_en.to_rfc3339();

        tx.execute(
            r#"
            INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en, categoria)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                id_str,
                tipo_str,
                movement.monto_centavos,
                movement.concepto,
                fecha_str,
                origen_str,
                movement.meta_id.map(|id| id.to_string()),
                creado_en_str,
                actualizado_en_str,
                movement.categoria.map(|c| c.as_str())
            ],
        )?;

        tx.commit()?;
        Ok(movement)
    }

    fn update(&self, movement: Movement) -> Result<Movement, StorageError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let tipo_str = Self::map_movement_type(movement.tipo);
        let fecha_str = movement.fecha.format("%Y-%m-%d").to_string();
        let actualizado_en_str = movement.actualizado_en.to_rfc3339();

        let rows = tx.execute(
            r#"
            UPDATE movements
            SET monto_centavos = ?1, concepto = ?2, fecha = ?3, actualizado_en = ?4, categoria = ?7
            WHERE id = ?5 AND tipo = ?6
            "#,
            params![
                movement.monto_centavos,
                movement.concepto,
                fecha_str,
                actualizado_en_str,
                movement.id.to_string(),
                tipo_str,
                movement.categoria.map(|c| c.as_str())
            ],
        )?;

        if rows == 0 {
            return Err(StorageError::NotFound(movement.id));
        }

        tx.commit()?;
        Ok(movement)
    }

    fn delete(&self, id: Uuid) -> Result<bool, StorageError> {
        let conn = self.conn.lock().unwrap();
        let rows = conn.execute(
            "DELETE FROM movements WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(rows > 0)
    }

    fn get_by_id(&self, id: Uuid) -> Result<Option<Movement>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT * FROM movements WHERE id = ?1")?;
        let movement = stmt
            .query_row(params![id.to_string()], |row| {
                self.row_to_movement_storage(row)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
            })
            .optional()?;
        Ok(movement)
    }

    fn query(
        &self,
        desde: Option<NaiveDate>,
        hasta: Option<NaiveDate>,
    ) -> Result<Vec<Movement>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from("SELECT * FROM movements");
        let mut params_vec = Vec::new();
        let mut conditions = Vec::new();

        if let Some(d) = desde {
            conditions.push("fecha >= ?".to_string());
            params_vec.push(d.format("%Y-%m-%d").to_string());
        }
        if let Some(h) = hasta {
            conditions.push("fecha <= ?".to_string());
            params_vec.push(h.format("%Y-%m-%d").to_string());
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY fecha DESC, creado_en DESC");

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();
        let rows = stmt.query_map(
            rusqlite::params_from_iter(param_refs),
            SqliteStorage::row_to_movement,
        )?;

        let mut movements = Vec::new();
        for row in rows {
            movements.push(row?);
        }
        Ok(movements)
    }

    fn summary(
        &self,
        desde: Option<NaiveDate>,
        hasta: Option<NaiveDate>,
    ) -> Result<PeriodSummary, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from(
            r#"
            SELECT
                COALESCE(SUM(CASE WHEN tipo = 'ingreso' THEN monto_centavos ELSE 0 END), 0) as ingresos,
                COALESCE(SUM(CASE WHEN tipo IN ('gasto','aporte') THEN monto_centavos ELSE 0 END), 0) as gastos
            FROM movements
            "#,
        );
        let mut params_vec = Vec::new();
        let mut conditions = Vec::new();

        if let Some(d) = desde {
            conditions.push("fecha >= ?".to_string());
            params_vec.push(d.format("%Y-%m-%d").to_string());
        }
        if let Some(h) = hasta {
            conditions.push("fecha <= ?".to_string());
            params_vec.push(h.format("%Y-%m-%d").to_string());
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();
        let (ingresos, gastos): (i64, i64) = stmt
            .query_row(rusqlite::params_from_iter(param_refs), |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;

        Ok(PeriodSummary::new(ingresos, gastos, desde, hasta))
    }

    fn migrate(&self) -> Result<(), StorageError> {
        let mut conn = self.conn.lock().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 4 {
            // PRAGMA foreign_keys debe estar OFF fuera de la transacción: al reconstruir
            // movements, compromisos_pagos referencia movements(id) y el DROP fallaría.
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let rebuild = (|| -> Result<(), StorageError> {
                let tx = conn.transaction()?;
                // Detectar si existe una tabla movements antigua (v1-v3) que reconstruir.
                let tiene_movements: bool = tx.query_row(
                    "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='movements'",
                    [],
                    |row| row.get(0),
                )?;
                if tiene_movements {
                    tx.execute_batch(
                        r#"
                        CREATE TABLE movements_new (
                            id TEXT PRIMARY KEY,
                            tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto','aporte')),
                            monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
                            concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
                            fecha TEXT NOT NULL,
                            origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
                            meta_id TEXT,
                            creado_en TEXT NOT NULL,
                            actualizado_en TEXT NOT NULL
                        );
                        INSERT INTO movements_new
                            (id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en)
                        SELECT id, tipo, monto_centavos, concepto, fecha, origen, NULL, creado_en, actualizado_en
                        FROM movements;
                        DROP TABLE movements;
                        ALTER TABLE movements_new RENAME TO movements;
                        CREATE INDEX idx_movements_fecha ON movements(fecha DESC, creado_en DESC);
                        CREATE INDEX idx_movements_tipo_fecha ON movements(tipo, fecha DESC);
                        "#,
                    )?;
                } else {
                    tx.execute_batch(
                        r#"
                        CREATE TABLE IF NOT EXISTS movements (
                            id TEXT PRIMARY KEY,
                            tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto','aporte')),
                            monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
                            concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
                            fecha TEXT NOT NULL,
                            origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
                            meta_id TEXT,
                            creado_en TEXT NOT NULL,
                            actualizado_en TEXT NOT NULL
                        );
                        CREATE INDEX IF NOT EXISTS idx_movements_fecha ON movements(fecha DESC, creado_en DESC);
                        CREATE INDEX IF NOT EXISTS idx_movements_tipo_fecha ON movements(tipo, fecha DESC);
                        "#,
                    )?;
                }
                tx.execute_batch(
                    r#"
                    CREATE TABLE IF NOT EXISTS metas (
                        id TEXT PRIMARY KEY,
                        nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
                        monto_objetivo_centavos INTEGER NOT NULL CHECK(monto_objetivo_centavos > 0),
                        fecha_objetivo TEXT,
                        estado TEXT NOT NULL CHECK(estado IN ('activa','completada','cancelada')),
                        creado_en TEXT NOT NULL,
                        actualizado_en TEXT NOT NULL
                    );
                    PRAGMA user_version = 4;
                    "#,
                )?;
                tx.commit()?;
                Ok(())
            })();
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
            rebuild?;
            // Integridad referencial tras el rebuild (compromisos_pagos → movements).
            let mut fk_stmt = conn.prepare("PRAGMA foreign_key_check")?;
            let rotas = fk_stmt
                .query_map([], |_| Ok(()))
                .map(|rows| rows.count())
                .unwrap_or(0);
            if rotas > 0 {
                return Err(StorageError::Migration(
                    "FKs rotas tras la migración 004".into(),
                ));
            }
        } else {
            // Ya en v4+: asegurar esquema idempotente.
            conn.execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS movements (
                    id TEXT PRIMARY KEY,
                    tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto','aporte')),
                    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
                    concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
                    fecha TEXT NOT NULL,
                    origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
                    meta_id TEXT,
                    creado_en TEXT NOT NULL,
                    actualizado_en TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_movements_fecha ON movements(fecha DESC, creado_en DESC);
                CREATE INDEX IF NOT EXISTS idx_movements_tipo_fecha ON movements(tipo, fecha DESC);
                CREATE TABLE IF NOT EXISTS metas (
                    id TEXT PRIMARY KEY,
                    nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
                    monto_objetivo_centavos INTEGER NOT NULL CHECK(monto_objetivo_centavos > 0),
                    fecha_objetivo TEXT,
                    estado TEXT NOT NULL CHECK(estado IN ('activa','completada','cancelada')),
                    creado_en TEXT NOT NULL,
                    actualizado_en TEXT NOT NULL
                );
                "#,
            )?;
        }

        // 008 (categorías, S3): `categoria` opcional con la lista fija. ADD
        // COLUMN no es idempotente: se decide por la existencia de la columna.
        let tx = conn.transaction()?;
        let tiene: i64 = tx.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('movements') WHERE name = 'categoria'",
            [],
            |row| row.get(0),
        )?;
        if tiene == 0 {
            // Una base nueva nace con la lista de la 011 y no necesita reconstruirse.
            tx.execute_batch(&format!(
                "ALTER TABLE movements ADD COLUMN categoria TEXT CHECK(categoria IS NULL OR \
                 categoria IN ({CATEGORIAS_SQL}));"
            ))?;
        }
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 8 {
            tx.execute("PRAGMA user_version = 8", [])?;
        }
        tx.commit()?;

        Self::migrar_011(&mut conn)?;
        Ok(())
    }
}

/// Claves de `CategoriaMovimiento` tal como las acepta el CHECK de
/// `movements.categoria` (011). Mantener en el mismo orden que el enum.
const CATEGORIAS_SQL: &str = "'alimentacion','restaurantes','transporte','vivienda',\
    'suscripciones','ropa','cuidado','salud','educacion','ocio','hogar','ingreso','otro'";

impl SqliteStorage {
    /// 011 (categorías ampliadas, S4-S5): el CHECK de `categoria` no se amplía
    /// sin reconstruir `movements`. Se decide por el esquema guardado, así que
    /// es idempotente. `compromisos_pagos`, los pagos de tarjeta y
    /// `gastos_programados` (`ON DELETE SET NULL`) apuntan a `movements(id)`:
    /// como en la 004, las llaves foráneas se apagan fuera de la transacción
    /// para que el DROP no toque esas filas, y se revisan al final.
    fn migrar_011(conn: &mut Connection) -> Result<(), StorageError> {
        let esquema: String = conn.query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'movements'",
            [],
            |row| row.get(0),
        )?;
        if !esquema.contains("'suscripciones'") {
            Self::respaldar_antes_de_011(conn)?;
            conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let rebuild = (|| -> Result<(), StorageError> {
                let tx = conn.transaction()?;
                tx.execute_batch(&format!(
                    r#"
                    CREATE TABLE movements_new (
                        id TEXT PRIMARY KEY,
                        tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto','aporte')),
                        monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
                        concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
                        fecha TEXT NOT NULL,
                        origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
                        meta_id TEXT,
                        creado_en TEXT NOT NULL,
                        actualizado_en TEXT NOT NULL,
                        categoria TEXT CHECK(categoria IS NULL OR categoria IN ({CATEGORIAS_SQL}))
                    );
                    INSERT INTO movements_new
                        (id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en, categoria)
                    SELECT id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en, categoria
                    FROM movements;
                    DROP TABLE movements;
                    ALTER TABLE movements_new RENAME TO movements;
                    CREATE INDEX idx_movements_fecha ON movements(fecha DESC, creado_en DESC);
                    CREATE INDEX idx_movements_tipo_fecha ON movements(tipo, fecha DESC);
                    "#
                ))?;
                tx.commit()?;
                Ok(())
            })();
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
            rebuild?;
            let rotas: i64 =
                conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                    row.get(0)
                })?;
            if rotas > 0 {
                return Err(StorageError::Migration(
                    "FKs rotas tras la migración 011".into(),
                ));
            }
        }
        // Los demás módulos solo suben la versión: ponerla en 11 aquí no los afecta.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 11 {
            conn.execute("PRAGMA user_version = 11", [])?;
        }
        Ok(())
    }

    /// Copia de la base antes de reconstruir (S5): `<nombre>-antes-de-011.db`
    /// junto al archivo. Si ya existe (un intento previo) se conserva la
    /// primera; una base en memoria no se copia.
    fn respaldar_antes_de_011(conn: &Connection) -> Result<(), StorageError> {
        let archivo: String = conn.query_row(
            "SELECT file FROM pragma_database_list WHERE name = 'main'",
            [],
            |row| row.get(0),
        )?;
        if archivo.is_empty() {
            return Ok(());
        }
        let ruta = Path::new(&archivo);
        let nombre = ruta.file_stem().and_then(|s| s.to_str()).unwrap_or("kite");
        let copia = ruta.with_file_name(format!("{nombre}-antes-de-011.db"));
        if copia.exists() {
            return Ok(());
        }
        conn.execute("VACUUM INTO ?1", [copia.to_string_lossy()])?;
        Ok(())
    }
}

impl SqliteStorage {
    fn map_movement_type(t: MovementType) -> &'static str {
        match t {
            MovementType::Ingreso => "ingreso",
            MovementType::Gasto => "gasto",
            MovementType::Aporte => "aporte",
        }
    }

    fn parse_movement_type(s: &str) -> Result<MovementType, StorageError> {
        match s {
            "ingreso" => Ok(MovementType::Ingreso),
            "gasto" => Ok(MovementType::Gasto),
            "aporte" => Ok(MovementType::Aporte),
            _ => Err(StorageError::Integrity(format!("Tipo inválido: {}", s))),
        }
    }

    fn map_origin(o: MovementOrigin) -> &'static str {
        match o {
            MovementOrigin::Formulario => "formulario",
            MovementOrigin::Mensaje => "mensaje",
        }
    }

    fn parse_origin(s: &str) -> Result<MovementOrigin, StorageError> {
        match s {
            "formulario" => Ok(MovementOrigin::Formulario),
            "mensaje" => Ok(MovementOrigin::Mensaje),
            _ => Err(StorageError::Integrity(format!("Origen inválido: {}", s))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Movement, MovementOrigin, MovementType};
    use chrono::{Local, NaiveDate};
    use tempfile::tempdir;

    fn create_test_storage() -> SqliteStorage {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        SqliteStorage::new(&db_path).unwrap()
    }

    #[test]
    fn test_migrate() {
        let storage = create_test_storage();
        storage.migrate().unwrap();
    }

    #[test]
    fn test_save_and_get() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        let movement = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();

        let saved = storage.save(movement.clone()).unwrap();
        assert_eq!(saved.id, movement.id);

        let retrieved = storage.get_by_id(saved.id).unwrap().unwrap();
        assert_eq!(retrieved.id, movement.id);
        assert_eq!(retrieved.monto_centavos, 18_000);
        assert_eq!(retrieved.concepto, "Almuerzo");
    }

    #[test]
    fn test_save_multiple_and_query() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        let m1 = Movement::new(
            MovementType::Ingreso,
            1_500_000,
            "Pago".into(),
            NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        let m2 = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        let m3 = Movement::new(
            MovementType::Gasto,
            12_000,
            "Transporte".into(),
            Local::now().date_naive(),
            MovementOrigin::Mensaje,
        )
        .unwrap();

        storage.save(m1.clone()).unwrap();
        storage.save(m2.clone()).unwrap();
        storage.save(m3.clone()).unwrap();

        let all = storage.query(None, None).unwrap();
        assert_eq!(all.len(), 3);
        assert!(all[0].fecha >= all[1].fecha);
        assert!(all[1].fecha >= all[2].fecha);
    }

    #[test]
    fn test_query_with_range() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        let m1 = Movement::new(
            MovementType::Gasto,
            1000,
            "A".into(),
            NaiveDate::from_ymd_opt(2020, 10, 1).unwrap(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        let m2 = Movement::new(
            MovementType::Gasto,
            2000,
            "B".into(),
            NaiveDate::from_ymd_opt(2020, 10, 15).unwrap(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        let m3 = Movement::new(
            MovementType::Gasto,
            3000,
            "C".into(),
            NaiveDate::from_ymd_opt(2020, 11, 1).unwrap(),
            MovementOrigin::Formulario,
        )
        .unwrap();

        storage.save(m1).unwrap();
        storage.save(m2).unwrap();
        storage.save(m3).unwrap();

        let oct = storage
            .query(
                Some(NaiveDate::from_ymd_opt(2020, 10, 1).unwrap()),
                Some(NaiveDate::from_ymd_opt(2020, 10, 31).unwrap()),
            )
            .unwrap();
        assert_eq!(oct.len(), 2);
    }

    #[test]
    fn test_summary() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        storage
            .save(
                Movement::new(
                    MovementType::Ingreso,
                    1_500_000,
                    "Pago".into(),
                    NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
                    MovementOrigin::Formulario,
                )
                .unwrap(),
            )
            .unwrap();
        storage
            .save(
                Movement::new(
                    MovementType::Gasto,
                    18_000,
                    "Almuerzo".into(),
                    Local::now().date_naive(),
                    MovementOrigin::Formulario,
                )
                .unwrap(),
            )
            .unwrap();
        storage
            .save(
                Movement::new(
                    MovementType::Gasto,
                    12_000,
                    "Transporte".into(),
                    Local::now().date_naive(),
                    MovementOrigin::Mensaje,
                )
                .unwrap(),
            )
            .unwrap();

        let summary = storage.summary(None, None).unwrap();
        assert_eq!(summary.ingresos_centavos, 1_500_000);
        assert_eq!(summary.gastos_centavos, 30_000);
        assert_eq!(summary.diferencia_centavos, 1_470_000);
    }

    #[test]
    fn test_update() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        let mut m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        storage.save(m.clone()).unwrap();

        m = m
            .update(19_000, "Almuerzo corregido".into(), m.fecha)
            .unwrap();
        storage.update(m.clone()).unwrap();

        let retrieved = storage.get_by_id(m.id).unwrap().unwrap();
        assert_eq!(retrieved.monto_centavos, 19_000);
        assert_eq!(retrieved.concepto, "Almuerzo corregido");
    }

    #[test]
    fn test_delete() {
        let storage = create_test_storage();
        storage.migrate().unwrap();

        let m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        storage.save(m.clone()).unwrap();

        let deleted = storage.delete(m.id).unwrap();
        assert!(deleted);

        let retrieved = storage.get_by_id(m.id).unwrap();
        assert!(retrieved.is_none());

        let not_deleted = storage.delete(Uuid::nil()).unwrap();
        assert!(!not_deleted);
    }

    #[test]
    fn test_persistence_across_connections() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        {
            let storage = SqliteStorage::new(&db_path).unwrap();
            storage.migrate().unwrap();
            let m = Movement::new(
                MovementType::Gasto,
                18_000,
                "Almuerzo".into(),
                Local::now().date_naive(),
                MovementOrigin::Formulario,
            )
            .unwrap();
            storage.save(m).unwrap();
        }

        {
            let storage = SqliteStorage::new(&db_path).unwrap();
            let all = storage.query(None, None).unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].monto_centavos, 18_000);
        }
    }
}
