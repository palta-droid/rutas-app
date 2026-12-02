# CLAUDE.md

Guía para trabajar en **Rutas App**. Léela antes de tocar el código: resume la
arquitectura, las convenciones y las reglas que no son evidentes a simple vista.

## Qué es

App para calcular cuánto cobrar por una ruta y llevar el historial de viajes.
Cada viaje guarda un **snapshot** congelado de las variables usadas, así el
historial no cambia si después se editan precios o configuración.

**Stack:** Rust + Tauri 2 + Svelte 5 (runes) + TypeScript + SQLite. Hay build de
escritorio (Linux/Windows/macOS) y móvil Android en desarrollo (iOS pendiente).

## Arquitectura: la regla de capas (crítica)

La separación en crates es una decisión de diseño deliberada y **no debe
romperse**:

| Capa | Depende de | Regla |
|---|---|---|
| `crates/ruta-core` | solo `rust_decimal`, `serde` | **100 % puro**: tipos, validaciones y fórmulas. Sin BD, red, archivos ni GUI. |
| `crates/ruta-sync` | `ruta-core` | **Puro**: fusión de snapshots entre dispositivos. Sin I/O. |
| `crates/ruta-db` | `ruta-core`, `ruta-sync`, `rusqlite` | Solo SQLite y tipos del núcleo. Sin Tauri. |
| `src-tauri` | `ruta-core`, `ruta-db`, `tauri` | **Comandos delgados**: traducen entre el frontend y los crates. La lógica de negocio vive abajo. |
| `src/` (Svelte) | nada de Rust | Se comunica con el backend **solo** vía IPC (`invoke`). |

Consecuencias prácticas:

- No agregues lógica de cálculo o validación en `src-tauri/src/commands/*`; va
  en `ruta-core` con su test.
- No importes `rusqlite` en `ruta-core`, ni `tauri` en `ruta-db`.
- `ruta-core` y `ruta-db` se testean con `cargo test -p ...` **sin** compilar
  Tauri ni GTK/WebKit. Mantén eso.

## Estructura

```
crates/
  ruta-core/src/    calculo.rs, dinero.rs, modelos.rs, reportes.rs, error.rs
  ruta-db/src/      viajes.rs, vehiculos.rs, configuracion.rs, sync.rs,
                    migraciones.rs, valor.rs, error.rs, lib.rs
  ruta-sync/src/    lib.rs (merge LWW + tombstones)
src-tauri/src/
  commands/         calculo, viajes, vehiculos, configuracion, reportes,
                    sistema, salud, sync, error, mod.rs
  export/           csv.rs, pdf.rs
  sincronizacion.rs transporte (Supabase / carpeta / SAF) + bucle de 15 s
  supabase.rs       auth, refresh y PostgREST
  saf.rs            puente con el selector SAF de Android
  lib.rs            registro de comandos y plugins
src/
  App.svelte        shell: navegación + estado del backend
  lib/              Calculadora, Historial, Vehiculos, Configuracion,
                    Reportes, Panel, Onboarding, Desglose, DetalleViaje,
                    CampoNumero, NavegacionMovil, ipc.ts, numeros.ts,
                    formato.ts, config.ts, vistas.ts, menuMovil.ts, ...
supabase/           schema.sql + README (modo cuenta)
```

## Comandos

```bash
npm install              # dependencias del frontend
npm run dev              # solo UI en el navegador (SIN backend)
npm run desktop:dev      # app de escritorio (Tauri + Vite, habilita IPC)
npm run desktop:build    # instalador de release

cargo test -p ruta-core          # fórmulas (rápido, sin GTK)
cargo test -p ruta-db            # SQLite en memoria (rápido, sin GTK)
cargo test -p rutas-app --lib    # comandos + export (requiere libs de Tauri)

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
npm run check            # svelte-check + tsc
```

Mobile (Android):

```bash
npm run android:init     # una sola vez (versionar gen/android)
npm run android:dev
npm run android:build    # APK debug
npm run android:release  # AAB firmado
```

## Convenciones

### Rust

- **Comentarios en español**, con `//!` para módulos y `//` para detalles. No
  traduzcas los comentarios existentes; mantén el idioma.
- **Dinero con `rust_decimal::Decimal`**, nunca `f64`. En SQLite los decimales se
  guardan como **TEXT** (ver `ruta-db/src/valor.rs`: `texto()` / `decimal()`).
- **Errores de validación**: los comandos devuelven
  `Result<T, Vec<ErrorValidacion>>` con `ErrorValidacion { campo, mensaje }`. La
  UI mapea `campo` a su input. Usa `ErrorValidacion::nuevo(campo, mensaje)`.
- **Comandos delgados**: `#[tauri::command]` solo delega (ver `commands/calculo.rs`).
  Cada comando nuevo se registra en `src-tauri/src/lib.rs` (`invoke_handler`) y
  se tipa en `src/lib/ipc.ts`.
