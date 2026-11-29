import { readable } from 'svelte/store'

/** Ancho a partir del cual usamos el layout de escritorio. */
export const ANCHO_MOVIL = 900

const consulta =
  typeof window !== 'undefined'
    ? window.matchMedia(`(max-width: ${ANCHO_MOVIL}px)`)
    : null

/**
 * `true` cuando la ventana está en tamaño móvil.
 *
 * Se usa solo para cambiar la *estructura* (tabla vs. tarjetas, barra inferior).
 * Los ajustes puramente visuales se hacen con media queries en CSS.
 */
export const esMovil = readable(consulta?.matches ?? false, (set) => {
  if (!consulta) return

  const alCambiar = (evento: MediaQueryListEvent) => set(evento.matches)
  consulta.addEventListener('change', alCambiar)
  return () => consulta.removeEventListener('change', alCambiar)
})
