// Puente tipado con el backend Rust. Los nombres de los tipos reflejan los
// structs de `ruta-core` / `src-tauri::commands`.

import { invoke } from '@tauri-apps/api/core'

export interface Salud {
  ok: boolean
  version: string
  mensaje: string
}

export interface ErrorValidacion {
  campo: string
  mensaje: string
}

export interface CostoAdicional {
  concepto: string
  monto: number
}

/** Variables del cálculo. Los montos van en CLP. */
export interface EntradaCalculo {
  distancia_km: number
  precio_combustible_l: number
  rendimiento_km_l: number
  horas_conduccion: number
  tarifa_hora: number
  porcentaje_ganancia: number
  recargo_nocturno_pct: number
  es_nocturno: boolean
  costos_adicionales: CostoAdicional[]
}

export interface DesgloseCosto {
  litros: number
  costo_combustible: number
  costo_conduccion: number
  costos_adicionales_total: number
  costo_total: number
  porcentaje_ganancia: number
  ganancia: number
  precio_cliente: number
  es_nocturno: boolean
  recargo_nocturno_pct: number
  recargo_nocturno: number
  precio_final: number
  costo_por_km: number | null
  precio_final_por_km: number | null
}

/** Snapshot de un viaje guardado, tal como lo devuelve SQLite. */
export interface Viaje {
  id: number | null
  fecha: string
  origen: string
  destino: string
  vehiculo_id: number | null
  distancia_km: number
  precio_combustible_l: number
  rendimiento_km_l: number
  horas_conduccion: number
  tarifa_hora: number
  porcentaje_ganancia: number
  recargo_nocturno_pct: number
  es_nocturno: boolean
  litros: number
  costo_combustible: number
  costo_conduccion: number
  costos_adicionales_total: number
  costo_total: number
  ganancia: number
  recargo_nocturno: number
  precio_final: number
  costos_adicionales: CostoAdicional[]
  notas: string
  created_at: string
}

/** Lo que se envía al guardar: datos del formulario + entrada del cálculo. */
export interface BorradorViaje {
  fecha: string
  origen: string
  destino: string
  notas: string
  vehiculo_id: number | null
  entrada: EntradaCalculo
}

/** Filtros del historial. `null` equivale a "sin filtro". */
export interface FiltroViajes {
  desde: string | null
  hasta: string | null
  texto: string | null
  limite: number | null
  desplazamiento: number | null
}

/** Perfil de vehículo con valores por defecto. */
export interface Vehiculo {
  id: number | null
  nombre: string
  rendimiento_km_l: number
  tarifa_hora: number
  porcentaje_ganancia: number
  recargo_nocturno_pct: number
  activo: boolean
}

/** Defaults globales de la calculadora. */
export interface Configuracion {
  moneda: string
  precio_combustible_l: number
  porcentaje_ganancia: number
  recargo_nocturno_pct: number
}

/** Totales agregados de un conjunto de viajes. */
export interface Totales {
  viajes: number
  distancia_km: number
  litros: number
  costo_total: number
  ganancia: number
  recargo_nocturno: number
  facturado: number
  costo_por_km: number | null
  precio_por_km: number | null
  promedio_por_viaje: number | null
}

/** Totales de un mes; el backend los aplana junto a `periodo`. */
export interface ResumenMes extends Totales {
  periodo: string
}

export interface Reporte {
  desde: string | null
  hasta: string | null
  total: Totales
  meses: ResumenMes[]
}

/** Estado de la persistencia, para el panel de diagnóstico. */
export interface EstadoBd {
  version_esquema: number
  ruta: string
  viajes: number
  vehiculos_activos: number
}

/** `true` cuando la página corre dentro de la ventana de Tauri. */
export function enTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function ping(): Promise<Salud> {
  return invoke<Salud>('ping')
}

export async function calcularRuta(
  entrada: EntradaCalculo,
): Promise<DesgloseCosto> {
  return invoke<DesgloseCosto>('calcular_ruta', { entrada })
}

export async function estadoBd(): Promise<EstadoBd> {
  return invoke<EstadoBd>('estado_bd')
}

export async function guardarViaje(borrador: BorradorViaje): Promise<number> {
  return invoke<number>('guardar_viaje', { borrador })
}

export async function listarViajes(filtro: FiltroViajes): Promise<Viaje[]> {
  return invoke<Viaje[]>('listar_viajes', { filtro })
}

export async function contarViajes(filtro: FiltroViajes): Promise<number> {
  return invoke<number>('contar_viajes', { filtro })
}

export async function eliminarViaje(id: number): Promise<boolean> {
  return invoke<boolean>('eliminar_viaje', { id })
}

export async function listarVehiculos(soloActivos = true): Promise<Vehiculo[]> {
  return invoke<Vehiculo[]>('listar_vehiculos', { soloActivos })
}

export async function guardarVehiculo(vehiculo: Vehiculo): Promise<number> {
  return invoke<number>('guardar_vehiculo', { vehiculo })
}

export async function desactivarVehiculo(id: number): Promise<void> {
  return invoke<void>('desactivar_vehiculo', { id })
}

