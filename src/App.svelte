<script lang="ts">
  import { onMount } from 'svelte'
  import { get } from 'svelte/store'
  import { exit, onBackButtonPress } from '@tauri-apps/api/app'
  import { listen, type UnlistenFn } from '@tauri-apps/api/event'
  import { enTauri, estadoBd, ping, sincronizarAhora, type Salud } from './lib/ipc'
  import { menuMovilAbierto } from './lib/menuMovil'
  import { marcarOnboardingVisto, yaVioOnboarding } from './lib/onboarding'
  import Calculadora from './lib/Calculadora.svelte'
  import Configuracion from './lib/Configuracion.svelte'
  import Historial from './lib/Historial.svelte'
  import NavegacionMovil from './lib/NavegacionMovil.svelte'
  import Onboarding from './lib/Onboarding.svelte'
  import Panel from './lib/Panel.svelte'
  import Reportes from './lib/Reportes.svelte'
  import Vehiculos from './lib/Vehiculos.svelte'
  import type { EstadoApp, Vista } from './lib/vistas'

  type Estado = EstadoApp

  let vista = $state<Vista>('panel')
  let estado = $state<Estado>('cargando')
  let salud = $state<Salud | null>(null)
  let mostrarOnboarding = $state(false)

  // La versión la informa el backend; si aún no respondió usamos la del Cargo.
  const version = $derived(salud?.version ?? '0.3.7')

  const secciones = [
    { id: 'panel', nombre: 'Inicio', icono: '◧' },
    { id: 'calculadora', nombre: 'Calculadora', icono: '▤' },
    { id: 'historial', nombre: 'Historial', icono: '▥' },
    { id: 'vehiculos', nombre: 'Vehículos', icono: '▦' },
    { id: 'reportes', nombre: 'Reportes', icono: '◔' },
    { id: 'configuracion', nombre: 'Configuración', icono: '⚙' },
  ] as const

  const titulos: Record<Vista, { titulo: string; subtitulo: string }> = {
    panel: {
      titulo: 'Inicio',
      subtitulo: 'Resumen de tu operación y accesos rápidos.',
    },
    calculadora: {
      titulo: 'Calculadora',
      subtitulo: 'Completa los datos y revisa el desglose en vivo.',
    },
    historial: {
      titulo: 'Historial',
      subtitulo: 'Viajes guardados con los valores que se usaron ese día.',
    },
    vehiculos: {
      titulo: 'Vehículos',
      subtitulo: 'Perfiles con rendimiento y tarifas para precargar la calculadora.',
    },
    reportes: {
      titulo: 'Reportes',
      subtitulo: 'Totales por período y exportación a CSV o PDF.',
    },
    configuracion: {
      titulo: 'Configuración',
      subtitulo: 'Valores por defecto, sincronización y copias de seguridad.',
    },
  }

  function navegar(destino: Vista) {
    menuMovilAbierto.set(false)
    vista = destino
  }

  function cerrarOnboarding() {
    marcarOnboardingVisto()
    mostrarOnboarding = false
  }

  onMount(async () => {
    if (!enTauri()) {
      estado = 'navegador'
      // En el navegador solo decidimos por el flag local.
      mostrarOnboarding = !yaVioOnboarding()
      return
    }
    try {
      salud = await ping()
      estado = 'ok'
      // Mostramos el tutorial solo a quien todavía no lo vio y no tiene datos.
      if (!yaVioOnboarding()) {
        const bd = await estadoBd()
        if (bd.viajes === 0) mostrarOnboarding = true
        else marcarOnboardingVisto()
      }
    } catch {
      estado = 'error'
    }
  })

  // Sincronización: al abrir, al volver del segundo plano y al recuperar el
  // foco. El backend además tiene un bucle cada 15 s.
  onMount(() => {
    if (!enTauri()) return

    const sincronizar = () => {
      void sincronizarAhora().catch(() => {
        // Sin carpeta configurada no es un error; el próximo ciclo reintenta.
      })
    }

    sincronizar()

    let quitar: UnlistenFn | undefined
    void listen('tauri://resumed', sincronizar)
      .then((unlisten) => {
        quitar = unlisten
      })
      .catch(() => {
        // En escritorio el evento no existe.
      })

    window.addEventListener('focus', sincronizar)

    return () => {
      quitar?.()
      window.removeEventListener('focus', sincronizar)
    }
  })

  // Botón/gesto atrás de Android: primero cierra la hoja "Más", luego vuelve al
  // panel y, en el panel, sale de la app.
  onMount(() => {
    if (!enTauri()) return

    let quitar: (() => Promise<void>) | undefined

    void onBackButtonPress(async ({ canGoBack }) => {
      if (mostrarOnboarding) {
        cerrarOnboarding()
        return
      }
      if (get(menuMovilAbierto)) {
        menuMovilAbierto.set(false)
        return
      }
      if (vista !== 'panel') {
        vista = 'panel'
        return
      }
      if (canGoBack) {
        window.history.back()
        return
      }
      try {
        await exit(0)
      } catch {
        // Sin permiso de salir: dejamos que el sistema decida.
      }
    })
      .then((listener) => {
        quitar = () => listener.unregister()
      })
      .catch(() => {
        // En escritorio el evento no existe; no es un error.
      })

    return () => {
      void quitar?.()
    }
  })
