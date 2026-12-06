//! Lista de deseos (feature deseos, S1-S5): alta con validación, edición,
//! orden manual (subir/bajar), días en la lista, tres salidas y el total
//! descartado del año.

use chrono::{Local, NaiveDate, TimeZone};
use kite::deseos::{
    alta_deseo, cerrar_deseo, editar_deseo, eliminar_deseo, listar_deseos, mover_deseo, Direccion,
    EstadoDeseo, SalidaDeseo, SqliteDeseosStorage,
};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::{tempdir, TempDir};

fn puerto() -> (TempDir, SqliteDeseosStorage) {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movements = SqliteStorage::new(&db).unwrap();
    movements.migrate().unwrap();
    let deseos = SqliteDeseosStorage::new(&db).unwrap();
    deseos.migrate().unwrap();
    (dir, deseos)
}

fn hoy() -> NaiveDate {
    Local::now().date_naive()
}

fn nombres(port: &SqliteDeseosStorage) -> Vec<String> {
    listar_deseos(port, hoy())
        .unwrap()
        .deseos
        .into_iter()
        .map(|v| v.deseo.nombre)
        .collect()
}

#[test]
fn alta_guarda_nombre_limpio_y_opcionales() {
    let (_dir, port) = puerto();
    let d = alta_deseo(
        &port,
        "  Audífonos  ".into(),
        Some(45_000_000),
        Some("  link  ".into()),
    )
    .unwrap();
    assert_eq!(d.nombre, "Audífonos");
    assert_eq!(d.precio_centavos, Some(45_000_000));
    assert_eq!(d.nota.as_deref(), Some("link"));
    assert_eq!(d.estado, EstadoDeseo::Activo);

    // Precio y nota son opcionales; una nota en blanco no se guarda.
    let solo = alta_deseo(&port, "Bicicleta".into(), None, Some("   ".into())).unwrap();
    assert_eq!(solo.precio_centavos, None);
    assert_eq!(solo.nota, None);
}

#[test]
fn alta_rechaza_nombre_vacio_y_precio_no_positivo() {
    let (_dir, port) = puerto();
    let err = alta_deseo(&port, "   ".into(), None, None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Nombre inválido: Escribe qué quieres comprar"
    );
    for malo in [0, -100] {
        let err = alta_deseo(&port, "Bici".into(), Some(malo), None).unwrap_err();
        assert_eq!(err.to_string(), "Precio inválido: Debe ser mayor a cero");
    }
    assert!(
        nombres(&port).is_empty(),
        "nada se guarda si la validación falla"
    );
}

#[test]
fn la_lista_respeta_el_orden_de_alta_y_se_mueve_a_mano() {
    let (_dir, port) = puerto();
    let a = alta_deseo(&port, "A".into(), None, None).unwrap();
    let _b = alta_deseo(&port, "B".into(), None, None).unwrap();
    let c = alta_deseo(&port, "C".into(), None, None).unwrap();
    assert_eq!(nombres(&port), ["A", "B", "C"]);

    mover_deseo(&port, c.id, Direccion::Arriba).unwrap();
    assert_eq!(nombres(&port), ["A", "C", "B"]);
    mover_deseo(&port, c.id, Direccion::Arriba).unwrap();
    assert_eq!(nombres(&port), ["C", "A", "B"]);
    // En los bordes no pasa nada.
    mover_deseo(&port, c.id, Direccion::Arriba).unwrap();
    assert_eq!(nombres(&port), ["C", "A", "B"]);
    mover_deseo(&port, a.id, Direccion::Abajo).unwrap();
    assert_eq!(nombres(&port), ["C", "B", "A"]);
    mover_deseo(&port, a.id, Direccion::Abajo).unwrap();
    assert_eq!(nombres(&port), ["C", "B", "A"]);
}

#[test]
fn mover_salta_los_deseos_que_ya_salieron() {
    let (_dir, port) = puerto();
    let _a = alta_deseo(&port, "A".into(), None, None).unwrap();
    let b = alta_deseo(&port, "B".into(), None, None).unwrap();
    let c = alta_deseo(&port, "C".into(), None, None).unwrap();
    cerrar_deseo(&port, b.id, SalidaDeseo::Descartado, Local::now()).unwrap();
    mover_deseo(&port, c.id, Direccion::Arriba).unwrap();
    assert_eq!(nombres(&port), ["C", "A"]);
}

#[test]
fn un_deseo_nuevo_va_al_final_aunque_se_haya_reordenado() {
    let (_dir, port) = puerto();
    let _a = alta_deseo(&port, "A".into(), None, None).unwrap();
    let b = alta_deseo(&port, "B".into(), None, None).unwrap();
    mover_deseo(&port, b.id, Direccion::Arriba).unwrap();
    alta_deseo(&port, "C".into(), None, None).unwrap();
    assert_eq!(nombres(&port), ["B", "A", "C"]);
}

#[test]
fn editar_cambia_los_datos_y_conserva_el_lugar() {
    let (_dir, port) = puerto();
    let _a = alta_deseo(&port, "A".into(), None, None).unwrap();
    let b = alta_deseo(&port, "B".into(), Some(100), None).unwrap();
    let editado = editar_deseo(
        &port,
        b.id,
        "B grande".into(),
        Some(200),
        Some("nota".into()),
    )
    .unwrap();
    assert_eq!(editado.nombre, "B grande");
    assert_eq!(editado.precio_centavos, Some(200));
    assert_eq!(editado.nota.as_deref(), Some("nota"));
    assert_eq!(
        editado.creado_en, b.creado_en,
        "editar no reinicia los días"
    );
    assert_eq!(nombres(&port), ["A", "B grande"]);

    let err = editar_deseo(&port, b.id, " ".into(), None, None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Nombre inválido: Escribe qué quieres comprar"
    );
}

