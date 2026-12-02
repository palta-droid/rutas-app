<script lang="ts">
  import DetalleViaje from './DetalleViaje.svelte'
  import { esMovil } from './dispositivo'
  import { pesos, numero } from './formato'
  import {
    contarViajes,
    eliminarViaje,
    enTauri,
    listarViajes,
    type FiltroViajes,
    type Viaje,
  } from './ipc'

  const TAMANO = 15
  const hayBackend = enTauri()

  let desde = $state('')
  let hasta = $state('')
  let texto = $state('')
  let pagina = $state(0)

  let viajes = $state<Viaje[]>([])
  let total = $state(0)
  let cargando = $state(false)
  let error = $state('')
  let abierto = $state<number | null>(null)
  let eliminando = $state<number | null>(null)

  // Descarta respuestas viejas si el usuario cambia filtros rápido.
  let peticion = 0

  function filtroActual(): FiltroViajes {
    return {
      desde: desde || null,
      hasta: hasta || null,
      texto: texto.trim() || null,
      limite: TAMANO,
      desplazamiento: pagina * TAMANO,
    }
  }

  async function cargar() {
    if (!hayBackend) return

    const turno = ++peticion
    const filtro = filtroActual()
    cargando = true
    error = ''
    try {
      const [lista, cuenta] = await Promise.all([
        listarViajes(filtro),
        contarViajes({ ...filtro, limite: null, desplazamiento: null }),
      ])
      if (turno !== peticion) return
      viajes = lista
      total = cuenta
    } catch (e) {
      if (turno !== peticion) return
      error = Array.isArray(e)
        ? (e as { mensaje: string }[]).map((x) => x.mensaje).join('; ')
        : String(e)
    } finally {
      if (turno === peticion) cargando = false
    }
  }

  function reiniciarPagina() {
    pagina = 0
  }

  function limpiarFiltros() {
    desde = ''
    hasta = ''
    texto = ''
    pagina = 0
  }

  const paginas = $derived(Math.max(1, Math.ceil(total / TAMANO)))

  async function borrar(viaje: Viaje) {
    if (viaje.id === null) return
    const tramo = viaje.origen || viaje.destino || 'sin trayecto'
    if (!window.confirm(`¿Eliminar el viaje del ${viaje.fecha} (${tramo})? No se puede deshacer.`)) {
      return
    }

    eliminando = viaje.id
    try {
      await eliminarViaje(viaje.id)
      if (abierto === viaje.id) abierto = null
      if (viajes.length === 1 && pagina > 0) {
        pagina -= 1 // el efecto recarga la página anterior
      } else {
        await cargar()
      }
    } catch (e) {
      error = Array.isArray(e)
        ? (e as { mensaje: string }[]).map((x) => x.mensaje).join('; ')
        : String(e)
    } finally {
      eliminando = null
    }
  }

  function alternarDetalle(viaje: Viaje) {
    abierto = abierto === viaje.id ? null : viaje.id
  }

  $effect(() => {
    // Leer los filtros dentro del efecto es lo que registra las dependencias.
    filtroActual()
    if (!hayBackend) return

    const temporizador = setTimeout(() => {
      void cargar()
    }, 180)
    return () => clearTimeout(temporizador)
  })

  const desdeMostrado = $derived(total === 0 ? 0 : pagina * TAMANO + 1)
  const hastaMostrado = $derived(Math.min((pagina + 1) * TAMANO, total))
</script>

