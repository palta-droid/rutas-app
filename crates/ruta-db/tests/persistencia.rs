//! Tests de la capa de persistencia con SQLite en memoria.

use rust_decimal::Decimal;
use ruta_core::{CostoAdicional, EntradaCalculo, Viaje};
use ruta_db::{configuracion, vehiculos, viajes, Db, ErrorDb, FiltroViajes};
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn db() -> Db {
    Db::en_memoria().expect("BD en memoria")
}

fn vehiculo_de_prueba() -> ruta_core::Vehiculo {
    ruta_core::Vehiculo {
        id: None,
        nombre: "Furgón".into(),
        rendimiento_km_l: d("12"),
        tarifa_hora: d("8000"),
        porcentaje_ganancia: d("15"),
        recargo_nocturno_pct: d("20"),
        activo: true,
    }
}

fn viaje_de_prueba(fecha: &str, origen: &str, destino: &str) -> Viaje {
    let entrada = EntradaCalculo {
        distancia_km: d("120"),
        precio_combustible_l: d("1200"),
        rendimiento_km_l: d("12"),
        horas_conduccion: d("2.5"),
        tarifa_hora: d("8000"),
        porcentaje_ganancia: d("15"),
        recargo_nocturno_pct: d("20"),
        es_nocturno: true,
        costos_adicionales: vec![
            CostoAdicional::nuevo("Peaje", d("2000")),
            CostoAdicional::nuevo("Estacionamiento", d("1500")),
        ],
    };
    let desglose = entrada.calcular().unwrap();
    let mut viaje = Viaje::desde_calculo(&entrada, &desglose, fecha, origen, destino);
    viaje.notas = "Carga liviana".into();
    viaje
}

fn sin_metadatos(v: &Viaje) -> Viaje {
    let mut copia = v.clone();
    copia.id = None;
    copia.created_at = String::new();
    copia
}

// ---------------------------------------------------------------------------
// Conexión y migraciones
// ---------------------------------------------------------------------------

#[test]
fn abre_en_memoria_y_migra_a_la_ultima_version() {
    let db = db();
    assert_eq!(db.version_esquema().unwrap(), 2);
}

#[test]
fn abrir_un_archivo_dos_veces_no_reaplica_migraciones() {
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("datos").join("rutas.sqlite3");
    assert!(!ruta.exists());

    {
        let db = Db::abrir(&ruta).expect("primera apertura");
        assert_eq!(db.version_esquema().unwrap(), 2);
        assert_eq!(db.ruta(), Some(ruta.as_path()));
    }
    assert!(ruta.exists(), "la BD se creó con sus directorios");

    let db = Db::abrir(&ruta).expect("segunda apertura");
    assert_eq!(db.version_esquema().unwrap(), 2);
    assert_eq!(
        viajes::contar(&db.con(), &FiltroViajes::default()).unwrap(),
        0
    );
}

#[test]
fn rechaza_una_base_con_esquema_mas_nuevo() {
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("futura.sqlite3");
    {
        let con = rusqlite::Connection::open(&ruta).unwrap();
        con.pragma_update(None, "user_version", 99).unwrap();
    }

    let error = Db::abrir(&ruta).err().expect("debe fallar");
    match error {
        ErrorDb::EsquemaFuturo {
            encontrada,
            soportada,
        } => {
            assert_eq!(encontrada, 99);
            assert_eq!(soportada, 2);
        }
        otro => panic!("error inesperado: {otro}"),
    }
}

// ---------------------------------------------------------------------------
// Vehículos
// ---------------------------------------------------------------------------

