// Valores de Supabase incluidos en el build.
//
// Si están vacíos, la app deja configurar el proyecto a mano desde
// Configuración → Sincronización. Para distribución se definen en `.env` o en
// las variables del CI; la publishable key es pública y RLS protege los datos.

const env = import.meta.env

function limpiar(valor: string | undefined): string {
  return (valor ?? '').trim()
}

export const SUPABASE_URL = limpiar(env.VITE_SUPABASE_URL)
export const SUPABASE_PUBLISHABLE_KEY = limpiar(
  env.VITE_SUPABASE_PUBLISHABLE_KEY,
)

export const SUPABASE_PRECONFIGURADO =
  SUPABASE_URL !== '' && SUPABASE_PUBLISHABLE_KEY !== ''

/** `VITE_SUPABASE_SIGNUP=0` oculta "Crear cuenta" en builds distribuidos. */
export const SUPABASE_PERMITE_REGISTRO =
  limpiar(env.VITE_SUPABASE_SIGNUP) !== '0'
