<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import CampoNumero from './CampoNumero.svelte'
  import ConfiguracionInicial from './ConfiguracionInicial.svelte'
  import Desglose from './Desglose.svelte'
  import {
    calcularRuta,
    enTauri,
    guardarViaje,
    listarVehiculos,
    obtenerConfiguracion,
    type Configuracion,
    type Vehiculo,
  } from './ipc'
  import { pesos, numero } from './formato'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import type { DesgloseCosto, EntradaCalculo, ErrorValidacion } from './ipc'

  interface FilaAdicional {
    id: number
    concepto: string
    monto: string
  }

  // Los defaults llegan de Configuración y del vehículo elegido al montar.
  let distancia = $state('')
  let precioCombustible = $state('')
  let rendimiento = $state('')
  let horas = $state('')
  let tarifa = $state('')
  let ganancia = $state('')
  let recargo = $state('')
  let nocturno = $state(false)
  let adicionales = $state<FilaAdicional[]>([])
  let siguienteId = 0

  let vehiculos = $state<Vehiculo[]>([])
  let vehiculoId = $state<number | null>(null)
  let config = $state<Configuracion | null>(null)
  // Hasta que el usuario toca el formulario no mostramos errores de campos
  // todavía vacíos.
  let interactuado = $state(false)

  const hayBackend = enTauri()

  let desglose = $state<DesgloseCosto | null>(null)
  let errores = $state<ErrorValidacion[]>([])
  let calculando = $state(false)
  let fallo = $state('')

  // Formulario de guardado (Fase 5)
  let fecha = $state(fechaHoy())
  let origen = $state('')
  let destino = $state('')
  let notas = $state('')
  let guardando = $state(false)
  let erroresGuardado = $state<ErrorValidacion[]>([])
  let errorGuardadoGeneral = $state('')

  let toast = $state('')
  let toastTimer: ReturnType<typeof setTimeout> | undefined

  function mostrarToast(mensaje: string) {
    toast = mensaje
    if (toastTimer) clearTimeout(toastTimer)
    toastTimer = setTimeout(() => {
      toast = ''
    }, 3500)
  }

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer)
  })

  function fechaHoy(): string {
    const hoy = new Date()
    const dosDigitos = (n: number) => String(n).padStart(2, '0')
    return `${hoy.getFullYear()}-${dosDigitos(hoy.getMonth() + 1)}-${dosDigitos(hoy.getDate())}`
  }

  // Contador de peticiones para descartar respuestas viejas si el usuario
  // escribe rápido. No es `$state` a propósito: no debe disparar el efecto.
  let peticion = 0

  function aplicarConfig(config: Configuracion) {
    precioCombustible = textoDeNumero(config.precio_combustible_l)
    ganancia = textoDeNumero(config.porcentaje_ganancia)
    recargo = textoDeNumero(config.recargo_nocturno_pct)
  }

  function aplicarVehiculo(vehiculo: Vehiculo) {
    rendimiento = textoDeNumero(vehiculo.rendimiento_km_l)
    tarifa = textoDeNumero(vehiculo.tarifa_hora)
    ganancia = textoDeNumero(vehiculo.porcentaje_ganancia)
    recargo = textoDeNumero(vehiculo.recargo_nocturno_pct)
  }

  function cambiarVehiculo() {
    const elegido = vehiculos.find((vehiculo) => vehiculo.id === vehiculoId)
    if (elegido) aplicarVehiculo(elegido)
  }

  async function cargarDefaults() {
    if (!hayBackend) return
    try {
      const [cfg, lista] = await Promise.all([
        obtenerConfiguracion(),
        listarVehiculos(true),
      ])
      config = cfg
      vehiculos = lista
      aplicarConfig(cfg)

      const primero = lista[0]
      if (primero && primero.id !== null) {
        vehiculoId = primero.id
        aplicarVehiculo(primero)
      }
    } catch {
      // Sin defaults disponibles el formulario queda vacío; no es bloqueante.
    }
  }

  onMount(() => {
    void cargarDefaults()
  })

  // Sin precio de combustible no hay forma de calcular: la calculadora se
  // reemplaza por la misma configuración inicial que muestra el Inicio.
  const faltaPrecio = $derived(
    hayBackend && config !== null && config.precio_combustible_l <= 0,
  )

  const entrada = $derived<EntradaCalculo>({
    distancia_km: numeroDeTexto(distancia),
    precio_combustible_l: numeroDeTexto(precioCombustible),
    rendimiento_km_l: numeroDeTexto(rendimiento),
    horas_conduccion: numeroDeTexto(horas),
    tarifa_hora: numeroDeTexto(tarifa),
    porcentaje_ganancia: numeroDeTexto(ganancia),
    recargo_nocturno_pct: numeroDeTexto(recargo),
    es_nocturno: nocturno,
    costos_adicionales: adicionales.map((fila) => ({
      concepto: fila.concepto,
      monto: numeroDeTexto(fila.monto),
    })),
  })

  const erroresPorCampo = $derived(
    new Map(errores.map((error) => [error.campo, error.mensaje])),
  )

  function errorDe(campo: string): string | undefined {
    return erroresPorCampo.get(campo)
  }

  /** No mostramos errores hasta que el usuario haya tocado el formulario. */
  function errorVisible(campo: string): string | undefined {
    return interactuado ? errorDe(campo) : undefined
  }

  function agregarAdicional() {
    adicionales.push({ id: siguienteId++, concepto: '', monto: '' })
  }

  function quitarAdicional(id: number) {
    adicionales = adicionales.filter((fila) => fila.id !== id)
  }

  function errorGuardadoDe(campo: string): string | undefined {
    return erroresGuardado.find((error) => error.campo === campo)?.mensaje
  }

  async function guardar() {
    if (!desglose || guardando) return

    guardando = true
    erroresGuardado = []
    errorGuardadoGeneral = ''
    try {
      const id = await guardarViaje({
        fecha,
        origen,
        destino,
        notas,
        vehiculo_id: vehiculoId,
        entrada,
      })
      mostrarToast(`Viaje #${id} guardado en el historial.`)
      limpiarFormulario()
    } catch (e) {
      if (Array.isArray(e)) {
        erroresGuardado = e as ErrorValidacion[]
        errorGuardadoGeneral =
          erroresGuardado.find((error) => error.campo === 'general')?.mensaje ?? ''
      } else {
        errorGuardadoGeneral = String(e)
      }
    } finally {
      guardando = false
    }
  }

  /** Deja el formulario listo para el siguiente viaje, con los defaults. */
  function limpiarFormulario() {
    distancia = ''
    horas = ''
    nocturno = false
    adicionales = []
    origen = ''
    destino = ''
    notas = ''
    fecha = fechaHoy()
    interactuado = false

    errores = []
    erroresGuardado = []
    errorGuardadoGeneral = ''

    // Vuelve a los defaults: configuración + vehículo elegido.
    if (config) aplicarConfig(config)
    cambiarVehiculo()
  }

  function vaciar() {
    limpiarFormulario()
  }

  // Cálculo en vivo con un pequeño debounce. En modo navegador no hay IPC, así
  // que no se dispara nada (la UI lo explica en pantalla).
  $effect(() => {
    const datos = entrada
    if (!hayBackend) return

    const turno = ++peticion
    const temporizador = setTimeout(async () => {
      calculando = true
      try {
        const resultado = await calcularRuta(datos)
        if (turno !== peticion) return
        desglose = resultado
        errores = []
        fallo = ''
      } catch (e) {
        if (turno !== peticion) return
        if (Array.isArray(e)) {
          errores = e as ErrorValidacion[]
          desglose = null
        } else {
          // Error de transporte o del comando, no de validación.
          fallo = String(e)
          desglose = null
        }
      } finally {
        if (turno === peticion) calculando = false
      }
    }, 120)

    return () => clearTimeout(temporizador)
  })
