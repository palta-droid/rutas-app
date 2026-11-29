<script lang="ts">
  import { onMount } from 'svelte'
  import { open } from '@tauri-apps/plugin-dialog'
  import CampoNumero from './CampoNumero.svelte'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import {
    definirNombreDispositivo,
    definirCarpetaSync,
    elegirCarpetaSync,
    enTauri,
    estadoSincronizacion,
    guardarConfiguracion,
    obtenerConfiguracion,
    quitarCarpetaSync,
    sincronizarAhora,
    type ErrorValidacion,
    type EstadoSincronizacion,
    type ResumenSincronizacion,
  } from './ipc'

  const hayBackend = enTauri()

  let moneda = $state('CLP')
  let precioCombustible = $state('')
  let ganancia = $state('')
  let recargo = $state('')
  let cargando = $state(true)
  let guardando = $state(false)
  let errores = $state<ErrorValidacion[]>([])
  let mensaje = $state('')
  let errorCarga = $state('')

  let sync = $state<EstadoSincronizacion | null>(null)
  let nombreDispositivo = $state('')
  let syncOcupado = $state(false)
  let syncError = $state('')
  let syncMensaje = $state('')
  let ultimoResumen = $state<ResumenSincronizacion | null>(null)

  function errorDe(campo: string): string | undefined {
    return errores.find((error) => error.campo === campo)?.mensaje
  }

  function mensajeDeError(e: unknown): string {
    return Array.isArray(e)
      ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
      : String(e)
  }

  function formatearFecha(iso: string | null): string {
    if (!iso) return 'Nunca'
    const fecha = new Date(iso)
    if (Number.isNaN(fecha.getTime())) return iso
    return fecha.toLocaleString('es-CL', {
      dateStyle: 'short',
      timeStyle: 'short',
    })
  }

  async function cargarSync() {
    try {
      sync = await estadoSincronizacion()
      nombreDispositivo = sync.device_name
    } catch (e) {
      syncError = mensajeDeError(e)
    }
  }

  onMount(async () => {
    if (!hayBackend) {
      cargando = false
      return
    }
    try {
      const config = await obtenerConfiguracion()
      moneda = config.moneda
      precioCombustible = textoDeNumero(config.precio_combustible_l)
      ganancia = textoDeNumero(config.porcentaje_ganancia)
      recargo = textoDeNumero(config.recargo_nocturno_pct)
    } catch (e) {
      errorCarga = mensajeDeError(e)
    } finally {
      cargando = false
    }
    await cargarSync()
  })

  async function elegirCarpeta() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      if (sync?.plataforma === 'android' || sync?.plataforma === 'ios') {
        // En móvil el diálogo del sistema no elige carpetas: usa SAF.
        sync = await elegirCarpetaSync()
      } else {
        const ruta = await open({
          directory: true,
          multiple: false,
          title: 'Elegir carpeta de sincronización',
        })
        if (typeof ruta !== 'string') return
        sync = await definirCarpetaSync(ruta)
      }
      nombreDispositivo = sync.device_name
      syncMensaje = sync.configurada
        ? 'Carpeta lista. La sincronización automática queda activada.'
        : ''
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function sincronizar() {
    if (syncOcupado || !sync?.configurada) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      ultimoResumen = await sincronizarAhora()
      sync = await estadoSincronizacion()
      const cambios =
        ultimoResumen.viajes +
        ultimoResumen.vehiculos +
        ultimoResumen.configuracion +
        ultimoResumen.borrados
      syncMensaje =
        cambios > 0
          ? `Sincronizado: ${cambios} cambio(s) aplicados.`
          : 'Todo estaba al día.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function quitarCarpeta() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await quitarCarpetaSync()
      ultimoResumen = null
      syncMensaje = 'Sincronización desactivada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function guardarNombre() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      await definirNombreDispositivo(nombreDispositivo)
      sync = await estadoSincronizacion()
      syncMensaje = 'Nombre guardado.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function guardar() {
    if (guardando) return
    guardando = true
    errores = []
    mensaje = ''
    try {
      await guardarConfiguracion({
        moneda,
        precio_combustible_l: numeroDeTexto(precioCombustible),
        porcentaje_ganancia: numeroDeTexto(ganancia),
        recargo_nocturno_pct: numeroDeTexto(recargo),
      })
      mensaje = 'Configuración guardada. Se usará en las próximas rutas.'
    } catch (e) {
      if (Array.isArray(e)) errores = e as ErrorValidacion[]
      else errorCarga = String(e)
    } finally {
      guardando = false
    }
  }
</script>

