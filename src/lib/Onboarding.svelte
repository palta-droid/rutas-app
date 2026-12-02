<script lang="ts">
  type Slide = {
    ilustracion: 'logo' | 'calculadora' | 'historial' | 'vehiculos' | 'sync'
    titulo: string
    texto: string
  }

  const slides: Slide[] = [
    {
      ilustracion: 'logo',
      titulo: 'Bienvenido a Rutas App',
      texto:
        'Calcula cuánto cobrar por una ruta y lleva el historial de tus viajes. Todo queda guardado en tu equipo.',
    },
    {
      ilustracion: 'calculadora',
      titulo: 'Calcula una ruta',
      texto:
        'Ingresa distancia, combustible, rendimiento y horas. El desglose se actualiza en vivo y guardas el viaje con un toque.',
    },
    {
      ilustracion: 'historial',
      titulo: 'Historial y reportes',
      texto:
        'Cada viaje guarda los valores que usaste ese día. Revisa el historial y exporta reportes por período en CSV o PDF.',
    },
    {
      ilustracion: 'vehiculos',
      titulo: 'Vehículos y configuración',
      texto:
        'Crea perfiles de vehículo y define precios y porcentajes por defecto para precargar la calculadora.',
    },
    {
      ilustracion: 'sync',
      titulo: 'Sincroniza tus datos',
      texto:
        'Mantén tu historial al día entre tu PC y tu teléfono usando tu cuenta o una carpeta compartida.',
    },
  ]

  let { alTerminar }: { alTerminar: () => void } = $props()

  let actual = $state(0)
  const total = slides.length
  const esUltima = $derived(actual === total - 1)

  let inicioX = $state<number | null>(null)

  function siguiente() {
    if (esUltima) {
      alTerminar()
      return
    }
    actual += 1
  }

  function anterior() {
    if (actual > 0) actual -= 1
  }

  function saltar() {
    alTerminar()
  }

  function alTocar(evento: PointerEvent) {
    inicioX = evento.clientX
  }

  function alSoltar(evento: PointerEvent) {
    if (inicioX === null) return
    const delta = evento.clientX - inicioX
    inicioX = null
    if (delta < -50) siguiente()
    else if (delta > 50) anterior()
  }

  function alTecla(evento: KeyboardEvent) {
    if (evento.key === 'Escape') saltar()
    else if (evento.key === 'ArrowRight') siguiente()
    else if (evento.key === 'ArrowLeft') anterior()
  }
</script>

<svelte:window onkeydown={alTecla} />

