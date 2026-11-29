/**
 * Almacén de snapshots para Rutas App.
 *
 * No entiende de viajes ni de conflictos: guarda un JSON por dispositivo en KV.
 * La app los descarga, los fusiona localmente y publica el suyo. La única
 * protección es el token compartido (`SYNC_TOKEN`).
 *
 * Rutas:
 *   GET    /health
 *   GET    /snapshots              -> { archivos: ["rutas-<id>.json", ...] }
 *   GET    /snapshots/<nombre>     -> snapshot JSON
 *   PUT    /snapshots/<nombre>     -> guarda el snapshot
 *   DELETE /snapshots/<nombre>
 */

const MAX_BYTES = 5_000_000;
const NOMBRE_VALIDO = /^rutas-[A-Za-z0-9-]+\.json$/;

function json(datos, estado = 200) {
  return new Response(JSON.stringify(datos), {
    status: estado,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
    },
  });
}

function autorizado(request, env) {
  if (!env.SYNC_TOKEN) return false;
  const recibido = request.headers.get("Authorization") || "";
  return recibido === `Bearer ${env.SYNC_TOKEN}`;
}

export default {
  async fetch(request, env) {
    if (!autorizado(request, env)) {
      return json({ error: "no autorizado" }, 401);
    }

    const url = new URL(request.url);

    if (url.pathname === "/health") {
      return json({ ok: true });
    }

    if (url.pathname === "/snapshots" && request.method === "GET") {
      const lista = await env.RUTAS.list({ prefix: "rutas-" });
      return json({ archivos: lista.keys.map((clave) => clave.name) });
    }

    const coincidencia = url.pathname.match(/^\/snapshots\/([^/]+)$/);
    if (!coincidencia) {
      return json({ error: "no encontrado" }, 404);
    }

    const nombre = coincidencia[1];
    if (!NOMBRE_VALIDO.test(nombre)) {
      return json({ error: "nombre inválido" }, 400);
    }

    if (request.method === "GET") {
      const valor = await env.RUTAS.get(nombre);
      if (valor === null) {
        return json({ error: "no existe" }, 404);
      }
      return new Response(valor, {
        headers: {
          "Content-Type": "application/json; charset=utf-8",
          "Cache-Control": "no-store",
        },
      });
    }

    if (request.method === "PUT") {
      const cuerpo = await request.text();
      if (cuerpo.length > MAX_BYTES) {
        return json({ error: "snapshot demasiado grande" }, 413);
      }
      try {
        JSON.parse(cuerpo);
      } catch {
        return json({ error: "JSON inválido" }, 400);
      }

      await env.RUTAS.put(nombre, cuerpo);
      return json({ ok: true });
    }

    if (request.method === "DELETE") {
      await env.RUTAS.delete(nombre);
      return json({ ok: true });
    }

    return json({ error: "método no permitido" }, 405);
  },
};
