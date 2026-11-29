//! Fusión de datos entre dispositivos.
//!
//! Cada dispositivo exporta un [`Snapshot`] con **todo** su estado y lo fusiona
//! con los snapshots de los demás. El merge es idempotente y conmutativo: no
//! importa el orden en que lleguen los archivos, todos convergen al mismo
//! resultado.
//!
//! Reglas:
//! - Los viajes son inmutables: si el `uuid` no existe se inserta; si existe,
//!   gana la versión más nueva (`updated_at`, desempate por `updated_by`).
//! - Los borrados viajan como [`Tombstone`]; un tombstone más nuevo que el
//!   registro lo elimina, y una edición más nueva que el tombstone lo resucita.
//! - Vehículos y configuración usan *last write wins* por `updated_at`.
//!
//! El crate es puro: no toca SQLite, archivos ni red. La persistencia vive en
//! `ruta-db` y el transporte (carpeta, HTTP) en la capa Tauri.

use rust_decimal::Decimal;
use ruta_core::CostoAdicional;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Versión del formato de snapshot que entiende este crate.
pub const VERSION: u32 = 1;

/// Un viaje tal como viaja entre dispositivos.
///
/// No incluye los ids locales (`id`, `vehiculo_id`): esos son propios de cada
/// base. La referencia al vehículo va por `vehiculo_uuid`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViajeSync {
    pub uuid: String,
    pub updated_at: String,
    pub updated_by: String,
    pub vehiculo_uuid: Option<String>,
    pub fecha: String,
    pub origen: String,
    pub destino: String,

    pub distancia_km: Decimal,
    pub precio_combustible_l: Decimal,
    pub rendimiento_km_l: Decimal,
    pub horas_conduccion: Decimal,
    pub tarifa_hora: Decimal,
    pub porcentaje_ganancia: Decimal,
    pub recargo_nocturno_pct: Decimal,
    pub es_nocturno: bool,

    pub litros: Decimal,
    pub costo_combustible: Decimal,
    pub costo_conduccion: Decimal,
    pub costos_adicionales_total: Decimal,
    pub costo_total: Decimal,
    pub ganancia: Decimal,
    pub recargo_nocturno: Decimal,
    pub precio_final: Decimal,

    #[serde(default)]
    pub costos_adicionales: Vec<CostoAdicional>,
    pub notas: String,
    pub created_at: String,
}

/// Un perfil de vehículo tal como viaja entre dispositivos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehiculoSync {
    pub uuid: String,
    pub updated_at: String,
    pub updated_by: String,
    pub nombre: String,
    pub rendimiento_km_l: Decimal,
    pub tarifa_hora: Decimal,
    pub porcentaje_ganancia: Decimal,
    pub recargo_nocturno_pct: Decimal,
    pub activo: bool,
    pub creado_en: String,
}

/// Un par clave/valor de configuración con su marca de versión.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSync {
    pub clave: String,
    pub valor: String,
    pub updated_at: String,
    pub updated_by: String,
}

/// Entidad a la que se refiere un tombstone.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Entidad {
    #[default]
    Viaje,
    Vehiculo,
}

impl Entidad {
    pub fn como_str(self) -> &'static str {
        match self {
            Entidad::Viaje => "viaje",
            Entidad::Vehiculo => "vehiculo",
        }
    }

    pub fn desde_str(valor: &str) -> Option<Self> {
        match valor {
            "viaje" => Some(Entidad::Viaje),
            "vehiculo" => Some(Entidad::Vehiculo),
            _ => None,
        }
    }
}

/// Marca de un borrado. Sin ella, un dispositivo que no vio el borrado
/// resucitaría la fila en el siguiente sync.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tombstone {
    pub entidad: Entidad,
    pub uuid: String,
    pub deleted_at: String,
    pub updated_by: String,
}

/// Estado completo de un dispositivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub version: u32,
    /// Identificador estable de la instalación que generó el archivo.
    pub device_id: String,
    /// Nombre legible, solo para mostrar en la UI.
    pub device_name: String,
    /// Momento de generación, RFC 3339 UTC.
    pub generated_at: String,
    pub viajes: Vec<ViajeSync>,
    pub vehiculos: Vec<VehiculoSync>,
    pub configuracion: Vec<ConfigSync>,
    pub tombstones: Vec<Tombstone>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            version: VERSION,
            device_id: String::new(),
            device_name: String::new(),
            generated_at: String::new(),
            viajes: Vec::new(),
            vehiculos: Vec::new(),
            configuracion: Vec::new(),
            tombstones: Vec::new(),
        }
    }
}

impl Snapshot {
    pub fn nuevo(device_id: impl Into<String>, device_name: impl Into<String>) -> Self {
        Self {
            device_id: device_id.into(),
            device_name: device_name.into(),
            ..Self::default()
        }
    }

