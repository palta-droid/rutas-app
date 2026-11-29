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
    elegirCarpetaSync,
    enTauri,
    estadoSincronizacion,
    exportarSync,
    guardarConfiguracion,
    importarSyncTexto,
    obtenerConfiguracion,
    quitarCarpetaSync,
    sincronizarAhora,
    supabaseLogin,
    supabaseLogout,
    supabaseRegistrar,
    type ErrorValidacion,
    type EstadoSincronizacion,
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
  let supabaseUrl = $state(SUPABASE_URL)
  let supabaseAnon = $state(SUPABASE_PUBLISHABLE_KEY)
  let supabaseEmail = $state('')
  let supabasePassword = $state('')
  let editandoSupabase = $state(false)
  let archivoRespaldo = $state<HTMLInputElement | null>(null)
  let syncOcupado = $state(false)
  let sincronizando = $state(false)
  let syncError = $state('')
  let syncMensaje = $state('')

  function errorDe(campo: string): string | undefined {
    return errores.find((error) => error.campo === campo)?.mensaje
  }

  function mensajeDeError(e: unknown): string {
    const texto = Array.isArray(e)
      ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
      : String(e)

    const minusculas = texto.toLowerCase()
    if (minusculas.includes('invalid login credentials')) {
      return 'Email o contraseña incorrectos.'
    }
    if (minusculas.includes('email not confirmed')) {
      return 'Confirma tu email antes de iniciar sesión.'
    }
    if (minusculas.includes('user already registered')) {
      return 'Ya existe una cuenta con ese email.'
    }
    if (minusculas.includes('password should be at least')) {
      return 'La contraseña debe tener al menos 6 caracteres.'
    }
    if (
      minusculas.includes('publishable key') ||
      minusculas.includes('url debe empezar')
    ) {
      return 'La sincronización no está configurada. Pide ayuda al administrador.'
    }
    if (minusculas.includes('sesión de supabase expiró')) {
      return 'Tu sesión expiró. Inicia sesión de nuevo.'
    }
    if (minusculas.includes('no se pudo conectar')) {
      return 'No se pudo conectar. Revisa tu conexión a internet.'
    }
    if (minusculas.includes('supabase')) {
      return 'No se pudo completar la operación. Inténtalo de nuevo.'
    }
    return texto
  }

  /** Valida solo lo que el usuario debe completar. */
  function errorDatosSupabase(): string {
    const faltanConexion =
      !SUPABASE_PRECONFIGURADO &&
      (!supabaseUrl.trim() || !supabaseAnon.trim())

    if (faltanConexion) {
      return 'Completa la configuración avanzada, el email y la contraseña.'
    }
    if (!supabaseEmail.trim() || !supabasePassword) {
      return 'Completa el email y la contraseña.'
    }
    return ''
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
      supabase: 'Cuenta',
      carpeta: 'Carpeta compartida',
      saf: 'Carpeta compartida',
      ninguno: 'Sin configurar',
    }
    return nombres[modo] ?? modo
  }

  async function cargarSync() {
    try {
      sync = await estadoSincronizacion()
      nombreDispositivo = sync.device_name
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

  async function quitarCarpeta() {
    if (syncOcupado) return
    syncOcupado = true
    syncError = ''
    syncMensaje = ''
    try {
      sync = await quitarCarpetaSync()
      syncMensaje = 'Carpeta desactivada.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
    }
  }

  async function sincronizar() {
    if (syncOcupado || !sync?.configurada) return
    syncOcupado = true
    sincronizando = true
    syncError = ''
    syncMensaje = ''
    try {
      const resumen = await sincronizarAhora()
      sync = await estadoSincronizacion()
      const cambios =
        resumen.viajes +
        resumen.vehiculos +
        resumen.configuracion +
        resumen.borrados
      syncMensaje =
        cambios > 0
          ? `Se actualizaron ${cambios} cambio(s).`
          : 'Todo estaba al día.'
    } catch (e) {
      syncError = mensajeDeError(e)
    } finally {
      syncOcupado = false
      sincronizando = false
    }
  }

  async function iniciarSupabase() {
    if (syncOcupado) return
    const errorDatos = errorDatosSupabase()
    if (errorDatos) {
      syncError = errorDatos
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
    const errorDatos = errorDatosSupabase()
    if (errorDatos) {
      syncError = errorDatos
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
      editandoSupabase = false
      syncMensaje = 'Sesión cerrada.'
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
      <li>Cambiar estos valores <strong>no</strong> altera los viajes ya guardados: cada uno conserva los datos que tenía al guardarse.</li>
    </ul>
  </aside>

  <section class="tarjeta sync">
    <header class="encabezado con-accion">
      <div>
        <h2>Sincronización entre dispositivos</h2>
        <p>Mantén tu historial al día en todos tus equipos.</p>
      </div>
      {#if sync?.configurada}
        <button
          class="secundario"
          type="button"
          onclick={sincronizar}
          disabled={!hayBackend || syncOcupado}
        >
          {sincronizando ? 'Sincronizando…' : 'Sincronizar ahora'}
        </button>
      {/if}
    </header>

    {#if sync}
      <div class="sync-estado">
        <div>
          <span class="etiqueta">Este equipo</span>
          <strong>{sync.device_name || 'Sin nombre'}</strong>
        </div>
        <div>
          <span class="etiqueta">Datos</span>
          <strong>{sync.viajes} viajes · {sync.vehiculos} vehículos</strong>
        </div>
        <div>
          <span class="etiqueta">Sincronización</span>
          <strong>{sync.configurada ? nombreModo(sync.modo) : 'Sin configurar'}</strong>
        </div>
        <div>
          <span class="etiqueta">Última actualización</span>
          <strong>{formatearFecha(sync.ultimo_sync)}</strong>
        </div>
      </div>
    {/if}

    <div class="sync-nombre">
      <label for="nombre-dispositivo">Nombre de este equipo</label>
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
      <h3>Tu cuenta</h3>

      {#if sync?.modo === 'supabase' && !editandoSupabase}
        <p class="ayuda">
          Sesión iniciada como
          <strong>{sync.supabase_email || 'tu cuenta'}</strong>.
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
          Inicia sesión para mantener tus viajes sincronizados entre tus equipos.
        </p>

        {#if !SUPABASE_PRECONFIGURADO}
          <details class="avanzado">
            <summary>Configuración avanzada</summary>
            <p class="ayuda">
              Esta versión no tiene la sincronización configurada. Si eres el
              administrador, completa estos datos.
            </p>
            <div class="sync-nombre">
              <label for="supabase-url">URL del servicio</label>
              <input
                id="supabase-url"
                type="url"
                bind:value={supabaseUrl}
                placeholder="https://..."
                disabled={!hayBackend || syncOcupado}
              />
              <label for="supabase-anon">Clave pública</label>
              <input
                id="supabase-anon"
                type="password"
                bind:value={supabaseAnon}
                placeholder="Clave del servicio"
                disabled={!hayBackend || syncOcupado}
              />
            </div>
          </details>
        {/if}

        <div class="sync-nombre">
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

    <div class="bloque">
      <h3>Carpeta compartida</h3>
      <p class="ayuda">
        También puedes usar una carpeta que ya compartas entre tus equipos en
        lugar de la cuenta. En Android, el sistema pedirá permiso para acceder a
        ella.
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
    </div>

    <div class="bloque">
      <h3>Copia de seguridad</h3>
      <p class="ayuda">
        Guarda una copia de tus viajes y configuración, o restáurala en otro
        equipo. No se duplican datos.
      </p>
      <div class="acciones">
        <button
          class="secundario"
          type="button"
          onclick={exportarRespaldo}
          disabled={!hayBackend || syncOcupado}
        >
          Guardar copia
        </button>
        <button
          class="secundario"
          type="button"
          onclick={() => archivoRespaldo?.click()}
          disabled={!hayBackend || syncOcupado}
        >
          Restaurar copia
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

    <p class="ayuda">
      Tus datos se guardan en este equipo y se combinan con los de tus otros
      equipos sin duplicar viajes.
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
    margin-bottom: 1.35rem;
  }

  .encabezado.con-accion {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .encabezado h2 {
    font-size: 1rem;
  }

  .encabezado p {
    margin-top: 0.35rem;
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
    margin-bottom: 1.3rem;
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

  .sync-nombre {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    max-width: 520px;
    margin-bottom: 1.2rem;
  }

  .sync-nombre label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .sync-nombre input {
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

  .sync-nombre input:disabled {
    color: var(--texto-suave);
    cursor: not-allowed;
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
    gap: 0.6rem;
    margin: 0.5rem 0 1.1rem;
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
    padding-top: 1.2rem;
    margin-top: 1rem;
  }

  .bloque h3 {
    font-size: 0.86rem;
    margin: 0 0 0.7rem;
  }

  .bloque > .ayuda {
    margin-bottom: 0.9rem;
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
