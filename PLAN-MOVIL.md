# Plan — Versiones móviles (Android / iOS) de Rutas App

> Estado: fases 1, 2, 4, 5 y 6 implementadas. **Pendientes: iOS (fase 7), QA/publicación (fase 8), validar en dispositivo físico, probar el runner Android y la cuenta de Play Console.** Complementa a [`PLAN.md`](PLAN.md).

## 1. Alcance

Llevar la app a **Android** (primero) e **iOS** (después), manteniendo **una sola base de código**:

- `ruta-core` y `ruta-db` se reutilizan sin cambios: son Rust puro y no dependen de la GUI.
- Los comandos Tauri (`guardar_viaje`, `reporte`, `exportar_*`, etc.) se reutilizan.
- El frontend Svelte es el mismo, con un layout adaptativo.
- **No** se reescribe en Flutter, React Native ni Dioxus.

Fuera de alcance por ahora: login, sincronización automática (implementada; falta
validarla en un dispositivo), mapas/geolocalización, notificaciones push y pagos
dentro de la app.

## 2. Auditoría del estado actual

| Pieza | Estado para móvil |
|---|---|
| `ruta-core` (fórmulas, reportes) | ✅ se reutiliza tal cual |
| `ruta-db` (SQLite, migraciones) | ✅ compila para Android/iOS; verificar NDK |
| `mobile_entry_point` + `crate-type = [staticlib, cdylib, rlib]` | ✅ ya está en `src-tauri` |
| BD en `app_data_dir()` | ✅ funciona en las tres plataformas |
| Exportación CSV/PDF con diálogo nativo | ❌ en móvil no existe diálogo de guardar |
| Layout (sidebar 252 px, ventana 1180×800) | ❌ pensado para escritorio |
| `.gitignore` | ❌ ignora todo `src-tauri/gen`, incluido el proyecto Android |
| `identifier` | ⚠️ `cl.apprutas.desktop`; conviene decidir antes de publicar |
| CI | ❌ solo compila escritorio |
| Firma / tiendas | ❌ pendiente |

## 3. Decisiones previas

| # | Decisión | Propuesta |
|---|---|---|
| D1 | Identificador | Cambiar a `cl.rutasapp.app` **antes** de la primera publicación móvil. En escritorio implica mover la BD desde `.../cl.apprutas.desktop/`; hacerlo ahora que los datos son de prueba. |
| D2 | Exportación | En móvil: generar en el directorio de caché de la app y abrir la **hoja de compartir** del sistema. En escritorio se mantiene el diálogo de guardar actual. |
| D3 | Navegación móvil | 4 pestañas inferiores: **Inicio**, **Calcular**, **Historial**, **Más** (Vehículos, Reportes, Configuración). |
| D4 | SQLite | Mantener `rusqlite` con `bundled`. Si el NDK da problemas, fallback a `tauri-plugin-sql` (implica reescribir repositorios). |
| D5 | Distribución | Android: Play Store en *internal testing* (APK/AAB). iOS: TestFlight. |
| D6 | Versión | `versionName` 0.1.x en `tauri.conf.json`; `versionCode` incremental por build en Android. |

## 4. Fases