    /// Fusiona `otro` dentro de este snapshot.
    ///
    /// Es idempotente (fusionar dos veces el mismo snapshot no cambia nada) y
    /// conmutativo en los datos (fusionar A con B da lo mismo que B con A).
    pub fn fusionar(&mut self, otro: &Snapshot) {
        let mut indices: HashMap<String, usize> = self
            .viajes
            .iter()
            .enumerate()
            .map(|(i, viaje)| (viaje.uuid.clone(), i))
            .collect();

        for remoto in &otro.viajes {
            match indices.get(&remoto.uuid).copied() {
                Some(i) => {
                    let local = &mut self.viajes[i];
                    if gana(
                        &remoto.updated_at,
                        &remoto.updated_by,
                        &local.updated_at,
                        &local.updated_by,
                    ) {
                        *local = remoto.clone();
                    }
                }
                None => {
                    indices.insert(remoto.uuid.clone(), self.viajes.len());
                    self.viajes.push(remoto.clone());
                }
            }
        }

        let mut indices: HashMap<String, usize> = self
            .vehiculos
            .iter()
            .enumerate()
            .map(|(i, vehiculo)| (vehiculo.uuid.clone(), i))
            .collect();

        for remoto in &otro.vehiculos {
            match indices.get(&remoto.uuid).copied() {
                Some(i) => {
                    let local = &mut self.vehiculos[i];
                    if gana(
                        &remoto.updated_at,
                        &remoto.updated_by,
                        &local.updated_at,
                        &local.updated_by,
                    ) {
                        *local = remoto.clone();
                    }
                }
                None => {
                    indices.insert(remoto.uuid.clone(), self.vehiculos.len());
                    self.vehiculos.push(remoto.clone());
                }
            }
        }

        let mut indices: HashMap<String, usize> = self
            .configuracion
            .iter()
            .enumerate()
            .map(|(i, config)| (config.clave.clone(), i))
            .collect();

        for remoto in &otro.configuracion {
            match indices.get(&remoto.clave).copied() {
                Some(i) => {
                    let local = &mut self.configuracion[i];
                    if gana(
                        &remoto.updated_at,
                        &remoto.updated_by,
                        &local.updated_at,
                        &local.updated_by,
                    ) {
                        *local = remoto.clone();
                    }
                }
                None => {
                    indices.insert(remoto.clave.clone(), self.configuracion.len());
                    self.configuracion.push(remoto.clone());
                }
            }
        }

        let mut indices: HashMap<(Entidad, String), usize> = self
            .tombstones
            .iter()
            .enumerate()
            .map(|(i, t)| ((t.entidad, t.uuid.clone()), i))
            .collect();

        for remoto in &otro.tombstones {
            let clave = (remoto.entidad, remoto.uuid.clone());
            match indices.get(&clave).copied() {
                Some(i) => {
                    let local = &mut self.tombstones[i];
                    if gana(
                        &remoto.deleted_at,
                        &remoto.updated_by,
                        &local.deleted_at,
                        &local.updated_by,
                    ) {
                        *local = remoto.clone();
                    }
                }
                None => {
                    indices.insert(clave, self.tombstones.len());
                    self.tombstones.push(remoto.clone());
                }
            }
        }

        self.normalizar();
        self.ordenar();
    }

    /// Deja un solo ganador por `uuid`: o el registro, o su tombstone.
    fn normalizar(&mut self) {
        let tombstones = &self.tombstones;
        self.viajes.retain(|viaje| {
            !tombstones.iter().any(|t| {
                t.entidad == Entidad::Viaje
                    && t.uuid == viaje.uuid
                    && gana_o_igual(
                        &t.deleted_at,
                        &t.updated_by,
                        &viaje.updated_at,
                        &viaje.updated_by,
                    )
            })
        });

        let tombstones = &self.tombstones;
        self.vehiculos.retain(|vehiculo| {
            !tombstones.iter().any(|t| {
                t.entidad == Entidad::Vehiculo
                    && t.uuid == vehiculo.uuid
                    && gana_o_igual(
                        &t.deleted_at,
                        &t.updated_by,
                        &vehiculo.updated_at,
                        &vehiculo.updated_by,
                    )
            })
        });

        let viajes = &self.viajes;
        let vehiculos = &self.vehiculos;
        self.tombstones.retain(|t| {
            let registro = match t.entidad {
                Entidad::Viaje => viajes
                    .iter()
                    .find(|v| v.uuid == t.uuid)
                    .map(|v| (&v.updated_at, &v.updated_by)),
                Entidad::Vehiculo => vehiculos
                    .iter()
                    .find(|v| v.uuid == t.uuid)
                    .map(|v| (&v.updated_at, &v.updated_by)),
            };

            match registro {
                // Solo se descarta el tombstone si el registro es estrictamente
                // más nuevo; en empate gana el borrado.
                Some((updated_at, updated_by)) => {
                    !gana(updated_at, updated_by, &t.deleted_at, &t.updated_by)
                }
                None => true,
            }
        });
    }

    /// Ordena para que dos snapshots equivalentes se serialicen igual.
    fn ordenar(&mut self) {
        self.viajes.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        self.vehiculos.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        self.configuracion.sort_by(|a, b| a.clave.cmp(&b.clave));
        self.tombstones
            .sort_by(|a, b| (a.entidad, &a.uuid).cmp(&(b.entidad, &b.uuid)));
    }
}

/// `true` si la versión de `a` es estrictamente más nueva que la de `b`.
pub fn gana(a_ts: &str, a_por: &str, b_ts: &str, b_por: &str) -> bool {
    (a_ts, a_por) > (b_ts, b_por)
}

/// `true` si la versión de `a` es más nueva o igual que la de `b`.
pub fn gana_o_igual(a_ts: &str, a_por: &str, b_ts: &str, b_por: &str) -> bool {
    (a_ts, a_por) >= (b_ts, b_por)
}