export async function eliminarVehiculo(id: number): Promise<boolean> {
  return invoke<boolean>('eliminar_vehiculo', { id })
}

export async function obtenerConfiguracion(): Promise<Configuracion> {
  return invoke<Configuracion>('obtener_configuracion')
}

export async function guardarConfiguracion(config: Configuracion): Promise<void> {
  return invoke<void>('guardar_configuracion', { config })
}

export async function reporte(
  desde: string | null,
  hasta: string | null,
): Promise<Reporte> {
  return invoke<Reporte>('reporte', { desde, hasta })
}

/** Resultado de una exportación. */
export interface Exportacion {
  ruta: string
  viajes: number
}

/** `linux`, `windows`, `macos`, `android` o `ios`. */
export async function plataforma(): Promise<string> {
  return invoke<string>('plataforma')
}

/** Identidad, volumen de datos y estado del transporte. */
export interface EstadoSincronizacion {
  configurada: boolean
  /** `nube`, `carpeta`, `saf` o `ninguno`. */
  modo: string
  /** URL de la nube o ruta de la carpeta. */
  destino: string
  nube_url: string
  supabase_url: string
  supabase_anon: string
  supabase_email: string
  device_id: string
  device_name: string
  viajes: number
  vehiculos: number
  tombstones: number
  ultimo_sync: string | null
  plataforma: string
}

/** Resultado de exportar el snapshot a un archivo. */
export interface ExportacionSync {
  ruta: string
  viajes: number
  vehiculos: number
}

/** Resultado de aplicar un snapshot externo. */
export interface ResumenSync {
  viajes: number
  vehiculos: number
  configuracion: number
  borrados: number
  omitidos: number
}

/** Resultado de un ciclo de sincronización por carpeta. */
export interface ResumenSincronizacion {
  archivos: number
  viajes: number
  vehiculos: number
  configuracion: number
  borrados: number
  omitidos: number
  escribio: boolean
  fecha: string
}

export async function estadoSincronizacion(): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('estado_sincronizacion')
}

export async function definirNombreDispositivo(nombre: string): Promise<void> {
  return invoke<void>('definir_nombre_dispositivo', { nombre })
}

/** Abre el selector nativo (carpeta en escritorio, SAF en Android). */
export async function elegirCarpetaSync(): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('elegir_carpeta_sync')
}

/** Conecta con un Cloudflare Worker y sincroniza por primera vez. */
export async function definirNubeSync(
  url: string,
  token: string,
): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('definir_nube_sync', { url, token })
}

/** Desconecta la nube; no borra los snapshots del servidor. */
export async function quitarNubeSync(): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('quitar_nube_sync')
}

/** Inicia sesión en Supabase (email/contraseña). */
export async function supabaseLogin(
  url: string,
  anon: string,
  email: string,
  password: string,
): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('supabase_login', {
    url,
    anon,
    email,
    password,
  })
}

/** Crea la cuenta; si Supabase pide confirmar el email, lanza un error. */
export async function supabaseRegistrar(
  url: string,
  anon: string,
  email: string,
  password: string,
): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('supabase_registrar', {
    url,
    anon,
    email,
    password,
  })
}

/** Cierra la sesión local de Supabase. */
export async function supabaseLogout(): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('supabase_logout')
}

export async function definirCarpetaSync(
  ruta: string,
): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('definir_carpeta_sync', { ruta })
}

export async function quitarCarpetaSync(): Promise<EstadoSincronizacion> {
  return invoke<EstadoSincronizacion>('quitar_carpeta_sync')
}

/** Fuerza un ciclo; la UI lo llama al abrir, al reanudar y con el botón. */
export async function sincronizarAhora(): Promise<ResumenSincronizacion> {
  return invoke<ResumenSincronizacion>('sincronizar_ahora')
}

/**
 * Con `ruta = null` escribe en la caché de la app con el nombre
 * `rutas-<device_id>.json`; es el archivo que se copia a la carpeta compartida.
 */
export async function exportarSync(
  ruta: string | null,
): Promise<ExportacionSync> {
  return invoke<ExportacionSync>('exportar_sync', { ruta })
}

export async function importarSync(ruta: string): Promise<ResumenSync> {
  return invoke<ResumenSync>('importar_sync', { ruta })
}

/** Importa un respaldo ya leído por el input de archivos del frontend. */
export async function importarSyncTexto(
  contenido: string,
): Promise<ResumenSync> {
  return invoke<ResumenSync>('importar_sync_texto', { contenido })
}

/**
 * Con `ruta = null` el backend escribe en la caché de la app y devuelve la ruta;
 * es el flujo de móvil, donde no existe diálogo de guardar.
 */
export async function exportarCsv(
  filtro: FiltroViajes,
  ruta: string | null,
  nombre: string | null,
): Promise<Exportacion> {
  return invoke<Exportacion>('exportar_csv', { filtro, ruta, nombre })
}

export async function exportarPdf(
  desde: string | null,
  hasta: string | null,
  ruta: string | null,
  nombre: string | null,
): Promise<Exportacion> {
  return invoke<Exportacion>('exportar_pdf', { desde, hasta, ruta, nombre })
}
