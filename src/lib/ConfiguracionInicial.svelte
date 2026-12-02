<script lang="ts">
  //! Pantalla que reemplaza el Inicio mientras faltan los valores por defecto.
  //! Pide precio del combustible, ganancia y recargo antes de dejar ver los
  //! accesos rápidos y los resúmenes; al guardar avisa al Panel para que recargue.
  import { onMount } from 'svelte'
  import CampoNumero from './CampoNumero.svelte'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import {
    enTauri,
    guardarConfiguracion,
    obtenerConfiguracion,
    type ErrorValidacion,
  } from './ipc'

  let { alGuardar }: { alGuardar: () => void } = $props()

  const hayBackend = enTauri()

  let precioCombustible = $state('')
  let ganancia = $state('')
  let recargo = $state('')
  let cargando = $state(true)
  let guardando = $state(false)
  let errores = $state<ErrorValidacion[]>([])
  let errorGeneral = $state('')

  function errorDe(campo: string): string | undefined {
    return errores.find((error) => error.campo === campo)?.mensaje
  }

  function mensajeDeError(e: unknown): string {
    const texto = Array.isArray(e)
      ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
      : String(e)
    if (texto.toLowerCase().includes('no se pudo conectar')) {
      return 'No se pudo conectar. Revisa tu conexión a internet.'
    }
    return texto
  }

  onMount(async () => {
    if (!hayBackend) {
      cargando = false
      return
    }
    try {
      const config = await obtenerConfiguracion()
      // Un 0 es el default de la app (campo sin definir): se deja vacío para
      // que el usuario lo escriba en vez de tener que borrarlo.
      if (config.precio_combustible_l > 0) {
        precioCombustible = textoDeNumero(config.precio_combustible_l)
      }
      if (config.porcentaje_ganancia > 0) {
        ganancia = textoDeNumero(config.porcentaje_ganancia)
      }
      if (config.recargo_nocturno_pct > 0) {
        recargo = textoDeNumero(config.recargo_nocturno_pct)
      }
    } catch (e) {
      errorGeneral = mensajeDeError(e)
    } finally {
      cargando = false
    }
  })

  async function guardar() {
    if (guardando) return
    errores = []
    errorGeneral = ''

    // Sin precio no se puede calcular el costo de la ruta, así que es el único
    // valor obligatorio; ganancia y recargo pueden quedar en 0.
    const precio = numeroDeTexto(precioCombustible)
    if (precio <= 0) {
      errores = [
        {
          campo: 'precio_combustible_l',
          mensaje: 'Ingresa el precio del combustible por litro.',
        },
      ]
      return
    }

    guardando = true
    try {
      await guardarConfiguracion({
        moneda: 'CLP',
        precio_combustible_l: precio,
        porcentaje_ganancia: numeroDeTexto(ganancia),
        recargo_nocturno_pct: numeroDeTexto(recargo),
      })
      alGuardar()
    } catch (e) {
      if (Array.isArray(e)) errores = e as ErrorValidacion[]
      else errorGeneral = mensajeDeError(e)
    } finally {
      guardando = false
    }
  }
</script>

<section class="inicial" aria-labelledby="inicial-titulo">
  <header class="cabecera">
    <span class="icono" aria-hidden="true">⚙</span>
    <div>
      <h2 id="inicial-titulo">Configura tus valores por defecto</h2>
      <p>
        Los usamos para calcular el costo de cada ruta. Solo se piden una vez;
        después puedes cambiarlos en Configuración.
      </p>
    </div>
  </header>

  {#if !hayBackend}
    <p class="aviso" role="status">
      Vista previa sin backend. Abre la app con <code>npm run desktop:dev</code>.
    </p>
  {/if}

  {#if errorGeneral}
    <p class="error" role="alert">{errorGeneral}</p>
  {/if}

  <div class="formulario" class:apagado={cargando}>
    <CampoNumero
      id="precio-inicial"
      etiqueta="Precio del combustible"
      sufijo="$/L"
      bind:valor={precioCombustible}
      ayuda="Por litro, en pesos"
      error={errorDe('precio_combustible_l')}
    />
    <CampoNumero
      id="ganancia-inicial"
      etiqueta="Ganancia por defecto"
      sufijo="%"
      bind:valor={ganancia}
      ayuda="Sobre el costo total"
      error={errorDe('porcentaje_ganancia')}
    />
    <CampoNumero
      id="recargo-inicial"
      etiqueta="Recargo nocturno por defecto"
      sufijo="%"
      bind:valor={recargo}
      ayuda="Sobre el precio con ganancia"
      error={errorDe('recargo_nocturno_pct')}
    />
  </div>

  <div class="acciones">
    <button
      class="primario"
      type="button"
      onclick={guardar}
      disabled={!hayBackend || cargando || guardando}
    >
      {guardando ? 'Guardando…' : 'Guardar y continuar'}
    </button>
  </div>
</section>

<style>
  .inicial {
    display: grid;
    gap: 1.15rem;
    background: var(--bg-elevada);
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    box-shadow: var(--sombra);
    padding: 1.5rem 1.4rem;
  }

  .cabecera {
    display: flex;
    align-items: flex-start;
    gap: 0.85rem;
  }

  .icono {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: var(--acento-suave);
    color: var(--acento);
    font-size: 1.15rem;
    flex: 0 0 auto;
  }

  .cabecera h2 {
    font-size: 1.1rem;
  }

  .cabecera p {
    margin: 0.3rem 0 0;
    font-size: 0.9rem;
    color: var(--texto-suave);
    line-height: 1.5;
    max-width: 55ch;
  }

  .formulario {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 1rem;
  }

  .formulario.apagado {
    opacity: 0.55;
    pointer-events: none;
  }

  .acciones {
    display: flex;
    justify-content: flex-end;
  }

  .aviso {
    margin: 0;
    background: #fff8eb;
    border: 1px solid #f5d9a8;
    color: #7a4b06;
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .error {
    margin: 0;
    font-size: 0.86rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .primario {
    border: 0;
    border-radius: 8px;
    padding: 0.6rem 1.1rem;
    background: var(--acento);
    color: #fff;
    font-weight: 650;
    font-size: 0.9rem;
    cursor: pointer;
  }

  .primario:hover:not(:disabled) {
    background: #0f3a63;
  }

  .primario:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  @media (max-width: 560px) {
    .inicial {
      padding: 1.2rem 1rem;
    }

    .acciones {
      justify-content: stretch;
    }

    .primario {
      width: 100%;
    }
  }
</style>