<section class="tarjeta">
  <header class="encabezado">
    <div>
      <h2>Historial de viajes</h2>
      <p>Cada fila es el snapshot exacto de lo que se cobró ese día.</p>
    </div>
    {#if cargando}
      <span class="cargando">Cargando…</span>
    {:else if hayBackend}
      <span class="contador">{total} {total === 1 ? 'viaje' : 'viajes'}</span>
    {/if}
  </header>

  {#if !hayBackend}
    <div class="aviso" role="status">
      <strong>Vista previa sin backend.</strong>
      El historial vive en SQLite. Abre la app con <code>npm run desktop:dev</code>
      para consultarlo.
    </div>
  {/if}

  <div class="filtros">
    <div class="campo">
      <label for="filtro-desde">Desde</label>
      <input
        id="filtro-desde"
        type="date"
        bind:value={desde}
        onchange={reiniciarPagina}
      />
    </div>
    <div class="campo">
      <label for="filtro-hasta">Hasta</label>
      <input
        id="filtro-hasta"
        type="date"
        bind:value={hasta}
        onchange={reiniciarPagina}
      />
    </div>
    <div class="campo crece">
      <label for="filtro-texto">Origen o destino</label>
      <input
        id="filtro-texto"
        type="search"
        placeholder="Buscar…"
        bind:value={texto}
        oninput={reiniciarPagina}
      />
    </div>
    <button class="secundario" type="button" onclick={limpiarFiltros}>Limpiar</button>
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  {#if hayBackend && !cargando && viajes.length === 0}
    <div class="vacio">
      {#if desde || hasta || texto}
        <p><strong>Sin resultados.</strong> Ajusta los filtros o limpia la búsqueda.</p>
      {:else}
        <p><strong>Aún no hay viajes.</strong> Calcula una ruta y guárdala desde la calculadora.</p>
      {/if}
    </div>
  {/if}

  {#if viajes.length > 0}
    {#if $esMovil}
      <div class="lista-movil">
        {#each viajes as viaje (viaje.id)}
          <article class="viaje-card" class:seleccionado={abierto === viaje.id}>
            <header class="viaje-card-cabecera">
              <div class="viaje-card-titulo">
                <strong>{viaje.origen || '—'} → {viaje.destino || '—'}</strong>
                <span class="viaje-card-fecha">{viaje.fecha}</span>
              </div>
              <strong class="viaje-card-monto">{pesos(viaje.precio_final)}</strong>
            </header>

            <dl class="viaje-card-datos">
              <div><dt>Km</dt><dd>{numero(viaje.distancia_km, 0)}</dd></div>
              <div><dt>Costo</dt><dd>{pesos(viaje.costo_total)}</dd></div>
              <div><dt>Ganancia</dt><dd>{pesos(viaje.ganancia)}</dd></div>
            </dl>

            {#if viaje.notas}<p class="viaje-card-notas">{viaje.notas}</p>{/if}

            <div class="viaje-card-acciones">
              <button class="enlace" type="button" onclick={() => alternarDetalle(viaje)}>
                {abierto === viaje.id ? 'Ocultar detalle' : 'Ver detalle'}
              </button>
              <button
                class="enlace peligro"
                type="button"
                disabled={eliminando === viaje.id}
                onclick={() => borrar(viaje)}
              >
                {eliminando === viaje.id ? 'Borrando…' : 'Eliminar'}
              </button>
            </div>

            {#if abierto === viaje.id}
              <div class="viaje-card-detalle">
                <DetalleViaje {viaje} />
              </div>
            {/if}
          </article>
        {/each}
      </div>
    {:else}
    <div class="tabla-envoltura">
      <table>
        <thead>
          <tr>
            <th>Fecha</th>
            <th>Trayecto</th>
            <th class="num">Km</th>
            <th class="num">Costo</th>
            <th class="num">Precio final</th>
            <th class="acciones"><span class="sr">Acciones</span></th>
          </tr>
        </thead>
        <tbody>
          {#each viajes as viaje (viaje.id)}
            <tr class:seleccionada={abierto === viaje.id}>
              <td class="fecha">{viaje.fecha}</td>
              <td>
                <span class="trayecto">
                  {viaje.origen || '—'}
                  <span class="flecha">→</span>
                  {viaje.destino || '—'}
                </span>
                {#if viaje.notas}<span class="notas">{viaje.notas}</span>{/if}
              </td>
              <td class="num">{numero(viaje.distancia_km, 0)}</td>
              <td class="num">{pesos(viaje.costo_total)}</td>
              <td class="num destacado">{pesos(viaje.precio_final)}</td>
              <td class="acciones">
                <button class="enlace" type="button" onclick={() => alternarDetalle(viaje)}>
                  {abierto === viaje.id ? 'Ocultar' : 'Detalle'}
                </button>
                <button
                  class="enlace peligro"
                  type="button"
                  disabled={eliminando === viaje.id}
                  onclick={() => borrar(viaje)}
                >
                  {eliminando === viaje.id ? 'Borrando…' : 'Eliminar'}
                </button>
              </td>
            </tr>

            {#if abierto === viaje.id}
              <tr class="detalle">
                <td colspan="6">
                  <DetalleViaje {viaje} />
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    </div>
    {/if}

    <footer class="paginacion">
      <span class="rango">
        {#if total > 0}
          {desdeMostrado}–{hastaMostrado} de {total}
        {:else}
          0 viajes
        {/if}
      </span>
      <div class="botones">
        <button
          class="secundario"
          type="button"
          disabled={pagina === 0}
          onclick={() => (pagina -= 1)}
        >
          ← Anterior
        </button>
        <span class="pagina">{pagina + 1} / {paginas}</span>
        <button
          class="secundario"
          type="button"
          disabled={pagina + 1 >= paginas}
          onclick={() => (pagina += 1)}
        >
          Siguiente →
        </button>
      </div>
    </footer>
  {/if}
</section>

<style>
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

  .filtros {
    display: grid;
    grid-template-columns: 150px 150px minmax(0, 1fr) auto;
    gap: 0.7rem;
    align-items: end;
    margin-bottom: 1.1rem;
  }

  @media (max-width: 900px) {
    .filtros {
      grid-template-columns: 1fr 1fr;
    }
  }

  @media (max-width: 560px) {
    .filtros {
      grid-template-columns: 1fr;
    }

    .filtros .secundario {
      width: 100%;
    }

    .paginacion {
      flex-direction: column;
      align-items: stretch;
    }

    .botones {
      justify-content: space-between;
    }
  }

  .campo {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .campo.crece {
    min-width: 0;
  }

  .campo label {
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .campo input {
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
    font: inherit;
    color: var(--texto);
    background: #fff;
    outline: none;
    min-width: 0;
  }

  .campo input:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .secundario {
    border: 1px solid var(--borde);
    background: #fff;
    color: var(--texto);
    border-radius: 8px;
    padding: 0.5rem 0.8rem;
    font-size: 0.86rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }

  .secundario:hover:not(:disabled) {
    border-color: #c6d0d9;
    background: #f8fafb;
  }

  .secundario:disabled {
    color: #b3bfc9;
    cursor: not-allowed;
  }

  .error {
    margin: 0 0 1rem;
    font-size: 0.88rem;
    color: var(--peligro);
    font-weight: 550;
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

  .viaje-card {
    display: grid;
    gap: 0.55rem;
    background: #fff;
    border: 1px solid var(--borde);
    border-radius: 12px;
    padding: 0.85rem 0.9rem;
  }

  .viaje-card.seleccionado {
    border-color: #b8d0ea;
    background: #fbfcfe;
  }

  .viaje-card-cabecera {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .viaje-card-titulo {
    display: grid;
    gap: 0.1rem;
    min-width: 0;
  }

  .viaje-card-titulo strong {
    font-size: 0.96rem;
    overflow-wrap: anywhere;
  }

  .viaje-card-fecha {
    font-size: 0.8rem;
    color: var(--texto-suave);
    font-variant-numeric: tabular-nums;
  }

  .viaje-card-monto {
    font-size: 1.06rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .viaje-card-datos {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.4rem;
    margin: 0;
  }

  .viaje-card-datos div {
    display: grid;
    gap: 0.05rem;
  }

  .viaje-card-datos dt {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--texto-suave);
    font-weight: 600;
  }

  .viaje-card-datos dd {
    margin: 0;
    font-size: 0.92rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .viaje-card-notas {
    margin: 0;
    font-size: 0.82rem;
    color: var(--texto-suave);
  }

  .viaje-card-acciones {
    display: flex;
    gap: 1rem;
    border-top: 1px solid #f2f5f7;
    padding-top: 0.5rem;
  }

  .viaje-card-acciones .enlace {
    padding: 0.3rem 0;
    min-height: 34px;
  }

  .viaje-card-detalle {
    border-top: 1px solid #f2f5f7;
    padding-top: 0.7rem;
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

  tr.seleccionada {
    background: #f5f8fc;
  }

  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  td.destacado {
    font-weight: 700;
  }

  .fecha {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .trayecto {
    display: block;
    font-weight: 550;
  }

  .flecha {
    color: #a9b6c1;
    margin: 0 0.15rem;
  }

  .notas {
    display: block;
    font-size: 0.74rem;
    color: #7c8a97;
    margin-top: 0.1rem;
    max-width: 34ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .acciones {
    text-align: right;
    white-space: nowrap;
  }

  .enlace {
    border: 0;
    background: none;
    color: var(--acento);
    font-size: 0.84rem;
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

  .enlace:disabled {
    color: #b3bfc9;
    cursor: not-allowed;
    text-decoration: none;
  }

  tr.detalle td {
    background: #fbfcfd;
    padding: 0.9rem 1rem 1.1rem;
  }

  .paginacion {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-top: 0.9rem;
  }

  .rango {
    font-size: 0.84rem;
    color: var(--texto-suave);
  }

  .botones {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .pagina {
    font-size: 0.84rem;
    color: var(--texto-suave);
    font-variant-numeric: tabular-nums;
    min-width: 3.5rem;
    text-align: center;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  @media (max-width: 560px) {
    .filtros {
      grid-template-columns: 1fr;
    }

    .filtros .secundario {
      width: 100%;
    }

    .paginacion {
      flex-direction: column;
      align-items: stretch;
    }

    .botones {
      justify-content: space-between;
    }
  }
</style>