</script>

{#if mostrarOnboarding}
  <Onboarding alTerminar={cerrarOnboarding} />
{/if}

<div class="shell">
  <aside class="sidebar">
    <div class="marca">
      <span class="logo">▲</span>
      <div>
        <strong>Rutas App</strong>
        <small>v{version} · MVP</small>
      </div>
    </div>

    <nav>
      {#each secciones as item (item.id)}
        <button
          class="nav-item"
          class:activo={vista === item.id}
          onclick={() => navegar(item.id)}
        >
          <span class="icono">{item.icono}</span>
          <span class="texto">{item.nombre}</span>
        </button>
      {/each}
    </nav>

    <div class="pie-sidebar">
      {#if estado === 'ok'}
        <span class="punto ok"></span><span class="pie-texto">Backend conectado</span>
      {:else if estado === 'navegador'}
        <span class="punto aviso"></span><span class="pie-texto">Modo navegador</span>
      {:else if estado === 'error'}
        <span class="punto mal"></span><span class="pie-texto">Sin conexión</span>
      {:else}
        <span class="punto"></span><span class="pie-texto">Conectando…</span>
      {/if}
    </div>
  </aside>

  <main>
    <header>
      <div>
        <div class="marca-movil">
          <span class="logo-mini">▲</span>
          Rutas App
        </div>
        <h1>{titulos[vista].titulo}</h1>
        <p class="subtitulo">{titulos[vista].subtitulo}</p>
      </div>
    </header>

    {#if vista === 'calculadora'}
      <Calculadora />
    {:else if vista === 'historial'}
      <Historial />
    {:else if vista === 'vehiculos'}
      <Vehiculos />
    {:else if vista === 'reportes'}
      <Reportes />
    {:else if vista === 'configuracion'}
      <Configuracion />
    {:else}
      <Panel {navegar} />
    {/if}
  </main>

  <NavegacionMovil {vista} {navegar} {estado} {version} />
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 252px 1fr;
    height: 100%;
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    gap: 1.75rem;
    padding: 1.5rem 1rem;
    background: #101d26;
    color: #dbe4ec;
  }

  .marca {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0 0.5rem;
  }

  .logo {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 9px;
    background: var(--acento);
    color: white;
    font-size: 1.05rem;
  }

  .marca strong {
    display: block;
    font-size: 1rem;
  }

  .marca small {
    color: #8fa3b5;
    font-size: 0.8rem;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
    padding: 0.6rem 0.75rem;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: #c3d1dd;
    text-align: left;
    cursor: pointer;
    font-size: 0.95rem;
  }

  .nav-item:hover {
    background: rgb(255 255 255 / 5%);
    color: #fff;
  }

  .nav-item.activo {
    background: rgb(255 255 255 / 8%);
    color: #fff;
  }

  .icono {
    width: 1.1rem;
    text-align: center;
    opacity: 0.85;
  }

  .pie-sidebar {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.75rem;
    font-size: 0.82rem;
    color: #9fb2c2;
    border-top: 1px solid #223340;
  }

  .punto {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #6b7f90;
  }

  .punto.ok {
    background: #34d399;
  }

  .punto.aviso {
    background: #fbbf24;
  }

  .punto.mal {
    background: #f87171;
  }

  main {
    overflow-y: auto;
    min-width: 0;
    padding: 2rem 2.25rem 3rem;
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.5rem;
  }

  h1 {
    font-size: 1.55rem;
  }

  .subtitulo {
    color: var(--texto-suave);
    font-size: 0.95rem;
    margin-top: 0.25rem;
  }

  .marca-movil {
    display: none;
  }

  .logo-mini {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--acento);
    color: #fff;
    font-size: 0.68rem;
  }

  @media (max-width: 900px) {
    .shell {
      grid-template-columns: 1fr;
      height: 100dvh;
    }

    .sidebar {
      display: none;
    }

    main {
      padding: calc(1rem + env(safe-area-inset-top)) 1rem
        calc(84px + env(safe-area-inset-bottom));
    }

    header {
      margin-bottom: 1.1rem;
    }

    .marca-movil {
      display: flex;
      align-items: center;
      gap: 0.45rem;
      font-size: 0.82rem;
      font-weight: 650;
      color: var(--texto-suave);
      margin-bottom: 0.4rem;
    }

    h1 {
      font-size: 1.4rem;
    }

    .subtitulo {
      font-size: 0.9rem;
    }
  }
</style>
