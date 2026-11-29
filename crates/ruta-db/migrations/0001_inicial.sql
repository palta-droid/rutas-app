-- Esquema inicial (v1).
--
-- Convención de tipos: todos los `Decimal` se guardan como TEXT para no perder
-- precisión (SQLite no tiene decimales exactos). Los montos en CLP son enteros,
-- pero se guardan igual como TEXT para tener un solo criterio de lectura.
-- Los agregados de reportes se calculan en Rust con `Decimal`, no con SUM().

CREATE TABLE vehiculos (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre               TEXT    NOT NULL,
    rendimiento_km_l     TEXT    NOT NULL,
    tarifa_hora          TEXT    NOT NULL,
    porcentaje_ganancia  TEXT    NOT NULL,
    recargo_nocturno_pct TEXT    NOT NULL,
    activo               INTEGER NOT NULL DEFAULT 1,
    creado_en            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- Snapshot completo del viaje: los valores usados se congelan aquí.
CREATE TABLE viajes (
    id                        INTEGER PRIMARY KEY AUTOINCREMENT,
    fecha                     TEXT    NOT NULL,
    origen                    TEXT    NOT NULL DEFAULT '',
    destino                   TEXT    NOT NULL DEFAULT '',
    vehiculo_id               INTEGER REFERENCES vehiculos (id) ON DELETE SET NULL,

    -- Variables de entrada tal como se usaron
    distancia_km              TEXT    NOT NULL,
    precio_combustible_l      TEXT    NOT NULL,
    rendimiento_km_l          TEXT    NOT NULL,
    horas_conduccion          TEXT    NOT NULL,
    tarifa_hora               TEXT    NOT NULL,
    porcentaje_ganancia       TEXT    NOT NULL,
    recargo_nocturno_pct      TEXT    NOT NULL,
    es_nocturno               INTEGER NOT NULL DEFAULT 0,

    -- Resultado tal como se calculó
    litros                    TEXT    NOT NULL,
    costo_combustible         TEXT    NOT NULL,
    costo_conduccion          TEXT    NOT NULL,
    costos_adicionales_total  TEXT    NOT NULL,
    costo_total               TEXT    NOT NULL,
    ganancia                  TEXT    NOT NULL,
    recargo_nocturno          TEXT    NOT NULL,
    precio_final              TEXT    NOT NULL,

    notas                     TEXT    NOT NULL DEFAULT '',
    created_at                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX idx_viajes_fecha ON viajes (fecha DESC, id DESC);
CREATE INDEX idx_viajes_vehiculo ON viajes (vehiculo_id);

CREATE TABLE viajes_costos_adicionales (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    viaje_id INTEGER NOT NULL REFERENCES viajes (id) ON DELETE CASCADE,
    concepto TEXT    NOT NULL,
    monto    TEXT    NOT NULL
);

CREATE INDEX idx_adicionales_viaje ON viajes_costos_adicionales (viaje_id);

-- Pares clave/valor para los defaults globales.
CREATE TABLE configuracion (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
);
