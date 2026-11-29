//! Tests de exportación, fusión y aplicación de snapshots entre dos bases.

use rust_decimal::Decimal;
use ruta_core::{CostoAdicional, EntradaCalculo, Viaje};
use ruta_db::{configuracion, sync, vehiculos, viajes, Db, FiltroViajes};
use std::str::FromStr;

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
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

/// Simula un sync: exporta el estado de `origen`, lo fusiona con el de `destino`
/// y aplica el resultado en `destino`.
fn sincronizar(origen: &Db, destino: &Db) {
    let remoto = sync::exportar(&origen.con()).unwrap();
    let mut fusionado = sync::exportar(&destino.con()).unwrap();
    fusionado.fusionar(&remoto);
    let mut con = destino.con();
    sync::aplicar(&mut con, &fusionado).unwrap();
}

#[test]
fn un_viaje_del_pc_llega_al_telefono_con_sus_adicionales() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    {
        let mut con = pc.con();
        viajes::guardar(
            &mut con,
            &viaje_de_prueba("2026-11-29", "Santiago", "Valparaíso"),
        )
        .unwrap();
    }

    sincronizar(&pc, &telefono);

    let con = telefono.con();
    let copia = viajes::listar(&con, &FiltroViajes::default()).unwrap();
    assert_eq!(copia.len(), 1);
    assert_eq!(copia[0].destino, "Valparaíso");
    assert_eq!(copia[0].precio_final, d("48990"));
    assert!(!copia[0].created_at.is_empty());
    assert_eq!(copia[0].costos_adicionales.len(), 2);
}

#[test]
fn sincronizar_dos_veces_no_duplica() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    {
        let mut con = pc.con();
        viajes::guardar(&mut con, &viaje_de_prueba("2026-11-29", "A", "B")).unwrap();
    }

    sincronizar(&pc, &telefono);
    sincronizar(&pc, &telefono);

    let con = telefono.con();
    assert_eq!(viajes::contar(&con, &FiltroViajes::default()).unwrap(), 1);
}

#[test]
fn el_borrado_se_propaga_al_otro_dispositivo() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    let id = {
        let mut con = pc.con();
        viajes::guardar(&mut con, &viaje_de_prueba("2026-11-29", "A", "B")).unwrap()
    };

    sincronizar(&pc, &telefono);
    assert_eq!(
        viajes::contar(&telefono.con(), &FiltroViajes::default()).unwrap(),
        1
    );

    {
        let con = pc.con();
        assert!(viajes::eliminar(&con, id).unwrap());
    }

    sincronizar(&pc, &telefono);

    assert_eq!(
        viajes::contar(&telefono.con(), &FiltroViajes::default()).unwrap(),
        0,
        "el viaje borrado en el PC desaparece del teléfono"
    );
}

#[test]
fn el_viaje_sincronizado_apunta_al_vehiculo_local() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    let id_vehiculo = {
        let con = pc.con();
        let mut vehiculo = ruta_core::Vehiculo {
            id: None,
            nombre: "Furgón".into(),
            rendimiento_km_l: d("12"),
            tarifa_hora: d("8000"),
            porcentaje_ganancia: d("15"),
            recargo_nocturno_pct: d("20"),
            activo: true,
        };
        let id = vehiculos::crear(&con, &vehiculo).unwrap();
        vehiculo.id = Some(id);
        drop(con);

        let mut con = pc.con();
        let mut viaje = viaje_de_prueba("2026-11-29", "A", "B");
        viaje.vehiculo_id = Some(id);
        viajes::guardar(&mut con, &viaje).unwrap();
        id
    };

    sincronizar(&pc, &telefono);

    {
        let con = telefono.con();
        let viaje = &viajes::listar(&con, &FiltroViajes::default()).unwrap()[0];
        let id_local = viaje.vehiculo_id.expect("el vehículo viajó con el viaje");
        let vehiculo = vehiculos::obtener(&con, id_local).unwrap().unwrap();
        assert_eq!(vehiculo.nombre, "Furgón");
    }

    // Al borrar el vehículo en el PC, el teléfono también lo borra y el viaje
    // queda sin referencia (pero conserva el snapshot).
    {
        let con = pc.con();
        vehiculos::eliminar(&con, id_vehiculo).unwrap();
    }
    sincronizar(&pc, &telefono);

    let con = telefono.con();
    let viaje = &viajes::listar(&con, &FiltroViajes::default()).unwrap()[0];
    assert_eq!(viaje.vehiculo_id, None);
    assert_eq!(viaje.precio_final, d("48990"));
}

