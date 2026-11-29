<script lang="ts">
  import { onMount } from 'svelte'
  import { open, save } from '@tauri-apps/plugin-dialog'
  import { shareFile } from '@choochmeque/tauri-plugin-sharekit-api'
  import CampoNumero from './CampoNumero.svelte'
  import {
    SUPABASE_PERMITE_REGISTRO,
    SUPABASE_PRECONFIGURADO,
    SUPABASE_PUBLISHABLE_KEY,
    SUPABASE_URL,
  } from './config'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import {
    definirNombreDispositivo,
    definirCarpetaSync,
    definirNubeSync,
    elegirCarpetaSync,
    enTauri,
    estadoSincronizacion,
    exportarSync,
    guardarConfiguracion,
    importarSyncTexto,
    obtenerConfiguracion,
    quitarCarpetaSync,
    quitarNubeSync,
    sincronizarAhora,
    supabaseLogin,
    supabaseLogout,
    supabaseRegistrar,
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
  let nubeUrl = $state('')
  let nubeToken = $state('')
  let editandoNube = $state(false)
  let supabaseUrl = $state(SUPABASE_URL)
  let supabaseAnon = $state(SUPABASE_PUBLISHABLE_KEY)
  let supabaseEmail = $state('')
  let supabasePassword = $state('')
  let editandoSupabase = $state(false)
  let archivoRespaldo = $state<HTMLInputElement | null>(null)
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

  function nombreModo(modo: string): string {
    const nombres: Record<string, string> = {
      supabase: 'Supabase',
      nube: 'Cloudflare Worker',
      carpeta: 'Carpeta',
      saf: 'Carpeta (SAF)',
      ninguno: 'Sin configurar',
    }
    return nombres[modo] ?? modo
  }

  async function cargarSync() {
    try {
      sync = await estadoSincronizacion()
      nombreDispositivo = sync.device_name
      nubeUrl = sync.nube_url
      supabaseUrl = SUPABASE_URL || sync.supabase_url
      supabaseAnon = SUPABASE_PUBLISHABLE_KEY || sync.supabase_anon
      supabaseEmail = sync.supabase_email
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

  async function conectarNube() {
    if (syncOcupado) return
    if (!nubeUrl.trim() || !nubeToken.trim()) {
      syncError = 'Completa la URL y el token del Worker.'
      return
    }
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await definirNubeSync(nubeUrl, nubeToken)
      nubeUrl = sync.nube_url
      nubeToken = ''
      editandoNube = false
      nombreDispositivo = sync.device_name
      syncMensaje = 'Nube conectada. La sincronización automática queda activada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function desconectarNube() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await quitarNubeSync()
      ultimoResumen = null
      editandoNube = false
      syncMensaje = 'Nube desconectada. Los snapshots del servidor no se borran.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function iniciarSupabase() {
    if (syncOcupado) return
    if (
      !supabaseUrl.trim() ||
      !supabaseAnon.trim() ||
      !supabaseEmail.trim() ||
      !supabasePassword
    ) {
      syncError = 'Completa la URL, la anon key, el email y la contraseña.'
      return
    }
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await supabaseLogin(
        supabaseUrl,
        supabaseAnon,
        supabaseEmail,
        supabasePassword,
      )
      supabaseUrl = sync.supabase_url
      supabaseEmail = sync.supabase_email
      supabasePassword = ''
      editandoSupabase = false
      nombreDispositivo = sync.device_name
      syncMensaje = 'Sesión iniciada. La sincronización automática queda activada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function registrarSupabase() {
    if (syncOcupado) return
    if (
      !supabaseUrl.trim() ||
      !supabaseAnon.trim() ||
      !supabaseEmail.trim() ||
      !supabasePassword
    ) {
      syncError = 'Completa la URL, la anon key, el email y la contraseña.'
      return
    }
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await supabaseRegistrar(
        supabaseUrl,
        supabaseAnon,
        supabaseEmail,
        supabasePassword,
      )
      supabaseUrl = sync.supabase_url
      supabaseEmail = sync.supabase_email
      supabasePassword = ''
      editandoSupabase = false
      nombreDispositivo = sync.device_name
      syncMensaje = 'Cuenta creada y sesión iniciada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function salirSupabase() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await supabaseLogout()
      ultimoResumen = null
      editandoSupabase = false
      syncMensaje = 'Sesión de Supabase cerrada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function exportarRespaldo() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      if (sync?.plataforma === 'android' || sync?.plataforma === 'ios') {
        const resultado = await exportarSync(null)
        await shareFile(`file://${encodeURI(resultado.ruta)}`, {
          mimeType: 'application/json',
          title: 'rutas-respaldo.json',
        })
        syncMensaje = `Respaldo listo para compartir (${resultado.viajes} viajes).`
      } else {
        const ruta = await save({
          title: 'Guardar respaldo de Rutas App',
          defaultPath: 'rutas-respaldo.json',
          filters: [{ name: 'JSON', extensions: ['json'] }],
        })
        if (!ruta) return

        const resultado = await exportarSync(ruta)
        syncMensaje = `Respaldo exportado en ${resultado.ruta}`
      }
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function importarRespaldo(evento: Event) {
    const input = evento.currentTarget as HTMLInputElement
    const archivo = input.files?.[0]
    input.value = ''
    if (!archivo) return

    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      const texto = await archivo.text()
      const resumen = await importarSyncTexto(texto)
      sync = await estadoSincronizacion()
      const cambios =
        resumen.viajes +
        resumen.vehiculos +
        resumen.configuracion +
        resumen.borrados
      syncMensaje = `Respaldo importado: ${cambios} cambio(s) aplicados.`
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
      syncMensaje = 'Carpeta desactivada.'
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
        <p>Comparte el historial entre el PC y Android sin instalar apps extra.</p>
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
          <span class="etiqueta">Destino · {nombreModo(sync.modo)}</span>
          <strong>{sync.configurada ? sync.destino : 'Sin configurar'}</strong>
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

    <div class="bloque">
      <h3>Supabase</h3>

      {#if sync?.modo === 'supabase' && !editandoSupabase}
        <p class="ayuda">
          Conectado como <strong>{sync.supabase_email || 'usuario'}</strong> a
          <code>{sync.supabase_url}</code>.
        </p>
        <div class="acciones">
          <button
            class="secundario"
            type="button"
            onclick={() => (editandoSupabase = true)}
            disabled={syncOcupado}
          >
            Cambiar cuenta
          </button>
          <button
            class="peligro"
            type="button"
            onclick={salirSupabase}
            disabled={syncOcupado}
          >
            Cerrar sesión
          </button>
        </div>
      {:else}
        <p class="ayuda">
          Crea un proyecto en Supabase, ejecuta <code>supabase/schema.sql</code> y
          pega la URL del proyecto y la <strong>publishable key</strong> (la
          antigua <code>anon</code>). La misma cuenta sirve para el PC y el
          teléfono.
        </p>
        <div class="sync-nombre">
          {#if SUPABASE_PRECONFIGURADO}
            <p class="ayuda">
              Proyecto configurado por la app:
              <code>{supabaseUrl}</code>.
            </p>
          {:else}
            <label for="supabase-url">Project URL</label>
            <input
              id="supabase-url"
              type="url"
              bind:value={supabaseUrl}
              placeholder="https://xxxx.supabase.co"
              disabled={!hayBackend || syncOcupado}
            />
            <label for="supabase-anon">Publishable key (o anon legacy)</label>
            <input
              id="supabase-anon"
              type="password"
              bind:value={supabaseAnon}
              placeholder="sb_publishable_... o eyJ..."
              disabled={!hayBackend || syncOcupado}
            />
          {/if}
          <label for="supabase-email">Email</label>
          <input
            id="supabase-email"
            type="email"
            bind:value={supabaseEmail}
            placeholder="tu@email.com"
            disabled={!hayBackend || syncOcupado}
          />
          <label for="supabase-password">Contraseña</label>
          <input
            id="supabase-password"
            type="password"
            bind:value={supabasePassword}
            placeholder="••••••••"
            disabled={!hayBackend || syncOcupado}
          />
        </div>
        <div class="acciones">
          <button
            class="primario"
            type="button"
            onclick={iniciarSupabase}
            disabled={!hayBackend || syncOcupado}
          >
            Iniciar sesión
          </button>
          {#if SUPABASE_PERMITE_REGISTRO}
            <button
              class="secundario"
              type="button"
              onclick={registrarSupabase}
              disabled={!hayBackend || syncOcupado}
            >
              Crear cuenta
            </button>
          {/if}
          {#if sync?.modo === 'supabase'}
            <button
              class="secundario"
              type="button"
              onclick={() => (editandoSupabase = false)}
              disabled={syncOcupado}
            >
              Cancelar
            </button>
          {/if}
        </div>
        {#if !SUPABASE_PERMITE_REGISTRO}
          <p class="ayuda">
            Las cuentas las crea el administrador. Pide tus credenciales para
            iniciar sesión.
          </p>
        {/if}
      {/if}
    </div>

    <details class="avanzado" open={sync?.modo === 'nube'}>
      <summary>Cloudflare Worker (alternativa)</summary>
      <p class="ayuda">Se usa solo si Supabase no está conectado.</p>

      <div class="bloque">
        {#if sync?.modo === 'nube' && !editandoNube}
          <p class="ayuda">
            Conectado a <code>{sync.nube_url}</code>. La app sube su snapshot y
            recibe los de los demás cada 15 segundos.
          </p>
          <div class="acciones">
            <button
              class="secundario"
              type="button"
              onclick={() => (editandoNube = true)}
              disabled={syncOcupado}
            >
              Cambiar URL o token
            </button>
            <button
              class="peligro"
              type="button"
              onclick={desconectarNube}
              disabled={syncOcupado}
            >
              Desconectar nube
            </button>
          </div>
        {:else}
          <p class="ayuda">
            Pega la URL del Worker y el token que definiste con
            <code>wrangler secret put SYNC_TOKEN</code>.
          </p>
          <div class="sync-nombre">
            <label for="nube-url">URL del Worker</label>
            <input
              id="nube-url"
              type="url"
              bind:value={nubeUrl}
              placeholder="https://rutas-sync.tu-cuenta.workers.dev"
              disabled={!hayBackend || syncOcupado}
            />
            <label for="nube-token">Token</label>
            <input
              id="nube-token"
              type="password"
              bind:value={nubeToken}
              placeholder="token secreto"
              disabled={!hayBackend || syncOcupado}
            />
          </div>
          <div class="acciones">
            <button
              class="primario"
              type="button"
              onclick={conectarNube}
              disabled={!hayBackend || syncOcupado}
            >
              Conectar nube
            </button>
            {#if sync?.modo === 'nube'}
              <button
                class="secundario"
                type="button"
                onclick={() => (editandoNube = false)}
                disabled={syncOcupado}
              >
                Cancelar
              </button>
            {/if}
          </div>
        {/if}
      </div>
    </details>

    {#if sync?.modo !== 'nube'}
      <details class="avanzado">
        <summary>Carpeta compartida (Syncthing / Nextcloud)</summary>
        <p class="ayuda">
          Alternativa sin nube: elige una carpeta que Syncthing mueva entre el PC
          y el teléfono. En Android el selector del sistema pide permiso SAF.
        </p>
        <div class="acciones">
          <button
            class="secundario"
            type="button"
            onclick={elegirCarpeta}
            disabled={!hayBackend || syncOcupado}
          >
            {sync?.modo === 'carpeta' || sync?.modo === 'saf'
              ? 'Cambiar carpeta'
              : 'Elegir carpeta'}
          </button>
          {#if sync?.modo === 'carpeta' || sync?.modo === 'saf'}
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
      </details>
    {/if}

    {#if sync?.configurada}
      <div class="acciones">
        <button
          class="secundario"
          type="button"
          onclick={sincronizar}
          disabled={!hayBackend || syncOcupado}
        >
          {syncOcupado ? 'Sincronizando…' : 'Sincronizar ahora'}
        </button>
      </div>
    {/if}

    <div class="bloque">
      <h3>Respaldo manual</h3>
      <p class="ayuda">
        Exporta un JSON con viajes, vehículos y configuración. Si lo importás en
        otro dispositivo, el merge no duplica nada.
      </p>
      <div class="acciones">
        <button
          class="secundario"
          type="button"
          onclick={exportarRespaldo}
          disabled={!hayBackend || syncOcupado}
        >
          Exportar respaldo
        </button>
        <button
          class="secundario"
          type="button"
          onclick={() => archivoRespaldo?.click()}
          disabled={!hayBackend || syncOcupado}
        >
          Importar respaldo
        </button>
        <input
          bind:this={archivoRespaldo}
          type="file"
          accept="application/json,.json"
          onchange={importarRespaldo}
          hidden
        />
      </div>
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
      El motor de fusión es local: cada dispositivo escribe su propio snapshot y
      la app mezcla lo que llega. Funciona sin conexión y sin conflictos.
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

  .bloque,
  .avanzado {
    border-top: 1px solid var(--borde);
    padding-top: 1rem;
    margin-top: 0.6rem;
  }

  .bloque h3 {
    font-size: 0.86rem;
    margin: 0 0 0.35rem;
  }

  .avanzado summary {
    cursor: pointer;
    font-size: 0.88rem;
    font-weight: 650;
    color: var(--texto-suave);
  }

  .avanzado[open] summary {
    margin-bottom: 0.55rem;
  }
</style>