</script>

{#if faltaPrecio}
  <ConfiguracionInicial alGuardar={() => cargarDefaults()} />
{:else}
  <div class="calculadora">
    <section class="tarjeta" oninput={() => (interactuado = true)}>
      <header class="encabezado">
        <div>
          <h2>Datos de la ruta</h2>
          <p>El desglose se recalcula al escribir.</p>
        </div>
        <button class="secundario" type="button" onclick={vaciar}>Vaciar</button>
      </header>

      {#if !hayBackend}
        <div class="aviso" role="status">
          <strong>Vista previa sin backend.</strong>
          Esta página corre en el navegador y los cálculos viven en Rust. Para usarla,
          abre la app con <code>npm run desktop:dev</code>.
        </div>
      {/if}

      <div class="selector-vehiculo">
        <label for="vehiculo">Vehículo</label>
        <select
          id="vehiculo"
          bind:value={vehiculoId}
          onchange={() => {
            interactuado = true
            cambiarVehiculo()
          }}
        >
          <option value={null}>Sin vehículo (valores manuales)</option>
          {#each vehiculos as vehiculo (vehiculo.id)}
            <option value={vehiculo.id}>
              {vehiculo.nombre} · {numero(vehiculo.rendimiento_km_l, 1)} km/L
            </option>
          {/each}
        </select>
        {#if vehiculos.length === 0}
          <p class="ayuda">Sin vehículos activos. Créalos en la sección Vehículos.</p>
        {:else}
          <p class="ayuda">Al elegirlo se cargan rendimiento, tarifa y porcentajes.</p>
        {/if}
      </div>

      <div class="grilla">
        <CampoNumero
          id="distancia"
          etiqueta="Distancia"
          sufijo="km"
          bind:valor={distancia}
          error={errorVisible('distancia_km')}
        />
        <CampoNumero
          id="precio"
          etiqueta="Precio del combustible"
          sufijo="$/L"
          bind:valor={precioCombustible}
          error={errorVisible('precio_combustible_l')}
        />
        <CampoNumero
          id="rendimiento"
          etiqueta="Rendimiento"
          sufijo="km/L"
          bind:valor={rendimiento}
          ayuda="Debe ser mayor que 0"
          error={errorVisible('rendimiento_km_l')}
        />
        <CampoNumero
          id="horas"
          etiqueta="Horas de conducción"
          sufijo="h"
          bind:valor={horas}
          error={errorVisible('horas_conduccion')}
        />
        <CampoNumero
          id="tarifa"
          etiqueta="Tarifa por hora"
          sufijo="$/h"
          bind:valor={tarifa}
          error={errorVisible('tarifa_hora')}
        />
        <CampoNumero
          id="ganancia"
          etiqueta="Ganancia"
          sufijo="%"
          bind:valor={ganancia}
          ayuda="Sobre el costo total"
          error={errorVisible('porcentaje_ganancia')}
        />
      </div>

      <div class="nocturno">
        <div class="campo-nocturno">
          <span class="etiqueta-campo">Nocturno</span>
          <label class="interruptor">
            <input type="checkbox" bind:checked={nocturno} />
            <span>Viaje nocturno</span>
          </label>
        </div>
        <CampoNumero
          id="recargo"
          etiqueta="Recargo nocturno"
          sufijo="%"
          bind:valor={recargo}
          ayuda="Sobre el precio con ganancia"
          error={errorVisible('recargo_nocturno_pct')}
        />
      </div>

      <div class="adicionales">
        <div class="fila-titulo">
          <h3>Costos adicionales</h3>
          <button class="secundario" type="button" onclick={agregarAdicional}>
            + Agregar
          </button>
        </div>

        {#if adicionales.length === 0}
          <p class="vacio">Sin costos extra (peajes, estacionamiento, viáticos…).</p>
        {/if}

        {#each adicionales as fila, indice (fila.id)}
          <div class="fila-adicional">
            <div class="campo-concepto">
              <label for={`concepto-${fila.id}`}>Concepto</label>
              <input
                id={`concepto-${fila.id}`}
                type="text"
                placeholder="Peaje, estacionamiento…"
                bind:value={fila.concepto}
                aria-invalid={!!errorVisible(`costos_adicionales[${indice}].concepto`)}
              />
              {#if errorVisible(`costos_adicionales[${indice}].concepto`)}
                <p class="error">{errorVisible(`costos_adicionales[${indice}].concepto`)}</p>
              {/if}
            </div>
            <CampoNumero
              id={`monto-${fila.id}`}
              etiqueta="Monto"
              sufijo="$"
              bind:valor={fila.monto}
              error={errorVisible(`costos_adicionales[${indice}].monto`)}
            />
            <button
              class="quitar"
              type="button"
              aria-label="Quitar costo adicional"
              title="Quitar"
              onclick={() => quitarAdicional(fila.id)}
            >
              ×
            </button>
          </div>
        {/each}
      </div>
    </section>

    <aside class="resultado">
      <div class="tarjeta resultado-caja">
        {#if !hayBackend}
          <p class="resultado-titulo">Precio final</p>
          <p class="precio apagado">—</p>
          <p class="nota">
            El cálculo se ejecuta en el backend Rust de la app de escritorio.
          </p>
        {:else if fallo}
          <p class="resultado-titulo">Error</p>
          <p class="precio chico mal">No se pudo calcular</p>
          <p class="nota">{fallo}</p>
        {:else if desglose}
          <p class="resultado-titulo">Precio final</p>
          <p class="precio">{pesos(desglose.precio_final)}</p>
          <p class="por-km">
            {pesos(desglose.precio_final_por_km)} por km · {pesos(desglose.costo_total)} de costo
          </p>
          <Desglose {desglose} />
        {:else if errores.length > 0 && interactuado}
          <p class="resultado-titulo">Faltan datos</p>
          <p class="precio chico">Revisa {errores.length}
            {errores.length === 1 ? 'campo' : 'campos'}</p>
          <p class="nota">Los errores están marcados en el formulario.</p>
        {:else if errores.length > 0}
          <p class="resultado-titulo">Precio final</p>
          <p class="precio apagado">—</p>
          <p class="nota">Completa los datos para ver el desglose.</p>
        {:else}
          <p class="resultado-titulo">Precio final</p>
          <p class="precio apagado">Calculando…</p>
        {/if}
      </div>

      <div class="tarjeta guardar">
        <h3>Guardar en el historial</h3>

        <div class="campo-simple">
          <label for="fecha">Fecha</label>
          <input
            id="fecha"
            type="date"
            bind:value={fecha}
            aria-invalid={!!errorGuardadoDe('fecha')}
          />
          {#if errorGuardadoDe('fecha')}
            <p class="error">{errorGuardadoDe('fecha')}</p>
          {/if}
        </div>

        <div class="grilla-dos">
          <div class="campo-simple">
            <label for="origen">Origen</label>
            <input
              id="origen"
              type="text"
              placeholder="Santiago"
              bind:value={origen}
              aria-invalid={!!errorGuardadoDe('origen')}
            />
          </div>
          <div class="campo-simple">
            <label for="destino">Destino</label>
            <input
              id="destino"
              type="text"
              placeholder="Valparaíso"
              bind:value={destino}
              aria-invalid={!!errorGuardadoDe('origen')}
            />
          </div>
        </div>
        {#if errorGuardadoDe('origen')}
          <p class="error">{errorGuardadoDe('origen')}</p>
        {/if}

        <div class="campo-simple">
          <label for="notas">Notas</label>
          <textarea id="notas" rows="2" placeholder="Opcional" bind:value={notas}></textarea>
        </div>

        {#if errorGuardadoGeneral}
          <p class="error" role="alert">{errorGuardadoGeneral}</p>
        {/if}

        <button class="primario" type="button" onclick={guardar} disabled={!desglose || guardando}>
          {guardando ? 'Guardando…' : 'Guardar viaje'}
        </button>
        {#if !hayBackend}
          <p class="nota">Necesita la app de escritorio para escribir en SQLite.</p>
        {/if}
      </div>
    </aside>
  </div>
{/if}

{#if toast}
  <div class="toast" role="status" aria-live="polite">{toast}</div>
{/if}

<style>
  .calculadora {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 1.25rem;
    align-items: start;
  }

  @media (max-width: 1000px) {
    .calculadora {
      grid-template-columns: 1fr;
    }

    .resultado {
      position: static;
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
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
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

  .selector-vehiculo {
    display: flex;
    flex-direction: column;
    gap: 0.32rem;
    margin-bottom: 1rem;
    max-width: 420px;
  }

  .selector-vehiculo label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .selector-vehiculo select {
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.55rem 0.7rem;
    font: inherit;
    color: var(--texto);
    background: #fff;
    outline: none;
  }

  .selector-vehiculo select:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .ayuda {
    font-size: 0.8rem;
    color: #7c8a97;
    margin: 0;
  }

  .grilla {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.9rem 1rem;
  }

  @media (max-width: 760px) {
    .grilla {
      grid-template-columns: 1fr;
    }

    .fila-adicional {
      grid-template-columns: 1fr 110px 32px;
    }
  }

  @media (max-width: 560px) {
    .tarjeta {
      padding: 1.1rem 1rem;
    }

    .fila-adicional {
      grid-template-columns: 1fr 96px 32px;
    }

    .grilla-dos {
      grid-template-columns: 1fr;
    }

    .precio {
      font-size: 1.8rem;
    }
  }

  .nocturno {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    align-items: start;
    gap: 1rem;
    margin-top: 1rem;
    padding-top: 1rem;
    border-top: 1px solid #eef1f4;
  }

  .campo-nocturno {
    display: flex;
    flex-direction: column;
    gap: 0.32rem;
  }

  .etiqueta-campo {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
    letter-spacing: 0.01em;
  }

  .interruptor {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    min-height: 2.76rem;
    box-sizing: border-box;
    font-size: 0.94rem;
    font-weight: 550;
    padding: 0.55rem 0.7rem;
    border: 1px solid var(--borde);
    border-radius: 8px;
    background: #fff;
    cursor: pointer;
    user-select: none;
  }

  .interruptor:hover {
    border-color: #c3d0d8;
  }

  .interruptor:focus-within {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .interruptor input {
    width: 16px;
    height: 16px;
    accent-color: var(--acento);
  }

  .adicionales {
    margin-top: 1.35rem;
    padding-top: 1rem;
    border-top: 1px solid #eef1f4;
    display: grid;
    gap: 0.6rem;
  }

  .fila-titulo {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  h3 {
    font-size: 0.9rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--texto-suave);
  }

  .vacio {
    font-size: 0.86rem;
    color: #7c8a97;
  }

  .fila-adicional {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 140px 32px;
    gap: 0.6rem;
    align-items: end;
    padding: 0.5rem;
    border: 1px dashed #e3e9ee;
    border-radius: 8px;
  }

  .campo-concepto {
    display: flex;
    flex-direction: column;
    gap: 0.32rem;
  }

  .campo-concepto label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .campo-concepto input {
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.55rem 0.7rem;
    font: inherit;
    color: var(--texto);
    outline: none;
  }

  .campo-concepto input:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .campo-concepto input[aria-invalid='true'] {
    border-color: #d92d20;
  }

  .error {
    margin: 0;
    font-size: 0.8rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .quitar {
    width: 32px;
    height: 36px;
    border: 1px solid var(--borde);
    border-radius: 8px;
    background: #fff;
    color: #98a6b2;
    font-size: 1.1rem;
    line-height: 1;
    cursor: pointer;
  }

  .quitar:hover {
    color: var(--peligro);
    border-color: #f0b8b2;
    background: #fef3f2;
  }

  .secundario {
    border: 1px solid var(--borde);
    background: #fff;
    color: var(--texto);
    border-radius: 8px;
    padding: 0.32rem 0.7rem;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
  }

  .secundario:hover {
    border-color: #c6d0d9;
    background: #f8fafb;
  }

  .aviso {
    background: #fff8eb;
    border: 1px solid #f5d9a8;
    color: #7a4b06;
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    font-size: 0.86rem;
    margin-bottom: 1.1rem;
    line-height: 1.45;
  }

  .resultado {
    position: sticky;
    top: 0;
    display: grid;
    gap: 1rem;
    min-width: 0;
  }

  .resultado-caja {
    display: grid;
    gap: 0.2rem;
  }

  .resultado-titulo {
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: var(--texto-suave);
    font-weight: 600;
  }

  .precio {
    font-size: 2rem;
    font-weight: 700;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
    margin: 0.1rem 0 0.15rem;
  }

  .precio.apagado {
    color: #b3bfc9;
  }

  .precio.chico {
    font-size: 1.1rem;
  }

  .precio.mal {
    color: var(--peligro);
  }

  .por-km {
    font-size: 0.84rem;
    color: var(--texto-suave);
    margin-bottom: 0.9rem;
  }

  .nota {
    font-size: 0.86rem;
    color: var(--texto-suave);
    line-height: 1.45;
  }

  .guardar {
    display: grid;
    gap: 0.7rem;
    min-width: 0;
  }

  .guardar h3 {
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: var(--texto-suave);
  }

  .campo-simple {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 0;
  }

  .campo-simple label {
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .campo-simple input,
  .campo-simple textarea {
    width: 100%;
    min-width: 0;
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
    font: inherit;
    color: var(--texto);
    background: #fff;
    outline: none;
    resize: vertical;
  }

  .campo-simple input:focus,
  .campo-simple textarea:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .campo-simple input[aria-invalid='true'] {
    border-color: #d92d20;
  }

  .grilla-dos {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 0.6rem;
    min-width: 0;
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
    transition: background 120ms ease;
  }

  .primario:hover:not(:disabled) {
    background: #0f3a63;
  }

  .primario:disabled {
    background: #b3bec9;
    cursor: not-allowed;
  }

  /* Overrides al final: las reglas base de arriba tienen la última palabra
     por orden de aparición si no se repiten aquí. */
  @media (max-width: 1000px) {
    .resultado {
      position: static;
    }
  }

  @media (max-width: 760px) {
    .fila-adicional {
      grid-template-columns: 1fr 110px 32px;
    }
  }

  @media (max-width: 560px) {
    .fila-adicional {
      grid-template-columns: 1fr 96px 32px;
    }

    .grilla-dos {
      grid-template-columns: 1fr;
    }
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: calc(1.25rem + env(safe-area-inset-bottom));
    transform: translateX(-50%);
    z-index: 60;
    max-width: min(92vw, 420px);
    padding: 0.7rem 1rem;
    border-radius: 10px;
    background: #101d26;
    color: #fff;
    font-size: 0.9rem;
    font-weight: 600;
    text-align: center;
    box-shadow: 0 12px 30px rgb(0 0 0 / 28%);
    animation: toast-in 160ms ease-out;
  }

  @media (max-width: 900px) {
    .toast {
      bottom: calc(84px + env(safe-area-inset-bottom));
    }
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }
</style>
