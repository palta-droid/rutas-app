<script lang="ts">
  import { onMount } from 'svelte'
  import { save } from '@tauri-apps/plugin-dialog'
  import { shareFile } from '@choochmeque/tauri-plugin-sharekit-api'
  import { esMovil } from './dispositivo'
  import { pesos, numero } from './formato'
  import {
    enTauri,
    exportarCsv,
    exportarPdf,
    plataforma,
    reporte,
    type ErrorValidacion,
    type Reporte,
  } from './ipc'

  const hayBackend = enTauri()
  const MESES = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic']

  function dosDigitos(valor: number): string {
    return String(valor).padStart(2, '0')
  }

  function iso(anio: number, mes: number, dia: number): string {
    return `${anio}-${dosDigitos(mes)}-${dosDigitos(dia)}`
  }

  /** Último día del mes (mes 1-12). */
  function ultimoDia(anio: number, mes: number): number {
    return new Date(anio, mes, 0).getDate()
  }

  const ahora = new Date()
  let desde = $state(iso(ahora.getFullYear(), 1, 1))
  let hasta = $state(iso(ahora.getFullYear(), 12, 31))

  let datos = $state<Reporte | null>(null)
  let cargando = $state(false)
  let error = $state('')
  let mensaje = $state('')
  let exportando = $state<'csv' | 'pdf' | null>(null)
  // En Android/iOS no hay diálogo de guardar: se usa la hoja de compartir.
  let esDispositivo = $state(false)
  let plataformaLista = $state(!hayBackend)

  // Descarta respuestas viejas al cambiar de período rápido.
  let peticion = 0

  const meses = $derived(datos ? [...datos.meses].reverse() : [])
  const total = $derived(datos?.total ?? null)
  const rangoInvertido = $derived(!!desde && !!hasta && desde > hasta)

  function etiquetaPeriodo(periodo: string): string {
    const [anio, mes] = periodo.split('-')
    const indice = Number(mes) - 1
    return MESES[indice] ? `${MESES[indice]} ${anio}` : periodo
  }

  function esteMes() {
    desde = iso(ahora.getFullYear(), ahora.getMonth() + 1, 1)
    hasta = iso(
      ahora.getFullYear(),
      ahora.getMonth() + 1,
      ultimoDia(ahora.getFullYear(), ahora.getMonth() + 1),
    )
  }

  function mesAnterior() {
    const anio = ahora.getMonth() === 0 ? ahora.getFullYear() - 1 : ahora.getFullYear()
    const mes = ahora.getMonth() === 0 ? 12 : ahora.getMonth()
    desde = iso(anio, mes, 1)
    hasta = iso(anio, mes, ultimoDia(anio, mes))
  }

  function esteAnio() {
    desde = iso(ahora.getFullYear(), 1, 1)
    hasta = iso(ahora.getFullYear(), 12, 31)
  }

  function anioAnterior() {
    desde = iso(ahora.getFullYear() - 1, 1, 1)
    hasta = iso(ahora.getFullYear() - 1, 12, 31)
  }

  onMount(async () => {
    if (!hayBackend) return
    try {
      const os = await plataforma()
      esDispositivo = os === 'android' || os === 'ios'
    } catch {
      // Si falla asumimos escritorio: el diálogo de guardar es el flujo seguro.
    } finally {
      plataformaLista = true
    }
  })

  function mensajeDe(e: unknown): string {
    return Array.isArray(e)
      ? (e as ErrorValidacion[]).map((x) => x.mensaje).join('; ')
      : String(e)
  }

  $effect(() => {
    const inicio = desde
    const fin = hasta
    if (!hayBackend) return

    if (inicio && fin && inicio > fin) {
      error = 'El rango está invertido: «Desde» es posterior a «Hasta».'
      return
    }

    const turno = ++peticion
    const temporizador = setTimeout(async () => {
      cargando = true
      error = ''
      try {
        const resultado = await reporte(inicio || null, fin || null)
        if (turno !== peticion) return
        datos = resultado
      } catch (e) {
        if (turno !== peticion) return
        error = mensajeDe(e)
      } finally {
        if (turno === peticion) cargando = false
      }
    }, 160)

    return () => clearTimeout(temporizador)
  })

  async function exportar(formato: 'csv' | 'pdf') {
    if (!hayBackend || !datos || datos.total.viajes === 0) return

    const desdeArg = desde || null
    const hastaArg = hasta || null
    const nombre = `rutas-${desdeArg ?? 'inicio'}-${hastaArg ?? 'hoy'}`
    const filtro = {
      desde: desdeArg,
      hasta: hastaArg,
      texto: null,
      limite: null,
      desplazamiento: null,
    }

    try {
      exportando = formato
      mensaje = ''
      error = ''

      if (esDispositivo) {
        const resultado =
          formato === 'csv'
            ? await exportarCsv(filtro, null, `${nombre}.csv`)
            : await exportarPdf(desdeArg, hastaArg, null, `${nombre}.pdf`)

        await shareFile(`file://${encodeURI(resultado.ruta)}`, {
          mimeType: formato === 'csv' ? 'text/csv' : 'application/pdf',
          title: `${nombre}.${formato}`,
        })

        const cantidad = resultado.viajes === 1 ? 'viaje' : 'viajes'
        mensaje = `Se preparó el ${formato.toUpperCase()} con ${resultado.viajes} ${cantidad} para compartir.`
        return
      }

      const ruta = await save({
        title: formato === 'csv' ? 'Guardar historial en CSV' : 'Guardar reporte en PDF',
        defaultPath: `${nombre}.${formato}`,
        filters: [
          {
            name: formato === 'csv' ? 'CSV' : 'PDF',
            extensions: [formato],
          },
        ],
      })
      if (!ruta) return

      const resultado =
        formato === 'csv'
          ? await exportarCsv(filtro, ruta, `${nombre}.csv`)
          : await exportarPdf(desdeArg, hastaArg, ruta, `${nombre}.pdf`)

      const cantidad = resultado.viajes === 1 ? 'viaje' : 'viajes'
      mensaje = `Se exportaron ${resultado.viajes} ${cantidad} a ${resultado.ruta}`
    } catch (e) {
      mensaje = ''
      error = mensajeDe(e)
    } finally {
      exportando = null
    }
  }
