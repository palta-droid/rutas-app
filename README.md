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
│  ├─ migrations/0002_sincronizacion.sql
│  ├─ src/vehiculos.rs
│  ├─ src/viajes.rs
│  ├─ src/configuracion.rs
│  ├─ src/sync.rs         # Exportar/aplicar snapshots entre dispositivos
│  └─ tests/persistencia.rs
├─ crates/ruta-sync/      # Fusión pura entre dispositivos (LWW + tombstones)
│  ├─ src/lib.rs
│  └─ tests/merge.rs
├─ supabase/              # Esquema y guía del modo Supabase
│  ├─ schema.sql
│  └─ README.md
├─ src-tauri/             # Backend Tauri: inicializa la BD y expone comandos
│  ├─ src/commands/
│  ├─ src/export/         # CSV (csv) y PDF (printpdf)
│  ├─ src/sincronizacion.rs # Transporte Supabase/carpeta + bucle
│  ├─ src/supabase.rs     # Cuenta: auth, refresh y PostgREST
│  ├─ src/saf.rs          # Puente con el selector SAF de Android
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
│     ├─ config.ts            # Valores de Supabase incluidos en el build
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
- **Metadatos de sync (v2)**: cada fila guarda un `uuid` estable entre
  dispositivos, `updated_at` y `updated_by`; los viajes además guardan
  `vehiculo_uuid` para no depender de los ids locales.
- **Borrados**: se siguen borrando de verdad (con cascada), pero queda un
  registro en `sync_tombstones` para propagar la eliminación.
- **Identidad**: `sync_estado` guarda `device_id` (UUID de la instalación) y
  `device_name`. Se crea sola la primera vez que se escribe.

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

## Sincronización entre dispositivos

La app puede mantener el historial al día entre el PC y Android de dos maneras:

- **Tu cuenta** (Supabase por dentro): cada usuario inicia sesión y sus datos
  quedan en la nube.
- **Carpeta compartida** (Syncthing/Nextcloud): sin cuentas ni servidores
  propios.

Además, **Copia de seguridad** permite guardar y restaurar un archivo en
cualquier momento.

En la pantalla de Configuración los textos visibles son "Tu cuenta", "Carpeta
compartida", "Guardar copia" y "Restaurar copia". El botón **Sincronizar ahora**
está en el encabezado y sirve para cualquiera de los dos métodos.

### Cómo funciona

Cada dispositivo escribe **su propio** snapshot y la app mezcla los de los demás
localmente. El servidor (o la carpeta) solo guarda JSON por dispositivo; no hay
lógica de conflictos del lado del servidor.

```
PC ──escribe──> rutas-<pc>.json ─┐
                                 ├── Supabase / carpeta ──> merge local
Android ─escribe> rutas-<phone>.json ─┘
```

El merge es idempotente y conmutativo (no importa el orden de llegada):

| Entidad | Regla |
|---|---|
| Viajes | Inmutables: si falta el `uuid` se inserta; si existe, gana `updated_at`. |
| Borrados | Tombstone con `updated_at`; el más nuevo gana. |
| Vehículos | Last write wins por `updated_at`; `activo` es solo de UI. |
| Configuración | Last write wins por clave. |
| Empates | Desempata `updated_by` (id del dispositivo), así todos convergen. |

Los relojes deben estar razonablemente sincronizados: la versión se decide por
`updated_at` (UTC). Los decimales viajan como **texto** para no perder precisión.

### Puesta en marcha con cuenta (Supabase)

1. Crea un proyecto gratuito y ejecuta [`supabase/schema.sql`](supabase/schema.sql)
   siguiendo [`supabase/README.md`](supabase/README.md).
2. En **Authentication → Providers → Email**:
   - Para uso personal, desactiva *Confirm email*.
   - Para distribución, déjalo activado.
3. Copia **Project URL** y la **Publishable key** desde *Settings → API Keys*
   (o el diálogo **Connect**). No uses la **Secret key**.
4. Abre la app en **Configuración → Sincronización → Tu cuenta** y pulsa
   **Crear cuenta** o **Iniciar sesión**.
5. Repite en el otro dispositivo con la misma cuenta.

La publishable key es pública; las políticas RLS de `snapshots` aíslan a cada
usuario. La **Secret key** salta RLS y no debe usarse en la app.

#### Build para desarrollo (configuración manual)

Si el build no trae la configuración, la sección **Tu cuenta** muestra
**Configuración avanzada** para pegar la URL y la clave una vez. Es el modo de
desarrollo o para quien usa su propio proyecto.

