<script lang="ts">
  import { onMount } from 'svelte'
  import { listen, type UnlistenFn } from '@tauri-apps/api/event'
  import { pesos, numero } from './formato'
  import {
    enTauri,
    estadoBd as obtenerEstadoBd,
    listarViajes,
    obtenerConfiguracion,
    reporte as obtenerReporte,
    type ErrorValidacion,
    type EstadoBd,
    type Reporte,
    type Viaje,
  } from './ipc'

  type Destino = 'calculadora' | 'historial' | 'vehiculos' | 'reportes' | 'configuracion'

  let { navegar }: { navegar: (destino: Destino) => void } = $props()

  const hayBackend = enTauri()
  const ahora = new Date()

  let plataforma = $state<EstadoBd | null>(null)
  let historico = $state<Reporte | null>(null)
  let mes = $state<Reporte | null>(null)
  let recientes = $state<Viaje[]>([])
  let cargando = $state(true)
  let error = $state('')
  // Precio del combustible por defecto; `null` = todavía no cargado.
  let precioCombustible = $state<number | null>(null)

  function dosDigitos(valor: number): string {
    return String(valor).padStart(2, '0')
  }

  function iso(anio: number, dia: number, mes: number): string {
    return `${anio}-${dosDigitos(mes)}-${dosDigitos(dia)}`
  }

  const inicioMes = iso(ahora.getFullYear(), 1, ahora.getMonth() + 1)
  const finMes = iso(
    ahora.getFullYear(),
    new Date(ahora.getFullYear(), ahora.getMonth() + 1, 0).getDate(),
    ahora.getMonth() + 1,
  )
  const mesCrudo = new Intl.DateTimeFormat('es-CL', {
    month: 'long',
    year: 'numeric',
  }).format(ahora)
  const etiquetaMes = mesCrudo.charAt(0).toUpperCase() + mesCrudo.slice(1)

  function mensajeDe(e: unknown): string {
    return Array.isArray(e)
      ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
      : String(e)
  }

  async function cargar(silencioso = false) {
    if (!hayBackend) {
      cargando = false
      return
    }

    if (!silencioso) cargando = true
    try {
      const [estado, totalHistorico, totalMes, ultimos, config] =
        await Promise.all([
          obtenerEstadoBd(),
          obtenerReporte(null, null),
          obtenerReporte(inicioMes, finMes),
          listarViajes({
            desde: null,
            hasta: null,
            texto: null,
            limite: 3,
            desplazamiento: 0,
          }),
          obtenerConfiguracion(),
        ])
      plataforma = estado
      historico = totalHistorico
      mes = totalMes
      recientes = ultimos
      precioCombustible = config.precio_combustible_l
      error = ''
    } catch (e) {
      error = mensajeDe(e)
    } finally {
      if (!silencioso) cargando = false
    }
  }

  onMount(() => {
    void cargar()

    // Al volver del segundo plano puede haber cambiado el mes o los datos.
    let quitar: UnlistenFn | undefined
    if (hayBackend) {
      void listen('tauri://resumed', () => {
        void cargar(true)
      })
        .then((unlisten) => {
          quitar = unlisten
        })
        .catch(() => {
          // En escritorio no se emite; no es un error.
        })
    }

    return () => {
      void quitar?.()
    }
  })

  const sinViajes = $derived(historico !== null && historico.total.viajes === 0)

  const faltaPrecio = $derived(
    hayBackend && precioCombustible !== null && precioCombustible <= 0,
  )
</script>