#[test]
fn crud_de_vehiculos() {
    let db = db();
    let con = db.con();

    let mut vehiculo = vehiculo_de_prueba();
    let id = vehiculos::crear(&con, &vehiculo).unwrap();

    let guardado = vehiculos::obtener(&con, id).unwrap().expect("existe");
    assert_eq!(guardado.nombre, "Furgón");
    assert_eq!(guardado.rendimiento_km_l, d("12"));
    assert!(guardado.activo);

    vehiculo.id = Some(id);
    vehiculo.nombre = "Furgón grande".into();
    vehiculo.rendimiento_km_l = d("9.5");
    vehiculos::actualizar(&con, &vehiculo).unwrap();

    let actualizado = vehiculos::obtener(&con, id).unwrap().unwrap();
    assert_eq!(actualizado.nombre, "Furgón grande");
    assert_eq!(actualizado.rendimiento_km_l, d("9.5"));

    vehiculos::desactivar(&con, id).unwrap();
    assert!(!vehiculos::obtener(&con, id).unwrap().unwrap().activo);
    assert!(vehiculos::listar(&con, true).unwrap().is_empty());
    assert_eq!(vehiculos::listar(&con, false).unwrap().len(), 1);

    assert!(vehiculos::eliminar(&con, id).unwrap());
    assert!(vehiculos::obtener(&con, id).unwrap().is_none());
    assert!(!vehiculos::eliminar(&con, id).unwrap());
}

#[test]
fn lista_vehiculos_ordenados_por_nombre() {
    let db = db();
    let con = db.con();

    for nombre in ["Volvo", "aveo", "Bmw"] {
        let mut v = vehiculo_de_prueba();
        v.nombre = nombre.into();
        vehiculos::crear(&con, &v).unwrap();
    }

    let nombres: Vec<String> = vehiculos::listar(&con, false)
        .unwrap()
        .into_iter()
        .map(|v| v.nombre)
        .collect();
    assert_eq!(nombres, vec!["aveo", "Bmw", "Volvo"]);
}

#[test]
fn rechaza_vehiculo_invalido_sin_tocar_la_bd() {
    let db = db();
    let con = db.con();

    let mut invalido = vehiculo_de_prueba();
    invalido.nombre = "  ".into();

    let error = vehiculos::crear(&con, &invalido).unwrap_err();
    assert!(matches!(error, ErrorDb::Validacion(_)));
    assert!(vehiculos::listar(&con, false).unwrap().is_empty());
}

#[test]
fn actualizar_sin_id_o_un_id_inexistente_falla() {
    let db = db();
    let con = db.con();

    let sin_id = vehiculo_de_prueba();
    assert!(matches!(
        vehiculos::actualizar(&con, &sin_id),
        Err(ErrorDb::IdRequerido { .. })
    ));

    let mut inexistente = vehiculo_de_prueba();
    inexistente.id = Some(999);
    assert!(matches!(
        vehiculos::actualizar(&con, &inexistente),
        Err(ErrorDb::NoEncontrado { id: 999, .. })
    ));
}

// ---------------------------------------------------------------------------
// Viajes
// ---------------------------------------------------------------------------

#[test]
fn guarda_y_recupera_el_snapshot_completo() {
    let db = db();
    let mut con = db.con();

    let viaje = viaje_de_prueba("2026-11-29", "Santiago", "Valparaíso");
    let id = viajes::guardar(&mut con, &viaje).unwrap();

    let guardado = viajes::obtener(&con, id).unwrap().expect("existe");

    assert_eq!(sin_metadatos(&guardado), sin_metadatos(&viaje));
    // 12.000 combustible + 20.000 conducción + 3.500 adicionales = 35.500
    // + 15 % de ganancia = 40.825; + 20 % nocturno = 48.990
    assert_eq!(guardado.precio_final, d("48990"));
    assert!(!guardado.created_at.is_empty(), "la BD asigna created_at");
    assert_eq!(
        guardado.costos_adicionales,
        vec![
            CostoAdicional::nuevo("Peaje", d("2000")),
            CostoAdicional::nuevo("Estacionamiento", d("1500")),
        ]
    );
}

#[test]
fn los_decimales_no_pierden_precision() {
    let db = db();
    let mut con = db.con();

    let mut viaje = viaje_de_prueba("2026-11-29", "A", "B");
    viaje.distancia_km = d("123.456789");
    viaje.rendimiento_km_l = d("13.75");
    viaje.precio_combustible_l = d("1290.55");
    viaje.litros = d("8.978639");

    let id = viajes::guardar(&mut con, &viaje).unwrap();
    let guardado = viajes::obtener(&con, id).unwrap().unwrap();

    assert_eq!(guardado.distancia_km, d("123.456789"));
    assert_eq!(guardado.rendimiento_km_l, d("13.75"));
    assert_eq!(guardado.precio_combustible_l, d("1290.55"));
    assert_eq!(guardado.litros, d("8.978639"));
}