<div class="onboarding" role="dialog" aria-modal="true" aria-label="Bienvenida">
  <header class="cabecera">
    <span class="marca">
      <img src="/logo-app.svg" alt="" />
      Rutas App
    </span>
    {#if !esUltima}
      <button class="saltar" type="button" onclick={saltar}>Saltar</button>
    {/if}
  </header>

  <div
    class="visor"
    role="group"
    aria-label="Diapositivas del tutorial"
    onpointerdown={alTocar}
    onpointerup={alSoltar}
  >
    <div class="deslizador" style:transform={`translateX(-${actual * 100}%)`}>
      {#each slides as slide, i (i)}
        <section class="slide" aria-hidden={i !== actual}>
          <div class="ilustracion">
            {#if slide.ilustracion === 'logo'}
              <img class="logo-app" src="/logo-app.svg" alt="" />
            {:else if slide.ilustracion === 'calculadora'}
              <svg class="icono-slide" viewBox="0 0 120 120" aria-hidden="true" focusable="false">
                <defs>
                  <linearGradient id="g-calc" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#2b6cb0" />
                    <stop offset="0.55" stop-color="#194d80" />
                    <stop offset="1" stop-color="#0f3a63" />
                  </linearGradient>
                </defs>
                <rect width="120" height="120" rx="28" fill="url(#g-calc)" />
                <g
                  transform="translate(36 36) scale(2)"
                  fill="none"
                  stroke="#ffffff"
                  stroke-width="2.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <rect x="4" y="2" width="16" height="20" rx="2" />
                  <line x1="8" y1="6" x2="16" y2="6" />
                  <line x1="16" y1="14" x2="16" y2="18" />
                  <path d="M16 10h.01" />
                  <path d="M12 10h.01" />
                  <path d="M8 10h.01" />
                  <path d="M12 14h.01" />
                  <path d="M8 14h.01" />
                  <path d="M12 18h.01" />
                  <path d="M8 18h.01" />
                </g>
              </svg>
            {:else if slide.ilustracion === 'historial'}
              <svg class="icono-slide" viewBox="0 0 120 120" aria-hidden="true" focusable="false">
                <defs>
                  <linearGradient id="g-hist" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#2b6cb0" />
                    <stop offset="0.55" stop-color="#194d80" />
                    <stop offset="1" stop-color="#0f3a63" />
                  </linearGradient>
                </defs>
                <rect width="120" height="120" rx="28" fill="url(#g-hist)" />
                <g
                  transform="translate(36 36) scale(2)"
                  fill="none"
                  stroke="#ffffff"
                  stroke-width="2.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <rect x="8" y="2" width="8" height="4" rx="1" />
                  <path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" />
                  <path d="M12 11h4" />
                  <path d="M12 16h4" />
                  <path d="M8 11h.01" />
                  <path d="M8 16h.01" />
                </g>
              </svg>
            {:else if slide.ilustracion === 'vehiculos'}
              <svg class="icono-slide" viewBox="0 0 120 120" aria-hidden="true" focusable="false">
                <defs>
                  <linearGradient id="g-veh" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#2b6cb0" />
                    <stop offset="0.55" stop-color="#194d80" />
                    <stop offset="1" stop-color="#0f3a63" />
                  </linearGradient>
                </defs>
                <rect width="120" height="120" rx="28" fill="url(#g-veh)" />
                <g
                  transform="translate(36 36) scale(2)"
                  fill="none"
                  stroke="#ffffff"
                  stroke-width="2.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path d="M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2" />
                  <circle cx="7" cy="17" r="2" />
                  <path d="M9 17h6" />
                  <circle cx="17" cy="17" r="2" />
                </g>
              </svg>
            {:else}
              <svg class="icono-slide" viewBox="0 0 120 120" aria-hidden="true" focusable="false">
                <defs>
                  <linearGradient id="g-sync" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0" stop-color="#2b6cb0" />
                    <stop offset="0.55" stop-color="#194d80" />
                    <stop offset="1" stop-color="#0f3a63" />
                  </linearGradient>
                </defs>
                <rect width="120" height="120" rx="28" fill="url(#g-sync)" />
                <g
                  transform="translate(36 36) scale(2)"
                  fill="none"
                  stroke="#ffffff"
                  stroke-width="2.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
                  <path d="M21 3v5h-5" />
                  <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
                  <path d="M8 16H3v5" />
                </g>
              </svg>
            {/if}
          </div>
          <h2>{slide.titulo}</h2>
          <p>{slide.texto}</p>
        </section>
      {/each}
    </div>
  </div>

  <footer class="pie">
    <div class="puntos" aria-label="Diapositivas">
      {#each slides as _, i (i)}
        <button
          class="punto"
          class:activo={i === actual}
          type="button"
          aria-label={`Ir a la diapositiva ${i + 1}`}
          aria-current={i === actual ? 'step' : undefined}
          onclick={() => (actual = i)}
        ></button>
      {/each}
    </div>

    <div class="controles">
      <button
        class="secundario"
        type="button"
        onclick={anterior}
        disabled={actual === 0}
      >
        Atrás
      </button>
      <button class="principal" type="button" onclick={siguiente}>
        {esUltima ? 'Empezar' : 'Siguiente'}
      </button>
    </div>
  </footer>
</div>

<style>
  .onboarding {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    flex-direction: column;
    background: linear-gradient(180deg, #e9f1f9 0%, #f5f9fd 45%, #fbfcfd 100%);
    color: var(--texto);
    padding: calc(1.25rem + env(safe-area-inset-top))
      clamp(1.25rem, 5vw, 2.5rem) calc(1.25rem + env(safe-area-inset-bottom));
  }

  .cabecera {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    max-width: 680px;
    margin: 0 auto;
  }

  .marca {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    font-weight: 700;
    font-size: 1rem;
  }

  .marca img {
    width: 30px;
    height: 30px;
    border-radius: 8px;
  }

  .saltar {
    border: 0;
    background: none;
    color: var(--texto-suave);
    font-size: 0.9rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.4rem 0.5rem;
  }

  .saltar:hover {
    color: var(--texto);
  }

  .visor {
    flex: 1;
    width: 100%;
    max-width: 680px;
    margin: 0 auto;
    display: flex;
    align-items: center;
    overflow: hidden;
    touch-action: pan-y;
  }

  .deslizador {
    display: flex;
    width: 100%;
    height: 100%;
    transition: transform 320ms cubic-bezier(0.22, 0.61, 0.36, 1);
  }

  .slide {
    flex: 0 0 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 1rem;
    padding: 1rem;
    box-sizing: border-box;
  }

  .ilustracion {
    display: grid;
    place-items: center;
    margin-bottom: 0.5rem;
  }

  .logo-app,
  .icono-slide {
    filter: drop-shadow(0 14px 26px rgb(25 77 128 / 26%));
  }

  .logo-app {
    width: 132px;
    height: 132px;
  }

  .icono-slide {
    width: 124px;
    height: 124px;
  }

  .slide h2 {
    font-size: 1.45rem;
    color: var(--texto);
  }

  .slide p {
    max-width: 40ch;
    font-size: 0.98rem;
    color: var(--texto-suave);
    line-height: 1.6;
  }

  .pie {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    width: 100%;
    max-width: 680px;
    margin: 0 auto;
  }

  .puntos {
    display: flex;
    gap: 0.4rem;
  }

  .punto {
    width: 8px;
    height: 8px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: #c3d3e4;
    cursor: pointer;
    transition: background 160ms ease, width 160ms ease;
  }

  .punto.activo {
    width: 22px;
    border-radius: 99px;
    background: var(--acento);
  }

  .controles {
    display: flex;
    gap: 0.6rem;
  }

  .secundario {
    border: 1px solid var(--borde);
    background: transparent;
    color: var(--texto);
    border-radius: 10px;
    padding: 0.65rem 1.1rem;
    font-weight: 650;
    font-size: 0.92rem;
    cursor: pointer;
  }

  .secundario:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .principal {
    border: 0;
    background: var(--acento);
    color: #fff;
    border-radius: 10px;
    padding: 0.65rem 1.3rem;
    font-weight: 650;
    font-size: 0.92rem;
    cursor: pointer;
  }

  .principal:hover {
    background: #0f3a63;
  }
</style>
