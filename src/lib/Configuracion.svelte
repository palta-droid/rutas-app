<script lang="ts">
  import { onMount } from 'svelte'
  import CampoNumero from './CampoNumero.svelte'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import {
    enTauri,
    guardarConfiguracion,
    obtenerConfiguracion,
    type ErrorValidacion,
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

  function errorDe(campo: string): string | undefined {
    return errores.find((error) => error.campo === campo)?.mensaje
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
      errorCarga = Array.isArray(e)
        ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
        : String(e)
    } finally {
      cargando = false
    }
  })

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
</style>