</script>

<section class="tarjeta">
  <header class="encabezado">
    <div>
      <h2>Reporte del período</h2>
      <p>Totales y desglose mensual de los viajes guardados.</p>
    </div>
    {#if cargando}
      <span class="pastilla">Calculando…</span>
    {:else if total}
      <span class="pastilla">{total.viajes} {total.viajes === 1 ? 'viaje' : 'viajes'}</span>
    {/if}
  </header>

  {#if !hayBackend}
    <div class="aviso" role="status">
      <strong>Vista previa sin backend.</strong>
      Los reportes se calculan en Rust y se exportan a disco. Abre la app con
      <code>npm run desktop:dev</code>.
    </div>
  {/if}

  <div class="filtros">
    <div class="campo">
      <label for="desde">Desde</label>
      <input id="desde" type="date" bind:value={desde} />
    </div>
    <div class="campo">
      <label for="hasta">Hasta</label>
      <input id="hasta" type="date" bind:value={hasta} />
    </div>
    <div class="presets">
      <button class="secundario" type="button" onclick={esteMes}>Este mes</button>
      <button class="secundario" type="button" onclick={mesAnterior}>Mes anterior</button>
      <button class="secundario" type="button" onclick={esteAnio}>Este año</button>
      <button class="secundario" type="button" onclick={anioAnterior}>Año anterior</button>
    </div>
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  {#if total && total.viajes > 0}
    <div class="tarjetas">
      <div class="metrica destacada">
        <span class="etiqueta">Facturado</span>
        <strong>{pesos(total.facturado)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Costos</span>
        <strong>{pesos(total.costo_total)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Ganancia</span>
        <strong>{pesos(total.ganancia)}</strong>
      </div>
      <div class="metrica">
        <span class="etiqueta">Viajes</span>
        <strong>{total.viajes}</strong>
      </div>
    </div>

    <dl class="derivados">
      <div><dt>Distancia</dt><dd>{numero(total.distancia_km, 1)} km</dd></div>
      <div><dt>Combustible</dt><dd>{numero(total.litros, 1)} L</dd></div>
      <div><dt>Costo por km</dt><dd>{pesos(total.costo_por_km)}</dd></div>
      <div><dt>Precio por km</dt><dd>{pesos(total.precio_por_km)}</dd></div>
      <div><dt>Promedio por viaje</dt><dd>{pesos(total.promedio_por_viaje)}</dd></div>
    </dl>

    {#if $esMovil}
      <div class="meses-movil">
        {#each meses as mes (mes.periodo)}
          <article class="mes-card">
            <header class="mes-cabecera">
              <strong>{etiquetaPeriodo(mes.periodo)}</strong>
              <strong class="mes-monto">{pesos(mes.facturado)}</strong>
            </header>
            <dl class="mes-datos">
              <div><dt>Viajes</dt><dd>{mes.viajes}</dd></div>
              <div><dt>Km</dt><dd>{numero(mes.distancia_km, 1)}</dd></div>
              <div><dt>Costo</dt><dd>{pesos(mes.costo_total)}</dd></div>
              <div><dt>Ganancia</dt><dd>{pesos(mes.ganancia)}</dd></div>
            </dl>
          </article>
        {/each}
      </div>
    {:else}
    <div class="tabla-envoltura">
      <table>
        <thead>
          <tr>
            <th>Período</th>
            <th class="num">Viajes</th>
            <th class="num">Km</th>
            <th class="num">Costo</th>
            <th class="num">Ganancia</th>
            <th class="num">Facturado</th>
          </tr>
        </thead>
        <tbody>
          {#each meses as mes (mes.periodo)}
            <tr>
              <td class="periodo">{etiquetaPeriodo(mes.periodo)}</td>
              <td class="num">{mes.viajes}</td>
              <td class="num">{numero(mes.distancia_km, 1)}</td>
              <td class="num">{pesos(mes.costo_total)}</td>
              <td class="num">{pesos(mes.ganancia)}</td>
              <td class="num destacado">{pesos(mes.facturado)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {/if}
  {:else if hayBackend && !cargando && !rangoInvertido && !error}
    <div class="vacio">
      <p><strong>Sin viajes en el período.</strong> Prueba con otro rango de fechas.</p>
    </div>
  {/if}

  <footer class="exportar">
    <div class="resumen-export">
      <span class="etiqueta">Exportar</span>
      <span class="detalle">
        {#if desde || hasta}
          {desde || 'inicio'} → {hasta || 'hoy'}
        {:else}
          Todo el historial
        {/if}
      </span>
    </div>
    <div class="botones">
      <button
        class="secundario"
        type="button"
        disabled={!hayBackend || !plataformaLista || !total || total.viajes === 0 || exportando !== null}
        onclick={() => exportar('csv')}
      >
        {exportando === 'csv' ? 'Preparando…' : esDispositivo ? 'Compartir CSV' : 'Exportar CSV'}
      </button>
      <button
        class="primario"
        type="button"
        disabled={!hayBackend || !plataformaLista || !total || total.viajes === 0 || exportando !== null}
        onclick={() => exportar('pdf')}
      >
        {exportando === 'pdf' ? 'Generando…' : esDispositivo ? 'Compartir PDF' : 'Exportar PDF'}
      </button>
    </div>
  </footer>

  {#if mensaje}
    <p class="exito" role="status">{mensaje}</p>
  {/if}
</section>

<style>
  .tarjeta {
    background: var(--bg-elevada);
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    box-shadow: var(--sombra);
    padding: 1.35rem 1.5rem;
  }

  .encabezado {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.1rem;
  }

  .encabezado h2 {
    font-size: 1rem;
  }

  .encabezado p {
    margin-top: 0.2rem;
    font-size: 0.86rem;
    color: var(--texto-suave);
  }

  .pastilla {
    font-size: 0.8rem;
    font-weight: 650;
    color: var(--acento);
    background: var(--acento-suave);
    border-radius: 99px;
    padding: 0.2rem 0.7rem;
    white-space: nowrap;
  }

  .aviso {
    background: #fff8eb;
    border: 1px solid #f5d9a8;
    color: #7a4b06;
    border-radius: 8px;
    padding: 0.7rem 0.85rem;
    font-size: 0.86rem;
    margin-bottom: 1rem;
    line-height: 1.45;
  }

  .filtros {
    display: grid;
    grid-template-columns: 150px 150px minmax(0, 1fr);
    gap: 0.7rem;
    align-items: end;
    margin-bottom: 1.1rem;
  }

  @media (max-width: 900px) {
    .filtros {
      grid-template-columns: 1fr 1fr;
    }

    .presets {
      grid-column: 1 / -1;
    }
  }

  .campo {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .campo label {
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--texto-suave);
  }

  .campo input {
    border: 1px solid var(--borde);
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
    font: inherit;
    color: var(--texto);
    background: #fff;
    outline: none;
    min-width: 0;
  }

  .campo input:focus {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .presets {
    display: flex;
    gap: 0.4rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .secundario {
    border: 1px solid var(--borde);
    background: #fff;
    color: var(--texto);
    border-radius: 8px;
    padding: 0.45rem 0.7rem;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }

  .secundario:hover:not(:disabled) {
    border-color: #c6d0d9;
    background: #f8fafb;
  }

  .secundario:disabled {
    color: #b3bfc9;
    cursor: not-allowed;
  }

  .primario {
    border: 0;
    border-radius: 8px;
    padding: 0.45rem 0.8rem;
    background: var(--acento);
    color: #fff;
    font-weight: 650;
    font-size: 0.84rem;
    cursor: pointer;
    white-space: nowrap;
  }

  .primario:hover:not(:disabled) {
    background: #0f3a63;
  }

  .primario:disabled {
    background: #b3bec9;
    cursor: not-allowed;
  }

  .tarjetas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
    gap: 0.8rem;
    margin-bottom: 1rem;
  }

  .metrica {
    border: 1px solid #eef1f4;
    border-radius: 10px;
    padding: 0.8rem 0.9rem;
    display: grid;
    gap: 0.25rem;
    background: #fbfcfd;
  }

  .metrica.destacada {
    background: var(--acento-suave);
    border-color: #c3d7ec;
  }

  .metrica .etiqueta,
  .resumen-export .etiqueta {
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--texto-suave);
    font-weight: 650;
  }

  .metrica strong {
    font-size: 1.38rem;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .metrica.destacada strong {
    color: var(--acento);
  }

  .derivados {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1.5rem;
    margin: 0 0 1.1rem;
    padding: 0.65rem 0.2rem;
    border-top: 1px solid #f0f3f6;
    border-bottom: 1px solid #f0f3f6;
    font-size: 0.86rem;
  }

  .derivados div {
    display: flex;
    gap: 0.4rem;
  }

  .derivados dt {
    color: var(--texto-suave);
  }

  .derivados dd {
    margin: 0;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .meses-movil {
    display: grid;
    gap: 0.7rem;
  }

  .mes-card {
    display: grid;
    gap: 0.55rem;
    background: #fff;
    border: 1px solid var(--borde);
    border-radius: 12px;
    padding: 0.8rem 0.9rem;
  }

  .mes-cabecera {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .mes-cabecera strong {
    font-size: 0.96rem;
    text-transform: capitalize;
  }

  .mes-monto {
    font-size: 1.04rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .mes-datos {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 0.4rem;
    margin: 0;
  }

  .mes-datos div {
    display: grid;
    gap: 0.05rem;
  }

  .mes-datos dt {
    font-size: 0.7rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--texto-suave);
    font-weight: 600;
  }

  .mes-datos dd {
    margin: 0;
    font-size: 0.86rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .tabla-envoltura {
    overflow-x: auto;
    border: 1px solid #eef1f4;
    border-radius: 10px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }

  thead th {
    text-align: left;
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--texto-suave);
    font-weight: 650;
    padding: 0.6rem 0.75rem;
    background: #f8fafb;
    border-bottom: 1px solid #eef1f4;
    white-space: nowrap;
  }

  tbody td {
    padding: 0.55rem 0.75rem;
    border-bottom: 1px solid #f2f5f7;
  }

  tbody tr:last-child td {
    border-bottom: 0;
  }

  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  td.destacado {
    font-weight: 700;
  }

  .periodo {
    text-transform: capitalize;
  }

  .vacio {
    border: 1px dashed #dde4ea;
    border-radius: 10px;
    padding: 2rem 1rem;
    text-align: center;
    color: var(--texto-suave);
    font-size: 0.94rem;
    margin-bottom: 1rem;
  }

  .error {
    margin: 0 0 1rem;
    font-size: 0.88rem;
    color: var(--peligro);
    font-weight: 550;
  }

  .exito {
    margin: 1rem 0 0;
    font-size: 0.86rem;
    color: var(--acento);
    background: var(--acento-suave);
    border: 1px solid #b8d0ea;
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
    font-weight: 550;
    word-break: break-word;
  }

  .exportar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
    margin-top: 1.25rem;
    padding-top: 1rem;
    border-top: 1px solid #eef1f4;
  }

  .resumen-export {
    display: grid;
    gap: 0.15rem;
  }

  .resumen-export .detalle {
    font-size: 0.86rem;
    color: var(--texto-suave);
    font-variant-numeric: tabular-nums;
  }

  .botones {
    display: flex;
    gap: 0.5rem;
  }
  @media (max-width: 560px) {
    .filtros {
      grid-template-columns: 1fr;
    }

    .presets {
      justify-content: flex-start;
    }

    .tarjetas {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .exportar {
      flex-direction: column;
      align-items: stretch;
    }

    .botones {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }

    .botones button {
      width: 100%;
    }
  }
</style>
