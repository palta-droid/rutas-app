/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Project URL de Supabase incluida en el build (opcional). */
  readonly VITE_SUPABASE_URL?: string
  /** Publishable key (o anon legacy) incluida en el build (opcional). */
  readonly VITE_SUPABASE_PUBLISHABLE_KEY?: string
  /** `0` oculta el botón "Crear cuenta". */
  readonly VITE_SUPABASE_SIGNUP?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}
