<script lang="ts">
  import { onMount } from 'svelte'
  import CampoNumero from './CampoNumero.svelte'
  import { esMovil } from './dispositivo'
  import { pesos, numero } from './formato'
  import { numeroDeTexto, textoDeNumero } from './numeros'
  import {
    desactivarVehiculo,
    eliminarVehiculo,
    enTauri,
    guardarVehiculo,
    listarVehiculos,
    type ErrorValidacion,
    type Vehiculo,
  } from './ipc'

  interface FormVehiculo {
    id: number | null
    nombre: string
    rendimiento: string
    tarifa: string
    ganancia: string
    recargo: string
    activo: boolean
  }

  const hayBackend = enTauri()

  let vehiculos = $state<Vehiculo[]>([])
  let cargando = $state(false)
  let errorLista = $state('')
  let form = $state<FormVehiculo>(formVacio())
  let errores = $state<ErrorValidacion[]>([])
  let guardando = $state(false)
  let mensaje = $state('')

  function formVacio(): FormVehiculo {
    return {
      id: null,
      nombre: '',
      rendimiento: '',
      tarifa: '',
      ganancia: '',
      recargo: '',
      activo: true,
    }
  }

  const editando = $derived(form.id !== null)

  function errorDe(campo: string): string | undefined {
    return errores.find((error) => error.campo === campo)?.mensaje
  }

  function aVehiculo(datos: FormVehiculo): Vehiculo {
    return {
      id: datos.id,
      nombre: datos.nombre.trim(),
      rendimiento_km_l: numeroDeTexto(datos.rendimiento),
      tarifa_hora: numeroDeTexto(datos.tarifa),
      porcentaje_ganancia: numeroDeTexto(datos.ganancia),
      recargo_nocturno_pct: numeroDeTexto(datos.recargo),
      activo: datos.activo,
    }
  }

  async function cargar() {
    if (!hayBackend) return
    cargando = true
    errorLista = ''
    try {
      vehiculos = await listarVehiculos(false)
    } catch (e) {
      errorLista = Array.isArray(e)
        ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
        : String(e)
    } finally {
      cargando = false
    }
  }

  onMount(() => {
    void cargar()
  })

  function nuevo() {
    form = formVacio()
    errores = []
    mensaje = ''
  }

  function editar(vehiculo: Vehiculo) {
    form = {
      id: vehiculo.id,
      nombre: vehiculo.nombre,
      rendimiento: textoDeNumero(vehiculo.rendimiento_km_l),
      tarifa: textoDeNumero(vehiculo.tarifa_hora),
      ganancia: textoDeNumero(vehiculo.porcentaje_ganancia),
      recargo: textoDeNumero(vehiculo.recargo_nocturno_pct),
      activo: vehiculo.activo,
    }
    errores = []
    mensaje = ''
    if ($esMovil) {
      document.getElementById('form-vehiculo')?.scrollIntoView({ behavior: 'smooth' })
    }
  }

  async function guardar() {
    if (guardando) return
    guardando = true
    errores = []
    mensaje = ''
    try {
      await guardarVehiculo(aVehiculo(form))
      mensaje = editando ? 'Vehículo actualizado.' : 'Vehículo creado.'
      form = formVacio()
      await cargar()
    } catch (e) {
      if (Array.isArray(e)) errores = e as ErrorValidacion[]
      else mensaje = String(e)
    } finally {
      guardando = false
    }
  }

  async function alternarActivo(vehiculo: Vehiculo) {
    if (vehiculo.activo) {
      if (!window.confirm(`¿Desactivar «${vehiculo.nombre}»? Dejará de ofrecerse en la calculadora.`)) {
        return
      }
      await desactivarVehiculo(vehiculo.id!)
    } else {
      await guardarVehiculo({ ...vehiculo, activo: true })
    }
    await cargar()
  }

  async function borrar(vehiculo: Vehiculo) {
    if (
      !window.confirm(
        `¿Eliminar «${vehiculo.nombre}»? Los viajes guardados conservan sus valores, pero perderán la referencia al vehículo.`,
      )
    ) {
      return
    }
    await eliminarVehiculo(vehiculo.id!)
    if (form.id === vehiculo.id) nuevo()
    await cargar()
  }
