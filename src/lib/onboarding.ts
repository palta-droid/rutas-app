// Estado del tutorial de bienvenida. Se guarda un flag en `localStorage` para
// mostrarlo solo la primera vez que se abre la app en este dispositivo.

const CLAVE = 'rutas:onboarding:visto'
// Sube este número para volver a mostrar el tutorial cuando cambie el contenido.
const VERSION = '1'

/** `true` si el usuario ya vio el tutorial en este dispositivo. */
export function yaVioOnboarding(): boolean {
  if (typeof window === 'undefined') return true
  try {
    return window.localStorage.getItem(CLAVE) === VERSION
  } catch {
    // Sin almacenamiento: lo damos por visto para no bloquear el arranque.
    return true
  }
}

/** Marca el tutorial como visto en este dispositivo. */
export function marcarOnboardingVisto(): void {
  try {
    window.localStorage.setItem(CLAVE, VERSION)
  } catch {
    // Sin almacenamiento persistente: se volverá a mostrar la próxima vez.
  }
}
