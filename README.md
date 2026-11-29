# Rutas App

App de escritorio para calcular el costo de una ruta y llevar historial de
viajes. Repositorio: <https://github.com/palta-droid/rutas-app>. Cada viaje guarda un **snapshot** de las variables usadas, de modo que
el historial sigue siendo fiel aunque después cambien los precios o la
configuración.

Rust + Tauri 2 + Svelte 5 + SQLite. El plan del MVP está en [`PLAN.md`](PLAN.md)
y el de las versiones móviles en [`PLAN-MOVIL.md`](PLAN-MOVIL.md).

## Estructura

```
rutas-app/
├─ crates/ruta-core/      # Lógica pura: fórmulas, validaciones, modelos
│  ├─ src/calculo.rs
│  ├─ src/dinero.rs
│  ├─ src/modelos.rs
│  └─ tests/formulas.rs
├─ crates/ruta-db/        # Persistencia SQLite (sin Tauri)
│  ├─ migrations/0001_inicial.sql
│  ├─ src/vehiculos.rs
│  ├─ src/viajes.rs
│  ├─ src/configuracion.rs
│  └─ tests/persistencia.rs
├─ src-tauri/             # Backend Tauri: inicializa la BD y expone comandos
│  ├─ src/commands/
│  ├─ src/export/         # CSV (csv) y PDF (printpdf)
│  ├─ capabilities/
│  └─ tauri.conf.json
├─ src/                   # Frontend Svelte 5 + TypeScript
│  ├─ App.svelte          # Shell: navegación + panel de estado
│  └─ lib/
│     ├─ Calculadora.svelte   # Formulario con desglose en vivo
│     ├─ Historial.svelte     # Tabla de viajes con filtros y detalle
│     ├─ Vehiculos.svelte     # CRUD de perfiles de vehículo
│     ├─ Configuracion.svelte # Defaults globales
│     ├─ Reportes.svelte      # Totales por período y exportación
│     ├─ Desglose.svelte      # Tabla de costos reutilizable
│     ├─ CampoNumero.svelte   # Input con sufijo y error inline
│     ├─ numeros.ts           # Parseo/formateo de los inputs
│     └─ ipc.ts               # Puente tipado con los comandos Tauri
├─ Cargo.toml             # Workspace Rust
└─ package.json
```

> **Nota de diseño:** el plan original ubicaba el núcleo en `src-tauri/src/core/` y
> la persistencia en `src-tauri/src/db/`. Se movieron a crates propios
> (`crates/ruta-core` y `crates/ruta-db`) por dos razones: se pueden testear sin
> compilar Tauri ni necesitar GTK/WebKit, y queda imposible que la lógica importe
> base de datos o GUI por accidente. La regla se mantiene: `ruta-core` es 100 %
> puro, `ruta-db` solo conoce SQLite y tipos del núcleo, y `src-tauri` los une.

## Base de datos

`ruta-db` abre el archivo (`Db::abrir`), aplica PRAGMAs (FK activas, WAL) y corre
las migraciones pendientes usando `PRAGMA user_version`. La app guarda el archivo
en el directorio de datos de Tauri: `.../cl.apprutas.desktop/rutas.sqlite3`.

- **Migraciones versionadas**: `migrations/0001_inicial.sql`; para un cambio se
  agrega un archivo nuevo y una entrada en `MIGRACIONES` (nunca se edita una ya
  publicada). Si la base viene de una versión más nueva, se rechaza con
  `ErrorDb::EsquemaFuturo` en vez de corromper datos.
- **Decimales como TEXT**: SQLite no tiene decimales exactos; guardar `TEXT` y
  leer con `Decimal` evita pérdida de precisión. Los reportes agregarán en Rust.
- **Snapshot**: `viajes` guarda cada variable usada y el resultado calculado.
  Borrar un vehículo deja `vehiculo_id = NULL`; borrar un viaje elimina sus
  costos adicionales por cascada.
