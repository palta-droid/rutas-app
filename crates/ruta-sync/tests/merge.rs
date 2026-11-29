//! Tests del merge: idempotencia, conmutatividad y borrados.

use ruta_sync::{ConfigSync, Entidad, Snapshot, Tombstone, VehiculoSync, ViajeSync};

fn viaje(uuid: &str, ts: &str, por: &str, destino: &str) -> ViajeSync {
    ViajeSync {
        uuid: uuid.into(),
        updated_at: ts.into(),
        updated_by: por.into(),
        destino: destino.into(),
        ..Default::default()
    }
}

fn vehiculo(uuid: &str, ts: &str, por: &str, nombre: &str) -> VehiculoSync {
    VehiculoSync {
        uuid: uuid.into(),
        updated_at: ts.into(),
        updated_by: por.into(),
        nombre: nombre.into(),
        activo: true,
        ..Default::default()
    }
}

fn tombstone(entidad: Entidad, uuid: &str, ts: &str, por: &str) -> Tombstone {
    Tombstone {
        entidad,
        uuid: uuid.into(),
        deleted_at: ts.into(),
        updated_by: por.into(),
    }
}

fn datos(s: &Snapshot) -> (&[ViajeSync], &[VehiculoSync], &[ConfigSync], &[Tombstone]) {
    (&s.viajes, &s.vehiculos, &s.configuracion, &s.tombstones)
}

#[test]
fn fusionar_con_un_snapshot_vacio_no_cambia_nada() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.viajes
        .push(viaje("v1", "2026-11-29T10:00:00.000Z", "pc", "A"));

    let antes = a.clone();
    a.fusionar(&Snapshot::nuevo("otro", "Otro"));

    assert_eq!(a, antes);
}

#[test]
fn inserta_lo_que_falta_y_es_idempotente() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.viajes
        .push(viaje("v1", "2026-11-29T10:00:00.000Z", "pc", "A"));

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.viajes
        .push(viaje("v2", "2026-11-29T11:00:00.000Z", "android", "B"));

    a.fusionar(&b);
    assert_eq!(a.viajes.len(), 2);

    let una_vez = a.clone();
    a.fusionar(&b);
    assert_eq!(a, una_vez, "fusionar dos veces no duplica ni cambia");
}

#[test]
fn el_merge_es_conmutativo_en_los_datos() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.viajes
        .push(viaje("v1", "2026-11-29T10:00:00.000Z", "pc", "A"));
    a.vehiculos
        .push(vehiculo("c1", "2026-11-29T10:00:00.000Z", "pc", "Furgón"));
    a.configuracion.push(ConfigSync {
        clave: "precio_combustible_l".into(),
        valor: "1200".into(),
        updated_at: "2026-11-29T10:00:00.000Z".into(),
        updated_by: "pc".into(),
    });

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.viajes
        .push(viaje("v2", "2026-11-29T11:00:00.000Z", "android", "B"));
    b.vehiculos.push(vehiculo(
        "c2",
        "2026-11-29T11:00:00.000Z",
        "android",
        "Moto",
    ));

    let mut ab = a.clone();
    ab.fusionar(&b);

    let mut ba = b.clone();
    ba.fusionar(&a);

    assert_eq!(datos(&ab), datos(&ba));
}

#[test]
fn en_un_conflicto_gana_la_version_mas_nueva() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.vehiculos
        .push(vehiculo("c1", "2026-11-29T10:00:00.000Z", "pc", "Viejo"));

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.vehiculos.push(vehiculo(
        "c1",
        "2026-11-29T12:00:00.000Z",
        "android",
        "Nuevo",
    ));

    a.fusionar(&b);

    assert_eq!(a.vehiculos.len(), 1);
    assert_eq!(a.vehiculos[0].nombre, "Nuevo");
}

#[test]
fn en_empate_de_reloj_gana_el_dispositivo_mayor() {
    let ts = "2026-11-29T10:00:00.000Z";
    let mut a = Snapshot::nuevo("aaa", "PC");
    a.vehiculos.push(vehiculo("c1", ts, "aaa", "De aaa"));

    let mut b = Snapshot::nuevo("zzz", "Teléfono");
    b.vehiculos.push(vehiculo("c1", ts, "zzz", "De zzz"));

    a.fusionar(&b);
    assert_eq!(a.vehiculos[0].nombre, "De zzz");

    b.fusionar(&a);
    assert_eq!(b.vehiculos[0].nombre, "De zzz");
}

#[test]
fn un_tombstone_mas_nuevo_borra_el_registro() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.viajes
        .push(viaje("v1", "2026-11-29T10:00:00.000Z", "pc", "A"));

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.tombstones.push(tombstone(
        Entidad::Viaje,
        "v1",
        "2026-11-29T12:00:00.000Z",
        "android",
    ));

    a.fusionar(&b);

    assert!(a.viajes.is_empty(), "el viaje borrado no sobrevive");
    assert_eq!(a.tombstones.len(), 1, "el tombstone queda para propagarse");
}

#[test]
fn una_edicion_posterior_resucita_el_registro() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.tombstones.push(tombstone(
        Entidad::Vehiculo,
        "c1",
        "2026-11-29T10:00:00.000Z",
        "pc",
    ));

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.vehiculos.push(vehiculo(
        "c1",
        "2026-11-29T12:00:00.000Z",
        "android",
        "Nuevo",
    ));

    a.fusionar(&b);

    assert_eq!(a.vehiculos.len(), 1);
    assert!(a.tombstones.is_empty(), "el tombstone viejo se descarta");
}

#[test]
fn la_configuracion_usa_last_write_wins_por_clave() {
    let mut a = Snapshot::nuevo("pc", "PC");
    a.configuracion.push(ConfigSync {
        clave: "porcentaje_ganancia".into(),
        valor: "10".into(),
        updated_at: "2026-11-29T10:00:00.000Z".into(),
        updated_by: "pc".into(),
    });

    let mut b = Snapshot::nuevo("android", "Teléfono");
    b.configuracion.push(ConfigSync {
        clave: "porcentaje_ganancia".into(),
        valor: "20".into(),
        updated_at: "2026-11-29T11:00:00.000Z".into(),
        updated_by: "android".into(),
    });

    a.fusionar(&b);

    assert_eq!(a.configuracion.len(), 1);
    assert_eq!(a.configuracion[0].valor, "20");
}

#[test]
fn sobrevive_un_viaje_json_sin_perder_decimales() {
    let mut viaje = viaje("v1", "2026-11-29T10:00:00.000Z", "pc", "A");
    viaje.distancia_km = "123.456789".parse().unwrap();
    viaje.precio_final = "48990.55".parse().unwrap();

    let json = serde_json::to_string(&viaje).unwrap();
    assert!(
        json.contains("\"123.456789\""),
        "los decimales van como texto"
    );

    let vuelta: ViajeSync = serde_json::from_str(&json).unwrap();
    assert_eq!(vuelta, viaje);
}
