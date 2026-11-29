<script lang="ts">
  interface Props {
    id: string
    etiqueta: string
    valor: string
    sufijo?: string
    ayuda?: string
    error?: string
    minimo?: number
  }

  let {
    id,
    etiqueta,
    valor = $bindable(''),
    sufijo,
    ayuda,
    error,
    minimo = 0,
  }: Props = $props()
</script>

<div class="campo" class:invalido={!!error}>
  <label for={id}>{etiqueta}</label>
  <div class="control">
    <input
      {id}
      type="number"
      min={minimo}
      step="any"
      inputmode="decimal"
      value={valor}
      aria-invalid={!!error}
      aria-describedby={error ? `${id}-error` : ayuda ? `${id}-ayuda` : undefined}
      oninput={(evento) => (valor = evento.currentTarget.value)}
    />
    {#if sufijo}<span class="sufijo">{sufijo}</span>{/if}
  </div>
  {#if error}
    <p class="error" id={`${id}-error`}>{error}</p>
  {:else if ayuda}
    <p class="ayuda" id={`${id}-ayuda`}>{ayuda}</p>
  {/if}
</div>

<style>
  .campo {
    display: flex;
    flex-direction: column;
    gap: 0.32rem;
  }

  label {
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--texto-suave);
    letter-spacing: 0.01em;
  }

  .control {
    display: flex;
    align-items: stretch;
    border: 1px solid var(--borde);
    border-radius: 8px;
    background: #fff;
    transition: border-color 120ms ease, box-shadow 120ms ease;
  }

  .control:focus-within {
    border-color: var(--acento);
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .invalido .control {
    border-color: #d92d20;
  }

  .invalido .control:focus-within {
    box-shadow: 0 0 0 3px rgb(217 45 32 / 12%);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    padding: 0.55rem 0.7rem;
    font: inherit;
    font-variant-numeric: tabular-nums;
    color: var(--texto);
    outline: none;
  }

  /* Oculta las flechas del input numérico: se ve más limpio en un formulario */
  input::-webkit-outer-spin-button,
  input::-webkit-inner-spin-button {
    appearance: none;
    margin: 0;
  }

  input[type='number'] {
    appearance: textfield;
  }

  .sufijo {
    display: grid;
    place-items: center;
    padding: 0 0.65rem;
    font-size: 0.84rem;
    color: var(--texto-suave);
    border-left: 1px solid var(--borde);
    background: #f8fafb;
    border-radius: 0 8px 8px 0;
  }

  .error,
  .ayuda {
    font-size: 0.8rem;
    margin: 0;
  }

  .error {
    color: var(--peligro);
    font-weight: 550;
  }

  .ayuda {
    color: #7c8a97;
  }
</style>