#[test]
fn el_historial_no_cambia_si_cambian_los_defaults() {
    let db = db();
    let mut con = db.con();

    let viaje = viaje_de_prueba("2026-11-29", "Santiago", "Valparaíso");
    let id = viajes::guardar(&mut con, &viaje).unwrap();

    configuracion::guardar(
        &mut con,
        &ruta_core::Configuracion {
            precio_combustible_l: d("2000"),
            ..Default::default()
        },
    )
    .unwrap();

    let guardado = viajes::obtener(&con, id).unwrap().unwrap();
    assert_eq!(guardado.precio_combustible_l, d("1200"));
    assert_eq!(guardado.precio_final, d("48990"));
}

#[test]
fn filtra_por_fecha_texto_y_pagina() {
    let db = db();
    let mut con = db.con();

    viajes::guardar(
        &mut con,
        &viaje_de_prueba("2026-10-01", "Santiago", "Rancagua"),
    )
    .unwrap();
    viajes::guardar(
        &mut con,
        &viaje_de_prueba("2026-11-15", "Santiago", "Valparaíso"),
    )
    .unwrap();
    viajes::guardar(
        &mut con,
        &viaje_de_prueba("2026-11-29", "La Serena", "Copiapó"),
    )
    .unwrap();

    // Rango de fechas, ambas inclusive.
    let filtro = FiltroViajes {
        desde: Some("2026-11-01".into()),
        hasta: Some("2026-11-30".into()),
        ..Default::default()
    };
    let encontrados = viajes::listar(&con, &filtro).unwrap();
    assert_eq!(encontrados.len(), 2);
    assert_eq!(encontrados[0].fecha, "2026-11-29");
    assert_eq!(viajes::contar(&con, &filtro).unwrap(), 2);

    // Texto en origen o destino, sin distinguir mayúsculas.
    let filtro = FiltroViajes {
        texto: Some("valpara".into()),
        ..Default::default()
    };
    let encontrados = viajes::listar(&con, &filtro).unwrap();
    assert_eq!(encontrados.len(), 1);
    assert_eq!(encontrados[0].destino, "Valparaíso");

    // Paginación.
    let filtro = FiltroViajes {
        limite: Some(2),
        desplazamiento: Some(0),
        ..Default::default()
    };
    let primera_pagina = viajes::listar(&con, &filtro).unwrap();
    assert_eq!(primera_pagina.len(), 2);
    assert_eq!(primera_pagina[0].fecha, "2026-11-29");

    let filtro = FiltroViajes {
        limite: Some(2),
        desplazamiento: Some(2),
        ..Default::default()
    };
    let segunda_pagina = viajes::listar(&con, &filtro).unwrap();
    assert_eq!(segunda_pagina.len(), 1);
    assert_eq!(segunda_pagina[0].fecha, "2026-10-01");

    // Sin filtros trae todo, del más reciente al más antiguo.
    let todos = viajes::listar(&con, &FiltroViajes::default()).unwrap();
    assert_eq!(todos.len(), 3);
    assert_eq!(todos[2].fecha, "2026-10-01");
    assert_eq!(viajes::contar(&con, &FiltroViajes::default()).unwrap(), 3);
}

#[test]
fn eliminar_un_viaje_borra_sus_adicionales() {
    let db = db();
    let mut con = db.con();

    let id = viajes::guardar(&mut con, &viaje_de_prueba("2026-11-29", "A", "B")).unwrap();
    assert!(viajes::eliminar(&con, id).unwrap());
    assert!(viajes::obtener(&con, id).unwrap().is_none());
    assert!(!viajes::eliminar(&con, id).unwrap());

    let adicionales: i64 = con
        .query_row("SELECT COUNT(*) FROM viajes_costos_adicionales", [], |f| {
            f.get(0)
        })
        .unwrap();
    assert_eq!(adicionales, 0);

    let tombstones: i64 = con
        .query_row(
            "SELECT COUNT(*) FROM sync_tombstones WHERE entidad = 'viaje'",
            [],
            |f| f.get(0),
        )
        .unwrap();
    assert_eq!(tombstones, 1, "el borrado queda registrado para el sync");
}

