<script lang="ts">
  import { numero, pesos } from './formato'
  import type { DesgloseCosto } from './ipc'

  let { desglose }: { desglose: DesgloseCosto } = $props()
</script>

<dl class="desglose">
  <div>
    <dt>Combustible ({numero(desglose.litros, 2)} L)</dt>
    <dd>{pesos(desglose.costo_combustible)}</dd>
  </div>
  <div>
    <dt>Conducción</dt>
    <dd>{pesos(desglose.costo_conduccion)}</dd>
  </div>
  {#if desglose.costos_adicionales_total > 0}
    <div>
      <dt>Costos adicionales</dt>
      <dd>{pesos(desglose.costos_adicionales_total)}</dd>
    </div>
  {/if}

  <div class="subtotal">
    <dt>Costo total</dt>
    <dd>{pesos(desglose.costo_total)}</dd>
  </div>

  <div>
    <dt>Ganancia ({numero(desglose.porcentaje_ganancia, 1)} %)</dt>
    <dd>{pesos(desglose.ganancia)}</dd>
  </div>
  <div>
    <dt>Precio al cliente</dt>
    <dd>{pesos(desglose.precio_cliente)}</dd>
  </div>
  {#if desglose.es_nocturno}
    <div>
      <dt>Recargo nocturno ({numero(desglose.recargo_nocturno_pct, 1)} %)</dt>
      <dd>{pesos(desglose.recargo_nocturno)}</dd>
    </div>
  {/if}

  <div class="total">
    <dt>Precio final</dt>
    <dd>{pesos(desglose.precio_final)}</dd>
  </div>
</dl>

<style>
  .desglose {
    display: grid;
    gap: 0.15rem;
    margin: 0;
  }

  .desglose div {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.42rem 0.25rem;
    border-bottom: 1px dashed #ebeff3;
    font-size: 0.94rem;
  }

  .desglose dt {
    color: var(--texto-suave);
  }

  .desglose dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
    font-weight: 550;
    white-space: nowrap;
  }

  .desglose .subtotal {
    border-bottom: 1px solid var(--borde);
  }

  .desglose .subtotal dt,
  .desglose .subtotal dd {
    color: var(--texto);
    font-weight: 600;
  }

  .desglose .total {
    border-bottom: 0;
    background: var(--acento-suave);
    border-radius: 8px;
    margin-top: 0.4rem;
    padding: 0.6rem 0.7rem;
  }

  .desglose .total dt {
    color: var(--acento);
    font-weight: 650;
  }

  .desglose .total dd {
    color: var(--acento);
    font-size: 1.1rem;
    font-weight: 700;
  }
</style>
