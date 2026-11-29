# Supabase para Rutas App

Sincronización administrada: Postgres + Auth + API REST, con plan gratuito.
La app guarda un snapshot JSON por usuario y dispositivo.

## 1. Crear el proyecto

1. Entra a <https://supabase.com> y crea un proyecto (plan gratuito).
2. Guarda la contraseña de la base; no se usa en la app, pero hace falta para el
   panel.

## 2. Crear la tabla

En **SQL Editor**, pega y ejecuta [`schema.sql`](schema.sql).

Crea `public.snapshots`:

| Columna | Tipo | Para qué |
|---|---|---|
| `user_id` | `uuid` | Dueño del snapshot (`auth.uid()`). |
| `device_id` | `text` | Id estable del dispositivo. |
| `payload` | `text` | Snapshot JSON completo. |
| `updated_at` | `timestamptz` | Última escritura. |

Las políticas RLS dejan que cada usuario vea solo sus filas.

## 3. Configurar Auth

En **Authentication → Providers → Email**:

- Para uso personal, desactiva **Confirm email** para poder iniciar sesión
  inmediatamente después de crear la cuenta.
- Si lo dejas activo, la app te avisará de que revises el correo antes de
  iniciar sesión.

## 4. Copiar credenciales

En **Settings → API Keys**:

- **Project URL** → va en la app. También aparece en el diálogo **Connect** del
  dashboard. Es `https://<project-ref>.supabase.co`.
- **Publishable key** (`sb_publishable_...`) → va en la app, en el campo
  *Clave pública* (dentro de **Configuración avanzada**). Es la sucesora de la
  antigua `anon key`.

**No uses la Secret key** (`sb_secret_...`): salta RLS y nunca debe ir en una app.

Si tu proyecto todavía usa las llaves antiguas, en la misma página están las
**legacy API keys**; la `anon` (JWT que empieza con `eyJ`) también funciona hasta
que Supabase las retire.

## 5. Conectar la app

En **Configuración → Sincronización → Tu cuenta**:

1. Escribe email y contraseña.
2. Pulsa **Crear cuenta** la primera vez, o **Iniciar sesión** si ya existe.

Si el build no trae la configuración incluida, abre **Configuración avanzada** y
pega la URL y la clave pública antes de iniciar sesión.

Repite en el otro dispositivo con la misma cuenta. Cada uno escribe su propio
snapshot y la app fusiona localmente.

## Distribución

Para que el usuario final no tenga que pegar URL ni llaves, incluye los valores
en el build:

```bash
cp .env.example .env
# VITE_SUPABASE_URL=https://xxxx.supabase.co
# VITE_SUPABASE_PUBLISHABLE_KEY=sb_publishable_...
# VITE_SUPABASE_SIGNUP=1
```

En GitHub Actions, créalos como **variables del repositorio** (Settings →
Secrets and variables → Actions → pestaña **Variables**) con los mismos nombres.
No uses **Environments** ni **Secrets**: los workflows leen `${{ vars.* }}`. El
workflow de release y el de Android los pasan a Vite.

Si están vacíos, la app deja configurar el proyecto a mano; útil para desarrollo
o para quien quiera usar su propio Supabase. Después de cambiar las variables hay
que regenerar el build (re-ejecutar el workflow o sacar un tag nuevo).

### Cuentas en un build distribuido

- Deja **Confirm email** activado.
- Si las cuentas las vas a crear vos, desactiva **Allow new users to sign up** en
  Authentication y pon `VITE_SUPABASE_SIGNUP=0` para ocultar **Crear cuenta**.
- La publishable key incluida en la app es pública; la protección es RLS.
- Todos los usuarios consumen las cuotas de tu proyecto. Revisa los límites del
  plan antes de repartir la app.

## Notas

- El plan gratuito de Supabase pausa el proyecto tras 7 días sin actividad; el
  primer request lo despierta.
- Los snapshots se guardan como texto para no perder precisión decimal.
- Para borrar los datos de un usuario: elimina sus filas de `snapshots` o el
  usuario en **Authentication → Users**.