#### Build para distribución (configuración incluida)

Incluye la URL y la publishable key en el build para que el usuario solo vea
email y contraseña:

```bash
cp .env.example .env
# VITE_SUPABASE_URL=https://xxxx.supabase.co
# VITE_SUPABASE_PUBLISHABLE_KEY=sb_publishable_...
# VITE_SUPABASE_SIGNUP=1
```

En GitHub, cárgalas como **variables del repositorio**:

**Settings → Secrets and variables → Actions → pestaña Variables**

- `VITE_SUPABASE_URL`
- `VITE_SUPABASE_PUBLISHABLE_KEY`
- `VITE_SUPABASE_SIGNUP` (`1` muestra "Crear cuenta"; `0` lo oculta)

> No van en **Environments** ni en **Secrets**. Los workflows las leen con
> `${{ vars.VITE_SUPABASE_URL }}`. Tampoco hace falta crear un Environment.

Si están vacías, el build funciona pero muestra **Configuración avanzada**. Si
el build tiene valores viejos, hay que regenerarlo después de cambiarlas.

Para un despliegue con varios usuarios:

- Deja activada la confirmación de email.
- Si las cuentas las creas vos, desactiva *Allow new users to sign up* en
  Supabase y usa `VITE_SUPABASE_SIGNUP=0`.
- Todos los usuarios comparten tu proyecto y sus cuotas; RLS los aísla.

### Carpeta compartida

Siempre está visible en Configuración. No requiere cuenta, pero sí Syncthing o
Nextcloud:

1. Comparte una carpeta entre el PC y el teléfono.
2. En la app: **Configuración → Sincronización → Carpeta compartida → Elegir
   carpeta**.
   - Escritorio: diálogo nativo.
   - Android: selector SAF (`ACTION_OPEN_DOCUMENT_TREE`), con permiso persistente.
3. La app escribe `rutas-<device_id>.json` y lee los de los demás.

Elegir una carpeta cambia el método activo y cierra la sesión de la cuenta. No
copies el `.sqlite3` a la carpeta compartida.

### Copia de seguridad

En la misma pantalla:

- **Guardar copia** genera un JSON con viajes, vehículos, configuración y
  borrados.
- **Restaurar copia** lo fusiona con los datos actuales. No duplica y un archivo
  viejo no retrocede datos.

En Android la exportación usa la hoja de compartir; la restauración usa el
selector de archivos del sistema. Funciona sin cuenta y sin carpeta.

### Cuándo sincroniza

La app sincroniza al abrir, cada 15 segundos y al volver a primer plano. El botón
**Sincronizar ahora** fuerza un ciclo. Para no listar dispositivos en cada
vuelta, los descubre al abrir/manual y cada 5 minutos; el resto de ciclos usa la
lista cacheada.

### Comandos

| Comando | Qué hace |
|---|---|
| `estado_sincronizacion` | Destino, identidad, datos y último sync. |
| `definir_nombre_dispositivo` | Nombre legible ("PC Gabriel", "Pixel"). |
| `supabase_login` / `supabase_registrar` / `supabase_logout` | Cuenta y sesión. |
| `elegir_carpeta_sync` | Abre el selector de carpeta y sincroniza. |
| `definir_carpeta_sync` | Fija la ruta sin diálogo (escritorio). |
| `quitar_carpeta_sync` | Desactiva la carpeta (en Android libera SAF). |
| `sincronizar_ahora` | Fuerza un ciclo. |
| `exportar_sync` / `importar_sync` / `importar_sync_texto` | Copia de seguridad. |

`importar_sync` es defensivo: un archivo viejo no retrocede datos y un borrado ya
sincronizado no resucita un viaje. El ciclo automático ignora snapshots corruptos
y reintenta en la vuelta siguiente.

### Problemas frecuentes

| Síntoma | Causa y solución |
|---|---|
| Aparece **Configuración avanzada** | El build no tiene `VITE_SUPABASE_URL` y `VITE_SUPABASE_PUBLISHABLE_KEY`. Cárgalas en las variables del repositorio y regenerá el build. |
| No aparece **Crear cuenta** | `VITE_SUPABASE_SIGNUP=0` o los registros están desactivados en Supabase. |
| "Tu sesión expiró" | Volvé a iniciar sesión. |
| "No se pudo conectar" | Revisá internet o si el proyecto de Supabase está pausado. |
| Los datos no aparecen en el otro equipo | Pulsá **Sincronizar ahora** en ambos; revisá que usen la misma cuenta o carpeta. |