</script>

<div class="vehiculos">
  <section class="tarjeta">
    <header class="encabezado">
      <div>
        <h2>Perfiles de vehículo</h2>
        <p>Rendimiento y tarifas que se precargan al calcular una ruta.</p>
      </div>
      {#if cargando}
        <span class="cargando">Cargando…</span>
      {:else}
        <span class="contador">{vehiculos.length}</span>
      {/if}
    </header>

    {#if !hayBackend}
      <div class="aviso" role="status">
        <strong>Vista previa sin backend.</strong>
        Los perfiles se guardan en SQLite. Abre la app con
        <code>npm run desktop:dev</code>.
      </div>
    {/if}

    {#if errorLista}
      <p class="error" role="alert">{errorLista}</p>
    {/if}

    {#if vehiculos.length === 0 && !cargando}
      <div class="vacio">
        <p><strong>Sin vehículos.</strong> Crea el primero con el formulario.</p>
      </div>
    {:else if vehiculos.length > 0}
      {#if $esMovil}
        <div class="lista-movil">
          {#each vehiculos as vehiculo (vehiculo.id)}
            <article
              class="vehiculo-card"
              class:inactivo={!vehiculo.activo}
              class:seleccionado={form.id === vehiculo.id}
            >
              <header class="vehiculo-card-cabecera">
                <strong>{vehiculo.nombre}</strong>
                <span class="estado" class:activo={vehiculo.activo}>
                  {vehiculo.activo ? 'Activo' : 'Inactivo'}
                </span>
              </header>

              <dl class="vehiculo-card-datos">
                <div><dt>Rendimiento</dt><dd>{numero(vehiculo.rendimiento_km_l, 1)} km/L</dd></div>
                <div><dt>Tarifa</dt><dd>{pesos(vehiculo.tarifa_hora)}/h</dd></div>
                <div><dt>Ganancia</dt><dd>{numero(vehiculo.porcentaje_ganancia, 1)} %</dd></div>
                <div><dt>Nocturno</dt><dd>{numero(vehiculo.recargo_nocturno_pct, 1)} %</dd></div>
              </dl>

              <div class="vehiculo-card-acciones">
                <button class="enlace" type="button" onclick={() => editar(vehiculo)}>
                  Editar
                </button>
                <button class="enlace" type="button" onclick={() => alternarActivo(vehiculo)}>
                  {vehiculo.activo ? 'Desactivar' : 'Activar'}
                </button>
                <button class="enlace peligro" type="button" onclick={() => borrar(vehiculo)}>
                  Eliminar
                </button>
              </div>
            </article>
          {/each}
        </div>
      {:else}
      <div class="tabla-envoltura">
        <table>
          <thead>
            <tr>
              <th>Nombre</th>
              <th class="num">km/L</th>
              <th class="num">Tarifa/h</th>
              <th class="acciones"><span class="sr">Acciones</span></th>
            </tr>
          </thead>
          <tbody>
            {#each vehiculos as vehiculo (vehiculo.id)}
              <tr class:inactivo={!vehiculo.activo} class:seleccionado={form.id === vehiculo.id}>
                <td class="nombre">
                  {vehiculo.nombre}
                  <span class="estado" class:activo={vehiculo.activo}>
                    {vehiculo.activo ? 'Activo' : 'Inactivo'}
                  </span>
                </td>
                <td class="num">{numero(vehiculo.rendimiento_km_l, 1)}</td>
                <td class="num">{pesos(vehiculo.tarifa_hora)}</td>
                <td class="acciones">
                  <button class="enlace" type="button" onclick={() => editar(vehiculo)}>
                    Editar
                  </button>
                  <button class="enlace" type="button" onclick={() => alternarActivo(vehiculo)}>
                    {vehiculo.activo ? 'Desactivar' : 'Activar'}
                  </button>
                  <button class="enlace peligro" type="button" onclick={() => borrar(vehiculo)}>
                    Eliminar
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {/if}
    {/if}
  </section>

  <aside>
    <div class="tarjeta formulario" id="form-vehiculo">
      <header class="encabezado-form">
        <h3>{editando ? 'Editar vehículo' : 'Nuevo vehículo'}</h3>
        {#if editando}
          <button class="secundario" type="button" onclick={nuevo}>Cancelar</button>
        {/if}
      </header>

      <div class="campo-simple">
        <label for="nombre">Nombre</label>
        <input
          id="nombre"
          type="text"
          placeholder="Furgón, camioneta…"
          bind:value={form.nombre}
          aria-invalid={!!errorDe('nombre')}
        />
        {#if errorDe('nombre')}<p class="error">{errorDe('nombre')}</p>{/if}
      </div>

      <CampoNumero
        id="rendimiento"
        etiqueta="Rendimiento"
        sufijo="km/L"
        bind:valor={form.rendimiento}
        ayuda="Mayor que 0"
        error={errorDe('rendimiento_km_l')}
      />
      <CampoNumero
        id="tarifa"
        etiqueta="Tarifa por hora"
        sufijo="$/h"
        bind:valor={form.tarifa}
        error={errorDe('tarifa_hora')}
      />
      <div class="fila-doble">
        <CampoNumero
          id="ganancia"
          etiqueta="Ganancia"
          sufijo="%"
          bind:valor={form.ganancia}
          error={errorDe('porcentaje_ganancia')}
        />
        <CampoNumero
          id="recargo"
          etiqueta="Recargo nocturno"
          sufijo="%"
          bind:valor={form.recargo}
          error={errorDe('recargo_nocturno_pct')}
        />
      </div>

      <label class="interruptor">
        <input type="checkbox" bind:checked={form.activo} />
        <span>Disponible en la calculadora</span>
      </label>

      {#if errores.some((error) => error.campo === 'general')}
        <p class="error" role="alert">
          {errores.find((error) => error.campo === 'general')?.mensaje}
        </p>
      {/if}
      {#if mensaje}
        <p class="exito" role="status">{mensaje}</p>
      {/if}

      <button class="primario" type="button" onclick={guardar} disabled={!hayBackend || guardando}>
        {guardando ? 'Guardando…' : editando ? 'Guardar cambios' : 'Crear vehículo'}
      </button>
    </div>
  </aside>
</div>

<style>
  .vehiculos {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 1.1rem;
    align-items: start;
  }

  @media (max-width: 1000px) {
    .vehiculos {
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

  .contador,
  .cargando {
    font-size: 0.8rem;
    font-weight: 650;
    color: var(--acento);
    background: var(--acento-suave);
    border-radius: 99px;
    padding: 0.2rem 0.7rem;
    white-space: nowrap;
  }

  .cargando {
    color: var(--texto-suave);
    background: #eef1f4;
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

  .vacio {
    border: 1px dashed #dde4ea;
    border-radius: 10px;
    padding: 2rem 1rem;
    text-align: center;
    color: var(--texto-suave);
    font-size: 0.94rem;
  }

  .lista-movil {
    display: grid;
    gap: 0.7rem;
  }

  .vehiculo-card {
    display: grid;
    gap: 0.6rem;
    background: #fff;
    border: 1px solid var(--borde);
    border-radius: 12px;
    padding: 0.85rem 0.9rem;
  }

  .vehiculo-card.seleccionado {
    border-color: #b8d0ea;
    background: #fbfcfe;
  }

  .vehiculo-card.inactivo {
    color: #7c8a97;
  }

  .vehiculo-card-cabecera {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
  }

  .vehiculo-card-cabecera strong {
    font-size: 0.98rem;
    overflow-wrap: anywhere;
  }

  .vehiculo-card-datos {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.5rem 0.7rem;
    margin: 0;
  }

  .vehiculo-card-datos div {
    display: grid;
    gap: 0.05rem;
  }

  .vehiculo-card-datos dt {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--texto-suave);
    font-weight: 600;
  }

  .vehiculo-card-datos dd {
    margin: 0;
    font-size: 0.92rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .vehiculo-card-acciones {
    display: flex;
    gap: 1rem;
    border-top: 1px solid #f2f5f7;
    padding-top: 0.5rem;
  }

  .vehiculo-card-acciones .enlace {
    min-height: 34px;
    padding: 0.3rem 0;
  }

  .tabla-envoltura {
    overflow-x: auto;
    border: 1px solid #eef1f4;
    border-radius: 10px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }

  thead th {
    text-align: left;
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--texto-suave);
    font-weight: 650;
    padding: 0.6rem 0.75rem;
    background: #f8fafb;
    border-bottom: 1px solid #eef1f4;
    white-space: nowrap;
  }

  tbody td {
    padding: 0.6rem 0.75rem;
    border-bottom: 1px solid #f2f5f7;
    vertical-align: middle;
  }

  tbody tr:last-child td {
    border-bottom: 0;
  }

  tr.seleccionado {
    background: #f5f8fc;
  }

  tr.inactivo td {
    color: #7c8a97;
  }

  .nombre {
    font-weight: 550;
    min-width: 150px;
  }

  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .estado {
    margin-left: 0.45rem;
    font-size: 0.75rem;
    font-weight: 650;
    border-radius: 99px;
    padding: 0.12rem 0.55rem;
    background: #eef1f4;
    color: var(--texto-suave);
    white-space: nowrap;
  }

  .estado.activo {
    background: var(--acento-suave);
    color: var(--acento);
  }

  .acciones {
    text-align: right;
    white-space: nowrap;
  }

  .enlace {
    border: 0;
    background: none;
    color: var(--acento);
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.15rem 0.3rem;
  }

  .enlace:hover {
    text-decoration: underline;
  }

  .enlace.peligro {
    color: #b42318;
  }

  .formulario {
    display: grid;
    gap: 0.7rem;
    position: sticky;
    top: 0;
    min-width: 0;
  }

  @media (max-width: 1000px) {
    .formulario {
      position: static;
    }
  }

  .encabezado-form {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .encabezado-form h3 {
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

  .campo-simple input {
    width: 100%;
    min-width: 0;
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
    font: inherit;
    color: var(--texto);
    background: #fff;
    outline: none;
  }

  .campo-simple input:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .campo-simple input[aria-invalid='true'] {
    border-color: #d92d20;
  }

  .fila-doble {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.6rem;
  }

  .interruptor {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.88rem;
    font-weight: 550;
    padding: 0.45rem 0.1rem;
    cursor: pointer;
    user-select: none;
  }

  .interruptor input {
    width: 16px;
    height: 16px;
    accent-color: var(--acento);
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

  .primario {
    border: 0;
    border-radius: 8px;
    padding: 0.6rem 0.9rem;
    background: var(--acento);
    color: #fff;
    font-weight: 650;
    font-size: 0.92rem;
    cursor: pointer;
  }

  .primario:hover:not(:disabled) {
    background: #0f3a63;
  }

  .primario:disabled {
    background: #b3bec9;
    cursor: not-allowed;
  }

  .error {
    margin: 0;
    font-size: 0.8rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .exito {
    margin: 0;
    font-size: 0.86rem;
    color: var(--acento);
    background: var(--acento-suave);
    border: 1px solid #b8d0ea;
    border-radius: 8px;
    padding: 0.45rem 0.6rem;
    font-weight: 550;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