<div class="configuracion">
  <section class="tarjeta">
    <header class="encabezado">
      <div>
        <h2>Valores por defecto</h2>
        <p>Se precargan en la calculadora al abrir una ruta nueva.</p>
      </div>
    </header>

    {#if !hayBackend}
      <div class="aviso" role="status">
        <strong>Vista previa sin backend.</strong>
        La configuración vive en SQLite. Abre la app con
        <code>npm run desktop:dev</code>.
      </div>
    {/if}

    {#if errorCarga}
      <p class="error" role="alert">{errorCarga}</p>
    {/if}

    <div class="formulario" class:apagado={cargando}>
      <div class="campo-simple">
        <label for="moneda">Moneda</label>
        <input id="moneda" type="text" value={moneda} disabled />
        <p class="ayuda">Por ahora solo CLP, sin decimales.</p>
      </div>

      <CampoNumero
        id="precio"
        etiqueta="Precio del combustible"
        sufijo="$/L"
        bind:valor={precioCombustible}
        error={errorDe('precio_combustible_l')}
      />
      <CampoNumero
        id="ganancia"
        etiqueta="Ganancia por defecto"
        sufijo="%"
        bind:valor={ganancia}
        ayuda="Sobre el costo total"
        error={errorDe('porcentaje_ganancia')}
      />
      <CampoNumero
        id="recargo"
        etiqueta="Recargo nocturno por defecto"
        sufijo="%"
        bind:valor={recargo}
        ayuda="Sobre el precio con ganancia"
        error={errorDe('recargo_nocturno_pct')}
      />

      {#if errores.some((error) => error.campo === 'general')}
        <p class="error" role="alert">
          {errores.find((error) => error.campo === 'general')?.mensaje}
        </p>
      {/if}
      {#if mensaje}
        <p class="exito" role="status">{mensaje}</p>
      {/if}

      <button class="primario" type="button" onclick={guardar} disabled={!hayBackend || guardando || cargando}>
        {guardando ? 'Guardando…' : 'Guardar configuración'}
      </button>
    </div>
  </section>

  <aside class="tarjeta info">
    <h3>Cómo se usan</h3>
    <ul>
      <li>El precio del combustible, la ganancia y el recargo precargan la calculadora.</li>
      <li>Si eliges un vehículo, sus porcentajes y tarifas tienen prioridad.</li>
      <li>Cambiar estos valores <strong>no</strong> altera los viajes ya guardados: cada uno conserva su snapshot.</li>
    </ul>
  </aside>

  <section class="tarjeta sync">
    <header class="encabezado">
      <div>
        <h2>Sincronización entre dispositivos</h2>
        <p>
          Comparte el historial entre el PC y Android con una carpeta de Syncthing.
        </p>
      </div>
    </header>

    {#if sync}
      <div class="sync-estado">
        <div>
          <span class="etiqueta">Este dispositivo</span>
          <strong>{sync.device_name || 'Sin nombre'}</strong>
          <code>{sync.device_id.slice(0, 8)}…</code>
        </div>
        <div>
          <span class="etiqueta">Datos</span>
          <strong>{sync.viajes} viajes · {sync.vehiculos} vehículos</strong>
          <code>{sync.tombstones} borrado(s) pendientes</code>
        </div>
        <div>
          <span class="etiqueta">Carpeta</span>
          <strong>{sync.configurada ? sync.carpeta : 'Sin configurar'}</strong>
        </div>
        <div>
          <span class="etiqueta">Última sync</span>
          <strong>{formatearFecha(sync.ultimo_sync)}</strong>
        </div>
      </div>
    {/if}

    <div class="sync-nombre">
      <label for="nombre-dispositivo">Nombre de este dispositivo</label>
      <div class="fila">
        <input
          id="nombre-dispositivo"
          type="text"
          bind:value={nombreDispositivo}
          placeholder="PC de Gabriel"
          disabled={!hayBackend || syncOcupado}
        />
        <button
          class="secundario"
          type="button"
          onclick={guardarNombre}
          disabled={!hayBackend || syncOcupado}
        >
          Guardar nombre
        </button>
      </div>
    </div>

    <div class="acciones">
      <button
        class="primario"
        type="button"
        onclick={elegirCarpeta}
        disabled={!hayBackend || syncOcupado}
      >
        {sync?.configurada ? 'Cambiar carpeta' : 'Elegir carpeta'}
      </button>
      <button
        class="secundario"
        type="button"
        onclick={sincronizar}
        disabled={!hayBackend || syncOcupado || !sync?.configurada}
      >
        {syncOcupado ? 'Sincronizando…' : 'Sincronizar ahora'}
      </button>
      {#if sync?.configurada}
        <button
          class="peligro"
          type="button"
          onclick={quitarCarpeta}
          disabled={syncOcupado}
        >
          Quitar carpeta
        </button>
      {/if}
    </div>

    {#if syncMensaje}
      <p class="exito" role="status">{syncMensaje}</p>
    {/if}
    {#if syncError}
      <p class="error" role="alert">{syncError}</p>
    {/if}
    {#if ultimoResumen}
      <p class="ayuda">
        Último ciclo: {ultimoResumen.archivos} archivo(s) remotos leídos,
        {ultimoResumen.escribio ? 'estado propio publicado' : 'sin cambios propios'}.
      </p>
    {/if}

    <p class="ayuda">
      En el PC elige la carpeta que Syncthing comparte con el teléfono. En Android
      el selector del sistema pide permiso sobre esa misma carpeta. La app
      sincroniza sola cada 15 segundos y al volver a primer plano; el archivo se
      llama <code>rutas-&lt;id&gt;.json</code> y cada dispositivo escribe solo el suyo.
    </p>
  </section>
</div>

<style>
  .configuracion {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 1.25rem;
    align-items: start;
    max-width: 1000px;
  }

  @media (max-width: 900px) {
    .configuracion {
      grid-template-columns: 1fr;
    }
  }

  .tarjeta {
    background: var(--bg-elevada);
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    box-shadow: var(--sombra);
    padding: 1.35rem 1.5rem;
  }

  .encabezado {
    margin-bottom: 1.1rem;
  }

  .encabezado h2 {
    font-size: 1rem;
  }

  .encabezado p {
    margin-top: 0.2rem;
    font-size: 0.86rem;
    color: var(--texto-suave);
  }

  .aviso {
    background: #fff8eb;
    border: 1px solid #f5d9a8;
    color: #7a4b06;
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    font-size: 0.86rem;
    margin-bottom: 1rem;
    line-height: 1.45;
  }

  .formulario {
    display: grid;
    gap: 0.8rem;
    max-width: 460px;
  }

  .formulario.apagado {
    opacity: 0.55;
  }

  .campo-simple {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 0;
  }

  .campo-simple label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .campo-simple input {
    width: 100%;
    min-width: 0;
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.55rem 0.7rem;
    font: inherit;
    color: var(--texto);
    background: #f8fafb;
    outline: none;
  }

  .campo-simple input:disabled {
    color: var(--texto-suave);
    cursor: not-allowed;
  }

  .ayuda {
    font-size: 0.8rem;
    color: #7c8a97;
    margin: 0;
  }

  .primario {
    border: 0;
    border-radius: 8px;
    padding: 0.6rem 0.9rem;
    background: var(--acento);
    color: #fff;
    font-weight: 650;
    font-size: 0.92rem;
    cursor: pointer;
    justify-self: start;
  }

  .primario:hover:not(:disabled) {
    background: #0b5f59;
  }

  .primario:disabled {
    background: #b9c6c4;
    cursor: not-allowed;
  }

  .error {
    margin: 0;
    font-size: 0.84rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .exito {
    margin: 0;
    font-size: 0.86rem;
    color: var(--acento);
    background: var(--acento-suave);
    border: 1px solid #b9e0d8;
    border-radius: 8px;
    padding: 0.45rem 0.6rem;
    font-weight: 550;
  }

  .info h3 {
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: var(--texto-suave);
    margin: 0 0 0.6rem;
  }

  .info ul {
    margin: 0;
    padding-left: 1.1rem;
    display: grid;
    gap: 0.45rem;
    font-size: 0.88rem;
    color: var(--texto);
  }

  .sync {
    grid-column: 1 / -1;
  }

  .sync-estado {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 0.7rem;
    margin-bottom: 1.1rem;
  }

  .sync-estado > div {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    background: #f8fafb;
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.6rem 0.7rem;
    min-width: 0;
  }

  .etiqueta {
    font-size: 0.7rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--texto-suave);
    font-weight: 650;
  }

  .sync-estado strong {
    font-size: 0.9rem;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .sync-estado code {
    font-size: 0.72rem;
    color: #7c8a97;
  }

  .sync-nombre {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-width: 520px;
    margin-bottom: 1rem;
  }

  .sync-nombre label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .fila {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .fila input {
    flex: 1 1 240px;
    min-width: 0;
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.55rem 0.7rem;
    font: inherit;
    color: var(--texto);
    background: #f8fafb;
    outline: none;
  }

  .fila input:disabled {
    color: var(--texto-suave);
    cursor: not-allowed;
  }

  .acciones {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-bottom: 0.9rem;
  }

  .secundario,
  .peligro {
    border-radius: 8px;
    padding: 0.6rem 0.9rem;
    font-weight: 650;
    font-size: 0.92rem;
    cursor: pointer;
    background: transparent;
  }

  .secundario {
    border: 1px solid var(--borde);
    color: var(--texto);
  }

  .secundario:hover:not(:disabled) {
    background: #f0f4f6;
  }

  .peligro {
    border: 1px solid #e6b8b8;
    color: var(--peligro);
  }

  .peligro:hover:not(:disabled) {
    background: #fdf1f1;
  }

  .secundario:disabled,
  .peligro:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .sync .ayuda {
    max-width: 760px;
    line-height: 1.5;
  }
</style>
