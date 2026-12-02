<script lang="ts">
  type Slide = {
    icono: string
    titulo: string
    texto: string
  }

  const slides: Slide[] = [
    {
      icono: '▲',
      titulo: 'Bienvenido a Rutas App',
      texto:
        'Calcula cuánto cobrar por una ruta y lleva el historial de tus viajes. Todo queda guardado en tu equipo.',
    },
    {
      icono: '▤',
      titulo: 'Calcula una ruta',
      texto:
        'Ingresa distancia, combustible, rendimiento y horas. El desglose se actualiza en vivo y guardas el viaje con un toque.',
    },
    {
      icono: '▥',
      titulo: 'Historial y reportes',
      texto:
        'Cada viaje guarda los valores que usaste ese día. Revisa el historial y exporta reportes por período en CSV o PDF.',
    },
    {
      icono: '▦',
      titulo: 'Vehículos y configuración',
      texto:
        'Crea perfiles de vehículo y define precios y porcentajes por defecto para precargar la calculadora.',
    },
    {
      icono: '⇄',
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
    <span class="marca"><span class="logo">▲</span> Rutas App</span>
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
          <div class="ilustracion" aria-hidden="true">{slide.icono}</div>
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
    background: #fbfcfd;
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
    gap: 0.5rem;
    font-weight: 700;
    font-size: 1rem;
  }

  .logo {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: var(--acento);
    color: #fff;
    font-size: 0.9rem;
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
    width: 96px;
    height: 96px;
    border-radius: 26px;
    font-size: 2.6rem;
    color: #fff;
    background: linear-gradient(150deg, #2563a8, var(--acento));
    box-shadow: 0 12px 30px rgb(25 77 128 / 24%);
    margin-bottom: 0.5rem;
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
    background: #d3dbe2;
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