- **Transacciones**: guardar un viaje escribe la cabecera y sus adicionales en
  una sola transacción.
- **El backend recalcula**: `guardar_viaje` recibe las variables de entrada y
  arma el snapshot con `ruta-core`; el frontend no puede inyectar montos.

## UI

El frontend se comunica con Rust solo por IPC (`invoke`). La calculadora recalcula
con un debounce de 120 ms mientras se escribe, muestra los errores de validación
del backend junto a cada campo y descarta respuestas viejas si el usuario escribe
rápido.

`npm run dev` abre la UI en el navegador, pero **sin backend**: sirve para revisar
layout y estilos. Para usar la calculadora hay que abrir la app de escritorio con
`npm run desktop:dev` (Tauri carga esa misma URL y habilita el IPC).

## Requisitos

- Rust estable ≥ 1.92 (`rustup`), Node ≥ 20.
- Dependencias de sistema de Tauri (Ubuntu/Debian):

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Mantén `@tauri-apps/api` y el crate `tauri` en la misma versión minor: `tauri build`
aborta si no coinciden. Hoy el proyecto está en la línea 2.12 (el plugin de diálogo
todavía no es compatible con la 2.13 por un choque de `gtk-sys`).

## Comandos

```bash
npm install                 # dependencias del frontend
npm run desktop:dev         # abre la app de escritorio (Tauri + Vite)
npm run dev                 # solo frontend en el navegador (sin backend)
npm run desktop:build       # instalador de release

cargo test -p ruta-core     # tests de las fórmulas (rápido, sin GTK)
cargo test -p ruta-db       # tests de SQLite en memoria (rápido, sin GTK)
cargo test -p rutas-app --lib  # comandos y export CSV/PDF (requiere libs de Tauri)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
npm run check               # svelte-check + tsc
```

## Reportes y exportación

La pantalla de Reportes pide al backend los viajes del período (rangos rápidos:
este mes, mes anterior, este año, año anterior) y muestra facturado, costos,
ganancia, viajes, distancia, combustible y promedios, más una tabla por mes.

- **CSV**: separador `;` y BOM UTF-8 para que Excel en español lo abra bien;
  incluye todas las variables del snapshot y los costos adicionales aplanados.
- **PDF**: A4 con `printpdf` y fuentes estándar (sin embeber). Cabecera, tarjetas,
  detalle del período y tabla mensual; si hay más de 16 meses, agrega páginas de
  continuación.
- El diálogo para elegir dónde guardar usa `tauri-plugin-dialog`
  (permiso `dialog:default`). La escritura del archivo la hace Rust.

Ambos exports respetan el rango de fechas elegido.

## Defaults y vehículos

La calculadora se precarga al abrirse: primero con la **configuración global**
(precio del combustible, % de ganancia y % de recargo) y luego, si hay un
vehículo activo, con los valores del **perfil** (rendimiento, tarifa y ambos
porcentajes). El perfil gana porque es más específico.

El selector permite cambiar de vehículo o trabajar sin perfil. El `vehiculo_id`
elegido se guarda en el viaje, pero los valores quedan congelados en el snapshot:
editar o borrar el vehículo después no altera el historial.

## Empaquetado

```bash
npm run desktop:build
```

Genera el instalador del sistema actual en `target/release/bundle/`:

- **Linux**: `.deb` y `.AppImage` (requiere las mismas libs de sistema que en desarrollo).
- **Windows**: `.msi` (WiX) y `.exe` (NSIS).
- **macOS**: `.dmg` (sin firmar).

Tauri no genera instaladores cruzados: el de Windows se compila en Windows. Para no
depender de una máquina de cada sistema, el workflow `Release` compila en
Ubuntu, Windows y macOS y adjunta los artefactos a una release **draft** al
publicar un tag:

```bash
git tag v0.1.0
git push origin v0.1.0
```

## Móvil (en desarrollo)