#[test]
fn borrar_el_vehiculo_deja_el_viaje_sin_referencia() {
    let db = db();
    let mut con = db.con();

    let id_vehiculo = vehiculos::crear(&con, &vehiculo_de_prueba()).unwrap();
    let mut viaje = viaje_de_prueba("2026-11-29", "A", "B");
    viaje.vehiculo_id = Some(id_vehiculo);
    let id_viaje = viajes::guardar(&mut con, &viaje).unwrap();

    assert_eq!(
        viajes::obtener(&con, id_viaje)
            .unwrap()
            .unwrap()
            .vehiculo_id,
        Some(id_vehiculo)
    );
    vehiculos::eliminar(&con, id_vehiculo).unwrap();
    assert_eq!(
        viajes::obtener(&con, id_viaje)
            .unwrap()
            .unwrap()
            .vehiculo_id,
        None
    );
}

#[test]
fn rechaza_viaje_con_fecha_o_rendimiento_invalidos() {
    let db = db();
    let mut con = db.con();

    let mut viaje = viaje_de_prueba("29-11-2026", "A", "B");
    viaje.rendimiento_km_l = Decimal::ZERO;
    let error = viajes::guardar(&mut con, &viaje).unwrap_err();

    match error {
        ErrorDb::Validacion(errores) => {
            let campos: Vec<&str> = errores.iter().map(|e| e.campo.as_str()).collect();
            assert!(campos.contains(&"fecha"));
            assert!(campos.contains(&"rendimiento_km_l"));
        }
        otro => panic!("error inesperado: {otro}"),
    }
    assert_eq!(
        viajes::contar(&con, &FiltroViajes::default()).unwrap(),
        0,
        "una transacción fallida no deja filas"
    );
}

// ---------------------------------------------------------------------------
// Configuración
// ---------------------------------------------------------------------------

#[test]
fn configuracion_parte_con_defaults_y_persiste() {
    let db = db();
    let mut con = db.con();

    let inicial = configuracion::obtener(&con).unwrap();
    assert_eq!(inicial.moneda, "CLP");
    assert_eq!(inicial.precio_combustible_l, Decimal::ZERO);

    let nueva = ruta_core::Configuracion {
        moneda: "CLP".into(),
        precio_combustible_l: d("1290.55"),
        porcentaje_ganancia: d("18"),
        recargo_nocturno_pct: d("25"),
    };
    configuracion::guardar(&mut con, &nueva).unwrap();

    let leida = configuracion::obtener(&con).unwrap();
    assert_eq!(leida.precio_combustible_l, d("1290.55"));
    assert_eq!(leida.porcentaje_ganancia, d("18"));
    assert_eq!(leida.recargo_nocturno_pct, d("25"));

    // Guardar dos veces actualiza, no duplica.
    configuracion::guardar(&mut con, &nueva).unwrap();
    let claves: i64 = con
        .query_row("SELECT COUNT(*) FROM configuracion", [], |f| f.get(0))
        .unwrap();
    assert_eq!(claves, 4);
}

#[test]
fn configuracion_ignora_claves_desconocidas() {
    let db = db();
    let con = db.con();

    con.execute(
        "INSERT INTO configuracion (clave, valor) VALUES ('clave_futura', 'lo que sea')",
        [],
    )
    .unwrap();

    assert!(configuracion::obtener(&con).is_ok());
}

#[test]
fn configuracion_invalida_no_se_guarda() {
    let db = db();
    let mut con = db.con();

    let mala = ruta_core::Configuracion {
        moneda: "".into(),
        precio_combustible_l: d("-5"),
        ..Default::default()
    };

    assert!(matches!(
        configuracion::guardar(&mut con, &mala),
        Err(ErrorDb::Validacion(_))
    ));
    assert_eq!(configuracion::obtener(&con).unwrap().moneda, "CLP");
}