- **Conexión a BD**: `Db` envuelve `Mutex<Connection>`; en un comando haz
  `let con = db.con();` y suelta el guard cuanto antes. No guardes `MutexGuard`
  a través de `await`.
- **Migraciones**: versionadas con `PRAGMA user_version`. Para cambiar el esquema
  agrega un archivo nuevo en `crates/ruta-db/migrations/` y una entrada al final
  de `MIGRACIONES` (en `migraciones.rs`). **Nunca** edites una migración ya
  publicada.

### Frontend (Svelte 5 + TS)

- Se usa **runes**, no la sintaxis antigua: `$state`, `$derived`, `$props`,
  `$effect`. Componentes con `<script lang="ts">`.
- Todo el IPC pasa por `src/lib/ipc.ts` (tipos + wrappers de `invoke`). No llames
  a `invoke` directo desde los componentes.
- **UI en español** (etiquetas, mensajes, placeholders).
- **Moneda CLP sin decimales**: formateo en `src/lib/formato.ts` (`pesos()`,
  `numero()`); parseo de inputs en `src/lib/numeros.ts` (`numeroDeTexto()`,
  `textoDeNumero()`), que acepta coma decimal.
- Inputs numéricos con `lib/CampoNumero.svelte` (sufijo + error inline), no un
  `<input>` suelto.
- Estilos con CSS scoped por componente y variables globales en `src/app.css`
  (`--acento`, `--borde`, `--peligro`, etc.). El layout móvil se activa a
  **900 px** (barra inferior `NavegacionMovil.svelte`).
- `menuMovil.ts` es un store writable para la hoja "Más"; el resto del estado es
  local con runes.

## Reglas de dominio (acordadas y cubiertas por tests)

Ver `crates/ruta-core/src/lib.rs` y `dinero.rs` para la fuente de verdad.

```
litros            = distancia_km / rendimiento_km_l
costo_combustible = litros × precio_litro
costo_conduccion  = horas × tarifa_hora
costo_total       = combustible + conducción + adicionales
ganancia          = costo_total × %ganancia
precio_cliente    = costo_total + ganancia
precio_final      = precio_cliente × (1 + %recargo_nocturno)
```

- Consumo en **km/L**; horas de conducción las ingresa el usuario.
- **Nocturno** es un checkbox manual; el recargo solo aplica si está marcado.
- **Redondeo**: cada línea monetaria se redondea una sola vez al peso (mitad
  **alejándose de cero**); los totales suman líneas ya redondeadas para que el
  desglose cuadre. Todo pasa por `redondear_peso()`.
- Sin IVA: el precio final es el monto a cobrar.

## Modelo de datos y sync

- **Snapshot**: `viajes` guarda las variables de entrada y el resultado
  calculado. `guardar_viaje` recibe la entrada y **el backend recalcula** con
  `ruta-core`; el frontend no puede inyectar montos.
- Defaults de la calculadora: **configuración global** (precio combustible, %
  ganancia, % recargo) y luego el **vehículo activo** (más específico, gana).
- Claves no definidas en `configuracion` → `Configuracion::default()` = todo en
  **0** (`obtener_configuracion`). No hay distinción entre "sin definir" y "0".
- Sync: cada dispositivo escribe su snapshot JSON (`rutas-<device_id>.json`) y
  fusiona los demás localmente. Merge idempotente/conmutativo: viajes inmutables
  por `uuid` + `updated_at` (desempate `updated_by`), vehículos/configuración
  last-write-wins, borrados por tombstones.

## Errores comunes / gotchas

- `@tauri-apps/api` y el crate `tauri` deben ir en la **misma versión minor**
  (hoy 2.12); `tauri build` aborta si no coinciden. `tauri-plugin-sharekit` está
  fijado a `=0.4.0-rc.8`.
- `npm run dev` corre **sin backend**: sirve para layout, no para cálculo. Para
  funcionalidad real usa `npm run desktop:dev`.
- No copies el `.sqlite3` con la app abierta (WAL): para respaldo portable usa
  `exportar_sync` / `importar_sync` (JSON).
- La publishable key de Supabase es pública y va en `VITE_SUPABASE_*`; la secret
  key **no** se usa en la app (RLS aísla a los usuarios).
- Subir versión para release: `package.json`, `Cargo.toml`,
  `src-tauri/tauri.conf.json` y el `versionCode` de Android.
- En Android la carpeta SAF puede perder el permiso; hay que volver a elegirla.

## Referencias

- `PLAN.md` — plan original del MVP (escritorio).
- `PLAN-MOVIL.md` — plan de móvil, estado por fases.
- `README.md` — documentación extensa (sync, Supabase, empaquetado, firma, datos).
- `supabase/README.md` — puesta en marcha del modo cuenta.