El proyecto incluye la base para Android/iOS, la UI adaptativa, la exportación
por hoja de compartir y la integración nativa (fases 1, 2, 4, 5 y 6 de
[`PLAN-MOVIL.md`](PLAN-MOVIL.md)). El motor de cálculo, la persistencia y los tests
de Rust se comparten sin cambios.

Requisitos: Android Studio con SDK/NDK/JDK y los targets de Rust
(`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`).

```bash
npm run android:init     # una sola vez: genera src-tauri/gen/android (versionar)
npm run android:dev      # dispositivo/emulador con recarga en vivo
npm run android:build    # APK debug
npm run android:release  # AAB para la tienda
```

En móvil la navegación pasa a una barra inferior (Inicio, Calcular, Historial,
Más) y las tablas se muestran como tarjetas. La exportación CSV/PDF escribe en la
caché de la app y abre la **hoja de compartir** del sistema (ShareKit); en
escritorio se mantiene el diálogo de guardar.

Integración móvil:

- **Botón/gesto atrás**: cierra la hoja "Más"; si no está abierta, vuelve al
  Panel; en el Panel sale de la app (permiso `core:app:allow-exit`).
- **Rotación**: el layout móvil se usa hasta 900 px de ancho, así que también
  cubre tablet y teléfono en horizontal.
- **Safe areas**: `viewport-fit=cover` + `env(safe-area-inset-*)` en la barra
  inferior y el contenido.
- **Ciclo de vida**: al volver del segundo plano (`tauri://resumed`) el Panel
  refresca sus estadísticas.

Ajustes nativos opcionales después de `npm run android:init`:

- Bloquear orientación: `android:screenOrientation="portrait"` en la actividad
  `MainActivity` de `gen/android/app/src/main/AndroidManifest.xml`.
- Barra de estado/splash: colores en
  `gen/android/app/src/main/res/values/styles.xml` (y `LaunchScreen` en iOS).
- La hoja de compartir usa `tauri-plugin-sharekit` **0.4.0-rc.8** (fijado). Si se
  actualiza, revisar la API y el permiso móvil.

### Firma y Play Store

1. Crea el keystore **una sola vez** y guárdalo fuera del repositorio (respáldalo;
   sin él no puedes actualizar la app):

```bash
keytool -genkey -v -keystore upload-keystore.jks -keyalg RSA -keysize 2048 \
  -validity 10000 -alias upload
```

2. Copia `keystore.properties.example` a `src-tauri/gen/android/keystore.properties`
   y ajusta la ruta y la contraseña.

3. Inicializa el proyecto y aplica la configuración de firma:

```bash
npm run android:init
npm run android:sign     # idempotente; solo firma si existe keystore.properties
npm run android:release  # AAB firmado
```

El AAB queda en `src-tauri/gen/android/app/build/outputs/bundle/release/`.
`*.jks`, `*.keystore` y `keystore.properties` están en `.gitignore`.

4. En Play Console: crea la app, sube el AAB a **Internal testing** y añade
   testers. Cada subida necesita un `versionCode` mayor: cambia
   `bundle.android.versionCode` en `tauri.conf.json` o pásalo con
   `--config`. Se recomienda activar **Play App Signing** (el keystore local es
   la *upload key*).

5. CI: el workflow **Android** (`.github/workflows/android.yml`) se puede
   ejecutar a mano (APK debug o AAB) o al publicar un tag `v*`, donde firma y
   adjunta el AAB a la release. Secretos necesarios para firmar:
   `ANDROID_KEY_BASE64` (`base64 -w0 upload-keystore.jks`),
   `ANDROID_KEY_ALIAS` y `ANDROID_KEY_PASSWORD`. Sin secretos, el APK debug
   manual sigue funcionando.

iOS (fase 7) requiere macOS. Falta validar en un dispositivo físico y probar el
runner de Android y la publicación en Play Console.

## Datos y respaldo

La base SQLite vive en el directorio de datos de la app (el identificador técnico
`cl.apprutas.desktop` se mantiene para no perder los datos ya guardados):

