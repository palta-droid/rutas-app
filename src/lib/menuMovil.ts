import { writable } from 'svelte/store'

/**
 * Estado de la hoja "Más" del layout móvil. Vive fuera del componente para que
 * el botón atrás de Android pueda cerrarla antes de navegar.
 */
export const menuMovilAbierto = writable(false)
