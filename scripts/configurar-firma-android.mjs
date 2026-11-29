#!/usr/bin/env node
/**
 * Configura la firma de release en el proyecto Android generado por Tauri.
 *
 * Uso:
 *   npm run android:sign
 *   node scripts/configurar-firma-android.mjs [ruta/build.gradle.kts]
 *
 * Es idempotente: si ya está configurado no toca nada. El keystore y sus
 * contraseñas NO se guardan en el repositorio; se leen de
 * `src-tauri/gen/android/keystore.properties`.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const ruta = resolve(process.argv[2] ?? 'src-tauri/gen/android/app/build.gradle.kts')

if (!existsSync(ruta)) {
  console.error(`No existe ${ruta}.`)
  console.error('Ejecuta primero: npm run android:init')
  process.exit(1)
}

let texto = readFileSync(ruta, 'utf8')

if (texto.includes('signingConfigs {')) {
  console.log('La firma ya está configurada; no hay cambios.')
  process.exit(0)
}

// 1) Import necesario para leer las propiedades del keystore.
if (!texto.includes('import java.io.FileInputStream')) {
  const lineas = texto.split('\n')
  const indice = lineas.findIndex((linea) => linea.startsWith('import '))
  lineas.splice(indice >= 0 ? indice : 0, 0, 'import java.io.FileInputStream')
  texto = lineas.join('\n')
}

// 2) Bandera global: solo se firma si existe keystore.properties.
const bandera = [
  '// Firmado de release: se activa si existe keystore.properties (ver README).',
  'val tieneKeystore = rootProject.file("keystore.properties").exists()',
  '',
  'android {',
]
if (!texto.includes('val tieneKeystore')) {
  texto = texto.replace('\nandroid {', `\n${bandera.join('\n')}`)
}

// 3) signingConfigs antes de buildTypes.
const bloqueFirma = `    signingConfigs {
        create("release") {
            if (tieneKeystore) {
                val keystoreProperties = Properties()
                FileInputStream(rootProject.file("keystore.properties")).use {
                    keystoreProperties.load(it)
                }
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("password")
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("password")
            }
        }
    }

`
if (!texto.includes('signingConfigs {')) {
  texto = texto.replace('    buildTypes {', `${bloqueFirma}    buildTypes {`)
}

// 4) Usar la firma en el buildType release.
const marcadorRelease = 'getByName("release") {'
const posicion = texto.indexOf(marcadorRelease)
if (posicion === -1) {
  console.error('No se encontró el bloque getByName("release") en Gradle.')
  process.exit(1)
}
const inicioBloque = texto.indexOf('{', posicion) + 1
const insercion = `

            if (tieneKeystore) {
                signingConfig = signingConfigs.getByName("release")
            }`
texto = texto.slice(0, inicioBloque) + insercion + texto.slice(inicioBloque)

writeFileSync(ruta, texto)
console.log(`Firma configurada en ${ruta}`)

if (!existsSync(resolve(ruta, '../../keystore.properties'))) {
  console.warn('\nAviso: todavía no existe keystore.properties.')
  console.warn('El build de release saldrá sin firmar hasta que lo crees.')
  console.warn('Ver la sección "Firma y Play Store" del README.')
}