#[test]
fn la_configuracion_se_sincroniza_por_clave() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    {
        let mut con = pc.con();
        configuracion::guardar(
            &mut con,
            &ruta_core::Configuracion {
                precio_combustible_l: d("1290.55"),
                porcentaje_ganancia: d("18"),
                ..Default::default()
            },
        )
        .unwrap();
    }

    sincronizar(&pc, &telefono);

    let leida = configuracion::obtener(&telefono.con()).unwrap();
    assert_eq!(leida.precio_combustible_l, d("1290.55"));
    assert_eq!(leida.porcentaje_ganancia, d("18"));
}

#[test]
fn importar_un_snapshot_viejo_no_retrocede_datos() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    {
        let mut con = pc.con();
        configuracion::guardar(
            &mut con,
            &ruta_core::Configuracion {
                precio_combustible_l: d("1000"),
                ..Default::default()
            },
        )
        .unwrap();
    }
    sincronizar(&pc, &telefono);

    let viejo = sync::exportar(&pc.con()).unwrap();

    {
        let mut con = pc.con();
        configuracion::guardar(
            &mut con,
            &ruta_core::Configuracion {
                precio_combustible_l: d("2000"),
                ..Default::default()
            },
        )
        .unwrap();
    }
    sincronizar(&pc, &telefono);

    // Llega un archivo con la configuración anterior: debe perder.
    let mut fusionado = sync::exportar(&telefono.con()).unwrap();
    fusionado.fusionar(&viejo);
    {
        let mut con = telefono.con();
        sync::aplicar(&mut con, &fusionado).unwrap();
    }

    let leida = configuracion::obtener(&telefono.con()).unwrap();
    assert_eq!(leida.precio_combustible_l, d("2000"));
}

#[test]
fn un_viaje_que_llega_antes_que_su_vehiculo_se_enlaza_despues() {
    let pc = Db::en_memoria().unwrap();
    let telefono = Db::en_memoria().unwrap();

    {
        let mut con = pc.con();
        let id_vehiculo = vehiculos::crear(&con, &vehiculo_de_prueba()).unwrap();
        let mut viaje = viaje_de_prueba("2026-11-29", "A", "B");
        viaje.vehiculo_id = Some(id_vehiculo);
        viajes::guardar(&mut con, &viaje).unwrap();
    }

    // Primero llega solo el viaje: el vehículo aún no está en el teléfono.
    let mut solo_viaje = sync::exportar(&pc.con()).unwrap();
    solo_viaje.vehiculos.clear();
    {
        let mut con = telefono.con();
        sync::aplicar(&mut con, &solo_viaje).unwrap();
    }
    assert_eq!(
        viajes::listar(&telefono.con(), &FiltroViajes::default()).unwrap()[0].vehiculo_id,
        None
    );

    // Después llega el vehículo: el viaje se vuelve a aplicar y queda enlazado.
    let completo = sync::exportar(&pc.con()).unwrap();
    let mut fusionado = sync::exportar(&telefono.con()).unwrap();
    fusionado.fusionar(&completo);
    {
        let mut con = telefono.con();
        sync::aplicar(&mut con, &fusionado).unwrap();
    }

    let con = telefono.con();
    let viaje = &viajes::listar(&con, &FiltroViajes::default()).unwrap()[0];
    assert!(viaje.vehiculo_id.is_some(), "el viaje quedó enlazado");
}

#[test]
fn cada_base_tiene_su_propio_device_id_estable() {
    let db = Db::en_memoria().unwrap();
    let con = db.con();
    let primero = sync::dispositivo_id(&con).unwrap();
    let segundo = sync::dispositivo_id(&con).unwrap();
    assert_eq!(primero, segundo);
    assert!(!primero.is_empty());
}