#[test]
fn cada_deseo_dice_cuantos_dias_lleva_en_la_lista() {
    let (_dir, port) = puerto();
    alta_deseo(&port, "A".into(), None, None).unwrap();
    let hoy = hoy();
    let vista = listar_deseos(&port, hoy).unwrap();
    assert_eq!(vista.deseos[0].dias_en_lista, 0);
    let en_23 = listar_deseos(&port, hoy + chrono::Duration::days(23)).unwrap();
    assert_eq!(en_23.deseos[0].dias_en_lista, 23);

    let json = serde_json::to_value(&en_23).unwrap();
    assert_eq!(json["deseos"][0]["diasEnLista"], 23);
    assert_eq!(json["deseos"][0]["nombre"], "A");
    assert!(json.get("descartadoEsteAnioCentavos").is_some());
}

#[test]
fn las_tres_salidas_sacan_el_deseo_de_la_lista() {
    let (_dir, port) = puerto();
    let a = alta_deseo(&port, "A".into(), Some(100), None).unwrap();
    let b = alta_deseo(&port, "B".into(), Some(200), None).unwrap();
    let c = alta_deseo(&port, "C".into(), Some(300), None).unwrap();
    let ahora = Local::now();

    let meta = cerrar_deseo(&port, a.id, SalidaDeseo::Meta, ahora).unwrap();
    assert_eq!(meta.estado, EstadoDeseo::Meta);
    assert!(meta.cerrado_en.is_some());
    assert_eq!(
        cerrar_deseo(&port, b.id, SalidaDeseo::Programado, ahora)
            .unwrap()
            .estado,
        EstadoDeseo::Programado
    );
    assert_eq!(
        cerrar_deseo(&port, c.id, SalidaDeseo::Descartado, ahora)
            .unwrap()
            .estado,
        EstadoDeseo::Descartado
    );
    assert!(nombres(&port).is_empty());

    // Un deseo cerrado no se vuelve a cerrar ni a mover.
    let err = cerrar_deseo(&port, a.id, SalidaDeseo::Descartado, ahora).unwrap_err();
    assert_eq!(err.to_string(), "Este deseo ya salió de la lista");
    let err = mover_deseo(&port, a.id, Direccion::Arriba).unwrap_err();
    assert_eq!(err.to_string(), "Este deseo ya salió de la lista");
}

#[test]
fn solo_lo_descartado_este_anio_suma_a_lo_que_te_ahorraste() {
    let (_dir, port) = puerto();
    let a = alta_deseo(&port, "A".into(), Some(30_000_000), None).unwrap();
    let b = alta_deseo(&port, "B".into(), Some(38_000_000), None).unwrap();
    let sin_precio = alta_deseo(&port, "C".into(), None, None).unwrap();
    let meta = alta_deseo(&port, "D".into(), Some(99_000_000), None).unwrap();
    let viejo = alta_deseo(&port, "E".into(), Some(5_000_000), None).unwrap();

    let este_anio = Local.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap();
    let anio_pasado = Local.with_ymd_and_hms(2025, 12, 31, 23, 0, 0).unwrap();
    cerrar_deseo(&port, a.id, SalidaDeseo::Descartado, este_anio).unwrap();
    cerrar_deseo(&port, b.id, SalidaDeseo::Descartado, este_anio).unwrap();
    cerrar_deseo(&port, sin_precio.id, SalidaDeseo::Descartado, este_anio).unwrap();
    cerrar_deseo(&port, meta.id, SalidaDeseo::Meta, este_anio).unwrap();
    cerrar_deseo(&port, viejo.id, SalidaDeseo::Descartado, anio_pasado).unwrap();

    let hoy = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
    let vista = listar_deseos(&port, hoy).unwrap();
    assert_eq!(vista.descartado_este_anio_centavos, 68_000_000);
}

#[test]
fn eliminar_borra_sin_sumar_a_lo_descartado() {
    let (_dir, port) = puerto();
    let a = alta_deseo(&port, "Error de carga".into(), Some(1_000), None).unwrap();
    eliminar_deseo(&port, a.id).unwrap();
    let vista = listar_deseos(&port, hoy()).unwrap();
    assert!(vista.deseos.is_empty());
    assert_eq!(vista.descartado_este_anio_centavos, 0);
    let err = eliminar_deseo(&port, a.id).unwrap_err();
    assert_eq!(err.to_string(), "Deseo no encontrado");
}

#[test]
fn los_deseos_sobreviven_al_reabrir_la_base() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    SqliteStorage::new(&db).unwrap().migrate().unwrap();
    {
        let port = SqliteDeseosStorage::new(&db).unwrap();
        port.migrate().unwrap();
        alta_deseo(&port, "A".into(), Some(100), Some("n".into())).unwrap();
        alta_deseo(&port, "B".into(), None, None).unwrap();
    }
    let port = SqliteDeseosStorage::new(&db).unwrap();
    port.migrate().unwrap();
    assert_eq!(nombres(&port), ["A", "B"]);
}
