# Worker de sincronización

Almacén mínimo para los snapshots de Rutas App: un JSON por dispositivo en
Cloudflare KV. No hay base de datos relacional ni lógica de conflictos; la app
fusiona localmente.

## Requisitos

- Cuenta de Cloudflare (plan gratuito).
- Node 20+.

## Desplegarlo (una sola vez)

```bash
cd worker
npm install

# 1. Autenticarse
npx wrangler login

# 2. Crear el namespace KV y copiar el id que imprime
npx wrangler kv namespace create RUTAS

# 3. Configurar el Worker
cp wrangler.toml.example wrangler.toml
# edita wrangler.toml y pega el id del paso 2

# 4. Publicar (todavía sin token: las peticiones responderán 401)
npm run deploy

# 5. Definir el token compartido (el Worker ya existe)
#    Genera uno largo, por ejemplo: openssl rand -hex 32
npx wrangler secret put SYNC_TOKEN
```

Al terminar, Wrangler imprime la URL, algo como:

```
https://rutas-sync.tu-cuenta.workers.dev
```

## Conectarlo en la app

En **Configuración → Sincronización → Nube**:

- **URL**: la que imprimió `wrangler deploy`.
- **Token**: el mismo valor que pusiste en `SYNC_TOKEN`.

Repite lo mismo en el otro dispositivo. Ambos deben usar la **misma URL y el
mismo token**; cada uno genera su propio `rutas-<device_id>.json`.

## Probar en local

```bash
cp .dev.vars.example .dev.vars
# edita .dev.vars si quieres otro token
npm run dev
```

Queda en `http://localhost:8787`. En la app se acepta `http://localhost` además
de `https://`, para pruebas.

## API

Todas las peticiones llevan `Authorization: Bearer <SYNC_TOKEN>`.

| Método | Ruta | Descripción |
|---|---|---|
| `GET` | `/health` | Comprueba que responde. |
| `GET` | `/snapshots` | Lista los nombres guardados. |
| `GET` | `/snapshots/<nombre>` | Devuelve un snapshot. |
| `PUT` | `/snapshots/<nombre>` | Guarda un snapshot (máx. 5 MB). |
| `DELETE` | `/snapshots/<nombre>` | Borra un snapshot. |

Los nombres válidos son `rutas-<id>.json`.

## Límites y seguridad

- Plan gratuito de KV: de sobra para el volumen de esta app (unos pocos KB por
  dispositivo). La app cachea la lista de dispositivos y solo la descubre al
  abrir/manual y cada 5 minutos, para no agotar las 1.000 listas diarias.
- El token es la única protección: usa uno largo y no lo compartas.
- El servidor no cifra los datos; si te preocupa la privacidad, usa el modo
  carpeta o un servidor propio.
- Los snapshots quedan en tu cuenta de Cloudflare; puedes borrarlos con
  `DELETE /snapshots/<nombre>` o desde el panel de KV.
