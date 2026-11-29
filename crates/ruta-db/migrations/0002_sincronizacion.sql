-- Metadatos de sincronización (v2).
--
-- Cada fila recibe un `uuid` estable entre dispositivos, la marca de la última
-- escritura (`updated_at`, `updated_by`) y, en los viajes, el uuid del vehículo
-- usado. Los ids locales siguen siendo la clave de la app; el uuid es la clave
-- del sync.
--
-- Los borrados no se marcan en la fila: se guardan en `sync_tombstones` para
-- conservar el comportamiento actual (borrado real, cascada incluida) y aun así
-- poder propagar la eliminación a los demás dispositivos.

ALTER TABLE vehiculos ADD COLUMN uuid TEXT;
ALTER TABLE vehiculos ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
ALTER TABLE vehiculos ADD COLUMN updated_by TEXT NOT NULL DEFAULT '';

UPDATE vehiculos
   SET uuid = lower(hex(randomblob(16))),
       updated_at = COALESCE(NULLIF(creado_en, ''), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_by = 'migracion'
 WHERE uuid IS NULL;

CREATE UNIQUE INDEX idx_vehiculos_uuid ON vehiculos (uuid);

ALTER TABLE viajes ADD COLUMN uuid TEXT;
ALTER TABLE viajes ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
ALTER TABLE viajes ADD COLUMN updated_by TEXT NOT NULL DEFAULT '';
ALTER TABLE viajes ADD COLUMN vehiculo_uuid TEXT;

UPDATE viajes
   SET uuid = lower(hex(randomblob(16))),
       updated_at = COALESCE(NULLIF(created_at, ''), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_by = 'migracion'
 WHERE uuid IS NULL;

UPDATE viajes
   SET vehiculo_uuid = (SELECT v.uuid FROM vehiculos v WHERE v.id = viajes.vehiculo_id)
 WHERE vehiculo_uuid IS NULL;

CREATE UNIQUE INDEX idx_viajes_uuid ON viajes (uuid);
CREATE INDEX idx_viajes_vehiculo_uuid ON viajes (vehiculo_uuid);

ALTER TABLE configuracion ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
ALTER TABLE configuracion ADD COLUMN updated_by TEXT NOT NULL DEFAULT '';

UPDATE configuracion
   SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
       updated_by = 'migracion'
 WHERE updated_at = '';

CREATE TABLE sync_tombstones (
    entidad    TEXT NOT NULL,
    uuid       TEXT NOT NULL,
    deleted_at TEXT NOT NULL,
    updated_by TEXT NOT NULL,
    PRIMARY KEY (entidad, uuid)
);

-- Estado del dispositivo: `device_id`, `device_name` y lo que necesite el
-- transporte (por ejemplo, la carpeta elegida y el último sync).
CREATE TABLE sync_estado (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
);
