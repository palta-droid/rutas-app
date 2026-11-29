<script lang="ts">
  import { menuMovilAbierto } from './menuMovil'
  import type { EstadoApp, Vista } from './vistas'

  let {
    vista,
    navegar,
    estado,
    version,
  }: {
    vista: Vista
    navegar: (destino: Vista) => void
    estado: EstadoApp
    version: string
  } = $props()

  const tabs = [
    { id: 'panel', nombre: 'Inicio', icono: '◧' },
    { id: 'calculadora', nombre: 'Calcular', icono: '▤' },
    { id: 'historial', nombre: 'Historial', icono: '▥' },
    { id: 'mas', nombre: 'Más', icono: '⋯' },
  ] as const

  const mas: { id: Vista; nombre: string; detalle: string; icono: string }[] = [
    {
      id: 'vehiculos',
      nombre: 'Vehículos',
      detalle: 'Perfiles, rendimiento y tarifas',
      icono: '▦',
    },
    {
      id: 'reportes',
      nombre: 'Reportes',
      detalle: 'Totales por período y exportar',
      icono: '◔',
    },
    {
      id: 'configuracion',
      nombre: 'Configuración',
      detalle: 'Precios y porcentajes por defecto',
      icono: '⚙',
    },
  ]

  const enMas = $derived(
    vista === 'vehiculos' || vista === 'reportes' || vista === 'configuracion',
  )

  function ir(destino: Vista) {
    menuMovilAbierto.set(false)
    navegar(destino)
  }

  function alternar(vistaTab: (typeof tabs)[number]['id']) {
    if (vistaTab === 'mas') {
      menuMovilAbierto.update((abierto) => !abierto)
      return
    }
    menuMovilAbierto.set(false)
    navegar(vistaTab)
  }

  function activo(vistaTab: (typeof tabs)[number]['id']): boolean {
    if (vistaTab === 'mas') return enMas
    return vista === vistaTab
  }
</script>

<svelte:window
  onkeydown={(evento) => {
    if (evento.key === 'Escape') menuMovilAbierto.set(false)
  }}
/>

{#if $menuMovilAbierto}
  <button
    class="fondo"
    type="button"
    aria-label="Cerrar menú"
    onclick={() => menuMovilAbierto.set(false)}
  ></button>

  <div class="hoja" role="dialog" aria-modal="true" aria-label="Más secciones">
    <header class="hoja-cabecera">
      <strong>Más</strong>
      <button class="cerrar" type="button" onclick={() => menuMovilAbierto.set(false)}>Cerrar</button>
    </header>

    <div class="hoja-opciones">
      {#each mas as opcion (opcion.id)}
        <button class="opcion" type="button" onclick={() => ir(opcion.id)}>
          <span class="opcion-icono">{opcion.icono}</span>
          <span class="opcion-texto">
            <strong>{opcion.nombre}</strong>
            <small>{opcion.detalle}</small>
          </span>
          <span class="chevron">›</span>
        </button>
      {/each}
    </div>

    <footer class="hoja-pie">
      <span class="punto" class:ok={estado === 'ok'} class:aviso={estado === 'navegador'} class:mal={estado === 'error'}></span>
      {#if estado === 'ok'}
        Backend conectado
      {:else if estado === 'navegador'}
        Modo navegador
      {:else if estado === 'error'}
        Sin conexión
      {:else}
        Conectando…
      {/if}
      <span class="version">v{version}</span>
    </footer>
  </div>
{/if}

<nav class="barra" aria-label="Navegación principal">
  {#each tabs as tab (tab.id)}
    <button
      class="tab"
      class:activo={activo(tab.id)}
      type="button"
      onclick={() => alternar(tab.id)}
    >
      <span class="tab-icono">{tab.icono}</span>
      <span class="tab-texto">{tab.nombre}</span>
    </button>
  {/each}
</nav>

<style>
  .barra {
    display: none;
  }

  .fondo {
    position: fixed;
    inset: 0;
    z-index: 40;
    border: 0;
    background: rgb(10 20 27 / 45%);
  }

  .hoja {
    position: fixed;
    left: 0;
    right: 0;
    bottom: calc(64px + env(safe-area-inset-bottom));
    z-index: 41;
    background: var(--bg-elevada);
    border-radius: 16px 16px 0 0;
    padding: 1rem 1rem 0.9rem;
    box-shadow: 0 -8px 30px rgb(16 24 40 / 18%);
  }

  .hoja-cabecera {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.7rem;
  }

  .hoja-cabecera strong {
    font-size: 1rem;
  }

  .cerrar {
    border: 0;
    background: none;
    color: var(--acento);
    font-size: 0.88rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.35rem 0.4rem;
  }

  .hoja-opciones {
    display: grid;
    gap: 0.35rem;
  }

  .opcion {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    width: 100%;
    text-align: left;
    border: 1px solid var(--borde);
    background: #fff;
    border-radius: 10px;
    padding: 0.7rem 0.8rem;
    cursor: pointer;
    color: var(--texto);
  }

  .opcion:active {
    background: #f5fbf9;
  }

  .opcion-icono {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 9px;
    background: var(--acento-suave);
    color: var(--acento);
    flex: 0 0 auto;
  }

  .opcion-texto {
    display: grid;
    gap: 0.05rem;
    min-width: 0;
  }

  .opcion-texto strong {
    font-size: 0.94rem;
  }

  .opcion-texto small {
    font-size: 0.8rem;
    color: var(--texto-suave);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chevron {
    margin-left: auto;
    color: #a9b6c1;
    font-size: 1.1rem;
  }

  .hoja-pie {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    margin-top: 0.9rem;
    padding: 0.65rem 0.2rem 0.2rem;
    border-top: 1px solid #eef1f4;
    font-size: 0.8rem;
    color: var(--texto-suave);
  }

  .version {
    margin-left: auto;
  }

  .punto {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #6b7f90;
  }

  .punto.ok {
    background: #10b981;
  }

  .punto.aviso {
    background: #f59e0b;
  }

  .punto.mal {
    background: #ef4444;
  }

  @media (max-width: 900px) {
    .barra {
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 39;
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      background: #fff;
      border-top: 1px solid var(--borde);
      padding: 0.35rem 0 calc(0.35rem + env(safe-area-inset-bottom));
      box-shadow: 0 -2px 14px rgb(16 24 40 / 6%);
    }

    .tab {
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 0.1rem;
      min-height: 52px;
      border: 0;
      background: none;
      color: #7c8a97;
      font-size: 0.72rem;
      font-weight: 600;
      padding: 0.25rem 0.15rem;
      cursor: pointer;
      -webkit-tap-highlight-color: transparent;
    }

    .tab.activo {
      color: var(--acento);
    }

    .tab-icono {
      font-size: 1.15rem;
      line-height: 1;
      padding: 0.2rem 0.55rem;
      border-radius: 99px;
    }

    .tab.activo .tab-icono {
      background: var(--acento-suave);
    }
  }
</style>