| Fase | Entregable | Criterio de salida | Esfuerzo |
|---|---|---|---|
| **0. Toolchain y spike** | Android Studio + SDK/NDK/JDK en Windows, targets de Rust, `tauri android init` de prueba | Un APK debug mínimo abre en un teléfono/emulador | S |
| **1. Base del proyecto móvil** ✅ | Iconos Android/iOS, scripts npm, minSdk/iOS en config, `.gitignore` corregido | `android:init` + `android:dev` abre Rutas App en el dispositivo | S |
| **2. UI adaptativa** ✅ | Barra inferior + hoja “Más”, una columna, tablas→tarjetas, safe areas, 16 px en inputs | Verificado a 390×844 y 768×1024 sin scroll horizontal; falta dispositivo real | **L** |
| **3. Persistencia en dispositivo** | BD en sandbox, migraciones, arranque, respaldo | Crear viaje, cerrar y reabrir la app conserva los datos | M |
| **4. Exportar y compartir** ✅ | `ruta: None` escribe en `app_cache_dir`; ShareKit `shareFile` en Android/iOS; escritorio conserva el diálogo | Flujo verificado con mock (file:// + mime); falta probarlo en un teléfono | M |
| **5. Integración móvil** ✅ | Botón atrás con navegación interna, refresco al reanudar, rotación hasta 900 px, safe areas, permiso de salida | Verificado en navegador (390×844, 844×390, 768×1024); barra de estado/splash quedan como ajuste nativo | M |
| **6. Android firmado + CI** ✅ | `scripts/configurar-firma-android.mjs`, `keystore.properties.example`, workflow Android (manual y tag), versionCode por run | Firma y workflow listos; falta probar el runner y subir el AAB a Play Console | M |
| **7. iOS** ⏳ **pendiente** | Proyecto iOS, build en Mac/CI, share, firma, TestFlight | Build instalable vía TestFlight | M/L |
| **8. QA y publicación** ⏳ | Matriz de dispositivos, pruebas offline, documentación, release | Versión publicada y desktop intacto | M |

**Hitos:**

1. **APK interno usable** = fases 0–3.
2. **APK “completo”** = + 4–5.
3. **Play internal** = 6.
4. **iOS TestFlight** = 7.
5. **Release** = 8.

## 5. Cambios concretos en el repositorio

### 5.1 Configuración

- `src-tauri/tauri.conf.json`: nuevo `identifier`, metadatos de bundle, `bundle.android` (minSdk, versionCode) y `bundle.iOS` cuando corresponda.
- `src-tauri/tauri.android.conf.json` y `tauri.ios.conf.json`: overrides por plataforma (por ejemplo, ocultar restricciones de ventana).
- `.gitignore`: cambiar `/src-tauri/gen` por `/src-tauri/gen/schemas` para **versionar** `src-tauri/gen/android` (proyecto Gradle generado) e `ios`.
- `src-tauri/capabilities/movil.json`: permisos con `"platforms": ["android", "ios"]` (share, fs/cache).
- `package.json`: scripts `android:dev`, `android:build`, `ios:dev`, `ios:build`.

### 5.2 Backend (Rust)

- `commands/reportes.rs`: `ruta: Option<String>`; si viene `None`, escribir en `app_cache_dir()` con nombre generado y devolver la ruta. Escritorio sigue pasando la ruta del diálogo.
- `export/pdf.rs` y `export/csv.rs`: sin cambios de formato.
- `lib.rs`: registrar plugins móviles (share/fs) y manejar el botón atrás de Android.
- `Cargo.toml`: `tauri-plugin-share` (o el plugin que se elija en el spike) + `tauri-plugin-fs`.
- La BD no cambia; solo se resuelve con `app_data_dir()`.

### 5.3 Frontend (Svelte)

- `App.svelte`: shell de escritorio vs. móvil según breakpoint (p. ej. 760 px) y navegación inferior.
- Nuevo `lib/NavegacionMovil.svelte` con las 4 pestañas y hoja “Más”.
- `Historial.svelte`, `Vehiculos.svelte`, `Reportes.svelte`: tablas → listas de tarjetas en móvil (CSS, sin duplicar lógica).
- `Calculadora.svelte`: el panel de resultado y “Guardar” pasan a fluir debajo del formulario; inputs a 16 px para evitar zoom en iOS; targets ≥ 44 px.
- `app.css`: `100dvh`, `env(safe-area-inset-*)`, sin anchos mínimos fijos.
- `ipc.ts`: funciones de exportar/compartir según plataforma.

### 5.4 CI

- Job Android en `ubuntu-latest`: setup JDK 17 + Android SDK, `npm ci`, `tauri android build --apk --debug`, artefacto APK.
- Release Android firmada con secretos (`KEYSTORE`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD`).
- Job iOS en `macos-latest`: build de simulador sin firma para smoke test; TestFlight con certificados y API key de App Store Connect.

## 6. Riesgos

| Riesgo | Impacto | Mitigación |
|---|---|---|
| `rusqlite` + NDK no compila | Alto | Spike temprano (fase 0). Fallback: `tauri-plugin-sql`. |
| Plugin de compartir con poca madurez | Medio | Spike en fase 4; alternativa: plugin propio con Intent (Android) y `UIActivityViewController` (iOS). |
| UI móvil subestimada | Alto | Fase 2 aparte, con revisión en dispositivo real; reutilizar componentes, solo cambia presentación. |
| iOS requiere Mac | Bloqueante | Dejar para fase 7; usar runner macOS en CI. |
| Firma y secretos | Medio | Documentar keystore/certificados y respaldarlos fuera del repo. |
| Botón atrás / ciclo de vida | Medio | Probar rotación, suspensión y reanudación en fase 5. |
| Diferencias de WebView | Bajo | Probar en Android 8, 12 y 14; iOS 16+. |
| Datos al desinstalar | Medio | La BD se borra con la app; ofrecer exportar respaldo (CSV/PDF ya sirven). |

## 7. Criterios de aceptación (móvil)

- Crear, listar, filtrar, ver detalle y eliminar viajes en un teléfono.
- Calcular con vehículo y configuración precargados; guardar con snapshot correcto.
- Reportes por mes y exportación compartible a otra app.
- Funciona sin internet y conserva datos tras cerrar/reabrir.
- Sin scroll horizontal ni controles tapados por el teclado en 360×800.
- Escritorio sigue compilando y con sus tests verdes.

## 8. Toolchain Android (referencia)

```bash
# Variables (Linux/macOS; en Windows, rutas equivalentes)
export JAVA_HOME=/opt/android-studio/jbr
export ANDROID_HOME="$HOME/Android/Sdk"
export NDK_HOME="$ANDROID_HOME/ndk/$(ls -1 $ANDROID_HOME/ndk | tail -1)"

rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android

npm run tauri android init      # una sola vez, genera src-tauri/gen/android
npm run tauri android dev       # dispositivo/emulador con recarga en vivo
npm run tauri android build --apk
npm run tauri android build --aab
```

Para dispositivo físico en desarrollo, `TAURI_DEV_HOST` debe apuntar a la IP LAN del equipo
(el `vite.config.ts` ya lo soporta).

## 9. Orden recomendado

1. Spike Android + BD (fases 0 y 3 parcial) — elimina el riesgo técnico temprano.
2. UI adaptativa (fase 2) — el trabajo más grande.
3. Exportar/compartir (fase 4).
4. Firma y Play internal (fase 6).
5. iOS (fase 7) cuando haya Mac o CI macOS.

## 10. Pendientes inmediatos

- [ ] **iOS (fase 7)** — bloqueado por hardware: requiere macOS + Xcode +
      CocoaPods (o un runner macOS en CI). Incluye `tauri ios init`, hoja de
      compartir, safe areas/barra de estado, firma, TestFlight y App Store.
- [ ] Validar el APK en un teléfono físico (probado en emulador).
- [ ] Correr el workflow **Android** en GitHub Actions y verificar el APK/AAB
      generado con el proyecto `gen/android` ya versionado.
- [ ] Crear los secretos `ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS` y
      `ANDROID_KEY_PASSWORD`; subir el AAB a Play Console (internal testing).
- [x] Subir la versión a 0.3.6 y publicar el tag de release.
