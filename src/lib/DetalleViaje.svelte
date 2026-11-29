<script lang="ts">
  import Desglose from './Desglose.svelte'
  import { numero, pesos } from './formato'
  import type { DesgloseCosto, Viaje } from './ipc'

  let { viaje }: { viaje: Viaje } = $props()

  /** Adapta el snapshot guardado al componente de desglose. */
  function desgloseDe(v: Viaje): DesgloseCosto {
    return {
      litros: v.litros,
      costo_combustible: v.costo_combustible,
      costo_conduccion: v.costo_conduccion,
      costos_adicionales_total: v.costos_adicionales_total,
      costo_total: v.costo_total,
      porcentaje_ganancia: v.porcentaje_ganancia,
      ganancia: v.ganancia,
      precio_cliente: v.costo_total + v.ganancia,
      es_nocturno: v.es_nocturno,
      recargo_nocturno_pct: v.recargo_nocturno_pct,
      recargo_nocturno: v.recargo_nocturno,
      precio_final: v.precio_final,
      costo_por_km: null,
      precio_final_por_km: null,
    }
  }
</script>

<div class="detalle-caja">
  <div class="detalle-desglose">
    <Desglose desglose={desgloseDe(viaje)} />
  </div>

  <div class="detalle-lado">
    <h3>Valores usados</h3>
    <ul>
      <li>{numero(viaje.distancia_km, 1)} km a {numero(viaje.rendimiento_km_l, 1)} km/L</li>
      <li>Combustible a {pesos(viaje.precio_combustible_l)}/L</li>
      <li>{numero(viaje.horas_conduccion, 2)} h a {pesos(viaje.tarifa_hora)}/h</li>
      <li>{numero(viaje.porcentaje_ganancia, 1)} % de ganancia</li>
      {#if viaje.es_nocturno}
        <li>{numero(viaje.recargo_nocturno_pct, 1)} % de recargo nocturno</li>
      {/if}
    </ul>

    {#if viaje.costos_adicionales.length > 0}
      <h3>Costos adicionales</h3>
      <ul>
        {#each viaje.costos_adicionales as adicional}
          <li>{adicional.concepto}: {pesos(adicional.monto)}</li>
        {/each}
      </ul>
    {/if}

    {#if viaje.notas}
      <h3>Notas</h3>
      <p class="notas-detalle">{viaje.notas}</p>
    {/if}
  </div>
</div>

<style>
  .detalle-caja {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    gap: 1.5rem;
  }

  @media (max-width: 900px) {
    .detalle-caja {
      grid-template-columns: 1fr;
    }
  }

  .detalle-lado h3 {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--texto-suave);
    margin: 0 0 0.3rem;
  }

  .detalle-lado h3:not(:first-child) {
    margin-top: 0.9rem;
  }

  .detalle-lado ul {
    margin: 0;
    padding-left: 1.1rem;
    font-size: 0.86rem;
    color: var(--texto);
    display: grid;
    gap: 0.15rem;
  }

  .notas-detalle {
    font-size: 0.86rem;
    color: var(--texto);
    white-space: pre-wrap;
    margin: 0;
  }
</style>