### Limitaciones

- Supabase gratuito pausa el proyecto tras 7 días sin actividad; el primer
  request lo despierta.
- Las credenciales (sesión de Supabase) se guardan en la SQLite local del
  dispositivo, sin cifrar.
- En Android la sincronización automática ocurre con la app abierta; el sistema
  puede suspender el hilo en segundo plano. Al reanudar se fuerza un ciclo.
- Si Android revoca el permiso de la carpeta SAF, hay que volver a elegirla.
- iOS queda pendiente de la fase 7.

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
git tag -a v0.3.7 -m "Rutas App 0.3.7"
git push origin v0.3.7
```

### Reconstruir una release con variables nuevas

Las variables del repositorio se leen **al ejecutar** el workflow. Si cambiaste
`VITE_SUPABASE_*`, la release anterior no se actualiza sola.

**Reutilizar el mismo tag:**

1. **Actions → Release → ejecución del tag → Re-run all jobs**.
2. Si falla porque el borrador ya tiene archivos con el mismo nombre, elimina
   primero ese borrador en **Releases** (el tag no se borra) y vuelve a ejecutar.

**Versión nueva (recomendado si la release anterior ya está publicada):**

1. Sube la versión en `package.json`, `Cargo.toml` y `src-tauri/tauri.conf.json`
   (y el `versionCode` de Android).
2. Commit, tag y push con el ejemplo de arriba.
3. El workflow genera una release nueva sin tocar la anterior.

Para Android, el workflow **Android** también se puede lanzar a mano desde
**Actions → Android → Run workflow** (`apk-debug` o `aab-release`).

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

Sincronización en Android: no existe diálogo de carpetas, así que
`gen/android/.../SafPlugin.kt` abre `ACTION_OPEN_DOCUMENT_TREE`, persiste el
permiso y expone listar/leer/escribir a Rust (`src/saf.rs`). El plugin se carga
por reflexión: las reglas de ProGuard de `proguard-rules.pro` lo mantienen en
release.

Integración móvil:

- **Botón/gesto atrás**: cierra la hoja "Más"; si no está abierta, vuelve a
  Inicio; en Inicio sale de la app (permiso `core:app:allow-exit`).
- **Rotación**: el layout móvil se usa hasta 900 px de ancho, así que también
  cubre tablet y teléfono en horizontal.
- **Safe areas**: `viewport-fit=cover` + `env(safe-area-inset-*)` en la barra
  inferior y el contenido.
- **Ciclo de vida**: al volver del segundo plano (`tauri://resumed`) Inicio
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

Para un respaldo que también sirva entre versiones y plataformas, usa
`exportar_sync`: genera un JSON con viajes, vehículos, configuración y borrados.
`importar_sync` lo fusiona sin duplicar. No copies el `.sqlite3` con la app
abierta (WAL): usa el JSON o cierra la app primero.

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
| 9. Sync: esquema v2, merge y export/import JSON | ✅ |
| 10. Sync automático (Supabase + carpeta + respaldo) | ✅ (falta validar en Android físico) |

Estado móvil:

| Plataforma / etapa | Estado |
|---|---|
| Android (base, UI adaptativa, compartir, integración nativa, firma y CI) | ✅ |
| iOS (fase 7 de [`PLAN-MOVIL.md`](PLAN-MOVIL.md)) | ⏳ **pendiente** |
| Publicación en Play Console (internal testing) | ⏳ pendiente |

## Pendientes

- [ ] **Validar el sync en Android** — conectar Supabase (o una carpeta) y
      comprobar que los viajes llegan en ambos sentidos.
- [x] Crear el proyecto de Supabase, ejecutar [`supabase/schema.sql`](supabase/schema.sql)
      y cargar `VITE_SUPABASE_*` en GitHub.
- [ ] **iOS (fase 7)** — requiere **macOS con Xcode y CocoaPods**; no se puede
      compilar desde Windows/Linux. Falta: `tauri ios init`, hoja de compartir en
      iOS, safe areas/barra de estado, firma, TestFlight y App Store.
- [ ] Validar el APK en un **dispositivo físico** (hasta ahora probado en emulador).
- [ ] Ejecutar el workflow **Android** en GitHub Actions con el proyecto ya
      versionado y probar el APK que genera.
- [ ] Configurar los secretos de firma y subir el primer AAB a **Play Console**
      (internal testing).
- [x] Subir la versión a **0.3.6** y publicar el tag de release.