| Sistema | Ruta |
|---|---|
| Linux | `~/.local/share/cl.apprutas.desktop/rutas.sqlite3` |
| Windows | `%APPDATA%\cl.apprutas.desktop\rutas.sqlite3` |
| macOS | `~/Library/Application Support/cl.apprutas.desktop/rutas.sqlite3` |

Para respaldar o mover los datos, copia ese archivo con la app cerrada. Si quieres
empezar de cero, bórralo: al abrir la app se recrea con las migraciones.

## Problemas conocidos

### En WSL no abre la ventana (`Failed to initialize GTK`)

Es un fallo de **WSLg**, el servidor gráfico de WSL, no de la app. En los logs
`/mnt/wslg/stderr.log` se ve `weston … terminated with signal 6` y
`exited more than 10 times in 60 seconds, not starting it again`: el compositor
murió (bug de portapapeles de WSLg) y dejó los sockets `wayland-0` y `X0`
cerrados. Cualquier app GTK falla igual, no solo esta.

Desde **PowerShell** (Windows):

```powershell
wsl --shutdown
```

Vuelve a abrir Ubuntu y ejecuta `npm run desktop:dev`. Si se repite, actualiza
WSL con `wsl --update`.

La app hace una comprobación previa y, en ese caso, imprime este diagnóstico en
vez del panic de GTK.

## Decisiones de cálculo

Estas decisiones están implementadas y cubiertas por tests:

| Tema | Decisión |
|---|---|
| Consumo | **km/L** |
| Horas de conducción | Las ingresa el usuario |
| Nocturno | Checkbox manual; el recargo solo aplica si está marcado |
| Base del recargo | Precio al cliente (costo + ganancia) |
| Moneda | CLP sin decimales, redondeo al peso (mitad hacia arriba) |
| IVA | No se agrega; el precio final es el monto a cobrar |

Fórmulas:

```
litros            = distancia_km / rendimiento_km_l
costo_combustible = litros × precio_litro
costo_conduccion  = horas × tarifa_hora
costo_total       = combustible + conducción + adicionales
ganancia          = costo_total × %ganancia
precio_cliente    = costo_total + ganancia
precio_final      = precio_cliente × (1 + %recargo_nocturno)
```

Cada línea monetaria se redondea una sola vez al peso y los totales se forman
sumando líneas ya redondeadas, así el desglose siempre cuadra con el total.

## Estado del proyecto

| Fase | Estado |
|---|---|
| 1. Base (Tauri + estructura + CI) | ✅ |
| 2. Core de cálculo con tests | ✅ |
| 3. Persistencia SQLite | ✅ |
| 4. UI de cálculo | ✅ |
| 5. Registro e historial | ✅ |
| 6. Vehículos y configuración | ✅ |
| 7. Reportes y export CSV/PDF | ✅ |
| 8. Pulido e instalador | ✅ |

Estado móvil:

| Plataforma / etapa | Estado |
|---|---|
| Android (base, UI adaptativa, compartir, integración nativa, firma y CI) | ✅ |
| iOS (fase 7 de [`PLAN-MOVIL.md`](PLAN-MOVIL.md)) | ⏳ **pendiente** |
| Publicación en Play Console (internal testing) | ⏳ pendiente |

## Pendientes

- [ ] **iOS (fase 7)** — requiere **macOS con Xcode y CocoaPods**; no se puede
      compilar desde Windows/Linux. Falta: `tauri ios init`, hoja de compartir en
      iOS, safe areas/barra de estado, firma, TestFlight y App Store.
- [ ] Validar el APK en un **dispositivo físico** (hasta ahora probado en emulador).
- [ ] Ejecutar el workflow **Android** en GitHub Actions con el proyecto ya
      versionado y probar el APK que genera.
- [ ] Configurar los secretos de firma y subir el primer AAB a **Play Console**
      (internal testing).
- [ ] Subir la versión a **0.2.0** y publicar el tag de release.