{#if !hayBackend}
  <div class="aviso" role="status">
    <strong>Vista previa sin backend.</strong>
    Las estadísticas se calculan en Rust. Abre la app con
    <code>npm run desktop:dev</code>.
  </div>
{/if}

{#if faltaPrecio}
  <div class="aviso-precio" role="alert">
    <div>
      <strong>Define el precio del combustible.</strong>
      <p>Sin este valor no se puede calcular el costo de tus rutas. Configúralo para empezar.</p>
    </div>
    <button type="button" onclick={() => navegar('configuracion')}>Configurar</button>
  </div>
{/if}

<div class="panel">
  <section class="acciones" aria-label="Accesos rápidos">
    <button class="accion principal" type="button" onclick={() => navegar('calculadora')}>
      <span class="accion-icono">＋</span>
      <span class="accion-texto">
        <strong>Nueva ruta</strong>
        <small>Calcular y guardar un viaje</small>
      </span>
    </button>

    <button class="accion" type="button" onclick={() => navegar('historial')}>
      <span class="accion-icono">▥</span>
      <span class="accion-texto">
        <strong>Historial</strong>
        <small>Revisar viajes guardados</small>
      </span>
    </button>

    <button class="accion" type="button" onclick={() => navegar('reportes')}>
      <span class="accion-icono">◔</span>
      <span class="accion-texto">
        <strong>Reportes</strong>
        <small>Totales del período y exportar</small>
      </span>
    </button>

    <button class="accion" type="button" onclick={() => navegar('vehiculos')}>
      <span class="accion-icono">▦</span>
      <span class="accion-texto">
        <strong>Vehículos</strong>
        <small>Perfiles y rendimiento</small>
      </span>
    </button>

    <button class="accion" type="button" onclick={() => navegar('configuracion')}>
      <span class="accion-icono">⚙</span>
      <span class="accion-texto">
        <strong>Configuración</strong>
        <small>Precios y porcentajes por defecto</small>
      </span>
    </button>
  </section>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <section class="bloque">
    <header class="bloque-cabecera">
      <h2>Este mes</h2>
      <span class="periodo">{etiquetaMes}</span>
    </header>

    <div class="metricas">
      <div class="metrica destacada">
        <span class="etiqueta">Facturado</span>
        <strong>{cargando ? '—' : pesos(mes?.total.facturado)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Ganancia</span>
        <strong>{cargando ? '—' : pesos(mes?.total.ganancia)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Viajes</span>
        <strong>{cargando ? '—' : (mes?.total.viajes ?? 0)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Kilómetros</span>
        <strong>
          {cargando ? '—' : `${numero(mes?.total.distancia_km ?? 0, 1)} km`}
        </strong>
      </div>
    </div>
  </section>

  <section class="bloque">
    <header class="bloque-cabecera">
      <h2>Histórico</h2>
      <span class="periodo">Todo el tiempo</span>
    </header>

    <div class="metricas">
      <div class="metrica">
        <span class="etiqueta">Facturado total</span>
        <strong>{cargando ? '—' : pesos(historico?.total.facturado)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Ganancia total</span>
        <strong>{cargando ? '—' : pesos(historico?.total.ganancia)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Viajes</span>
        <strong>{cargando ? '—' : (historico?.total.viajes ?? 0)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Vehículos activos</span>
        <strong>{cargando ? '—' : (plataforma?.vehiculos_activos ?? 0)}</strong>
      </div>
    </div>
  </section>

  <section class="bloque">
    <header class="bloque-cabecera">
      <h2>Últimos viajes</h2>
      <button class="enlace" type="button" onclick={() => navegar('historial')}>
        Ver todos →
      </button>
    </header>

    {#if cargando}
      <p class="vacio">Cargando…</p>
    {:else if recientes.length === 0}
      <div class="vacio cta">
        {#if sinViajes}
          <p><strong>Aún no hay viajes.</strong> Calcula tu primera ruta y guárdala.</p>
          <button class="primario" type="button" onclick={() => navegar('calculadora')}>
            Crear la primera ruta
          </button>
        {:else}
          <p>No se pudieron cargar los últimos viajes.</p>
        {/if}
      </div>
    {:else}
      <ul class="recientes">
        {#each recientes as viaje (viaje.id)}
          <li>
            <span class="fecha">{viaje.fecha}</span>
            <span class="trayecto">
              {viaje.origen || '—'} <span class="flecha">→</span> {viaje.destino || '—'}
            </span>
            <span class="km">{numero(viaje.distancia_km, 0)} km</span>
            <span class="monto">{pesos(viaje.precio_final)}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</div>

<style>
  .panel {
    display: grid;
    gap: 1.25rem;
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

  .aviso-precio {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    background: #fff8eb;
    border: 1px solid #f5d9a8;
    color: #7a4b06;
    border-radius: 8px;
    padding: 0.9rem 1rem;
    margin-bottom: 1.1rem;
    line-height: 1.45;
  }

  .aviso-precio strong {
    font-size: 0.92rem;
  }

  .aviso-precio p {
    margin: 0.15rem 0 0;
    font-size: 0.84rem;
    color: #8a5a12;
  }

  .aviso-precio button {
    border: 0;
    border-radius: 8px;
    padding: 0.55rem 0.9rem;
    background: #7a4b06;
    color: #fff;
    font-weight: 650;
    font-size: 0.88rem;
    cursor: pointer;
    white-space: nowrap;
    flex: 0 0 auto;
  }

  .aviso-precio button:hover {
    background: #5f3a05;
  }

  @media (max-width: 560px) {
    .aviso-precio {
      flex-direction: column;
      align-items: stretch;
    }

    .aviso-precio button {
      align-self: flex-start;
    }
  }

  .error {
    margin: 0;
    font-size: 0.86rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .acciones {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.75rem;
  }

  .accion.principal {
    grid-column: span 2;
  }

  @media (max-width: 560px) {
    .acciones {
      grid-template-columns: 1fr;
    }

    .accion.principal {
      grid-column: auto;
    }
  }

  .accion {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    text-align: left;
    background: var(--bg-elevada);
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    box-shadow: var(--sombra);
    padding: 0.85rem 0.95rem;
    cursor: pointer;
    color: var(--texto);
    transition: border-color 120ms ease, transform 120ms ease;
  }

  .accion:hover {
    border-color: #c3d0d8;
    transform: translateY(-1px);
  }

  .accion.principal {
    background: var(--acento);
    border-color: var(--acento);
    color: #fff;
  }

  .accion.principal:hover {
    background: #0f3a63;
    border-color: #0f3a63;
  }

  .accion-icono {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: rgb(15 118 110 / 10%);
    color: var(--acento);
    font-size: 1.05rem;
    flex: 0 0 auto;
  }

  .accion.principal .accion-icono {
    background: rgb(255 255 255 / 18%);
    color: #fff;
  }

  .accion-texto {
    display: grid;
    gap: 0.05rem;
    min-width: 0;
  }

  .accion-texto strong {
    font-size: 0.94rem;
    font-weight: 650;
  }

  .accion-texto small {
    font-size: 0.8rem;
    color: var(--texto-suave);
    line-height: 1.35;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .accion.principal .accion-texto small {
    color: rgb(255 255 255 / 78%);
  }

  .bloque {
    background: var(--bg-elevada);
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    box-shadow: var(--sombra);
    padding: 1.15rem 1.3rem;
  }

  .bloque-cabecera {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 0.85rem;
  }

  .bloque-cabecera h2 {
    font-size: 0.98rem;
  }

  .periodo {
    font-size: 0.8rem;
    color: var(--texto-suave);
  }

  .metricas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 0.7rem;
  }

  .metrica {
    display: grid;
    gap: 0.2rem;
    background: #fbfcfd;
    border: 1px solid #eef1f4;
    border-radius: 10px;
    padding: 0.75rem 0.85rem;
  }

  .metrica.destacada {
    background: var(--acento-suave);
    border-color: #c3d7ec;
  }

  .etiqueta {
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--texto-suave);
    font-weight: 650;
  }

  .metrica strong {
    font-size: 1.42rem;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .metrica.destacada strong {
    color: var(--acento);
  }

  .enlace {
    border: 0;
    background: none;
    color: var(--acento);
    font-size: 0.86rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }

  .enlace:hover {
    text-decoration: underline;
  }

  .vacio {
    border: 1px dashed #dde4ea;
    border-radius: 10px;
    padding: 1.5rem 1rem;
    text-align: center;
    color: var(--texto-suave);
    font-size: 0.9rem;
    margin: 0;
  }

  .vacio.cta {
    display: grid;
    gap: 0.7rem;
    justify-items: center;
  }

  .primario {
    border: 0;
    border-radius: 8px;
    padding: 0.55rem 0.9rem;
    background: var(--acento);
    color: #fff;
    font-weight: 650;
    font-size: 0.88rem;
    cursor: pointer;
  }

  .primario:hover {
    background: #0f3a63;
  }

  .recientes {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
  }

  .recientes li {
    display: grid;
    grid-template-columns: 105px minmax(0, 1fr) 90px 110px;
    gap: 0.75rem;
    align-items: center;
    padding: 0.6rem 0.25rem;
    border-bottom: 1px solid #f2f5f7;
    font-size: 0.9rem;
  }

  .recientes li:last-child {
    border-bottom: 0;
  }

  .fecha {
    color: var(--texto-suave);
    font-variant-numeric: tabular-nums;
  }

  .trayecto {
    font-weight: 550;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .flecha {
    color: #a9b6c1;
  }

  .km {
    color: var(--texto-suave);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .monto {
    text-align: right;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 560px) {
    .bloque {
      padding: 1rem 0.95rem;
    }

    .recientes li {
      grid-template-columns: minmax(0, 1fr) auto;
      row-gap: 0.1rem;
    }

    .fecha {
      grid-column: 1;
      grid-row: 1;
      font-size: 0.8rem;
    }

    .trayecto {
      grid-column: 1;
      grid-row: 2;
      white-space: normal;
      overflow-wrap: anywhere;
    }

    .km {
      display: none;
    }

    .monto {
      grid-column: 2;
      grid-row: 1 / span 2;
      align-self: center;
    }
  }
</style>
