// Conversión entre los inputs de texto y los números que viajan al backend.

/** Parsea un input numérico; vacío o inválido → 0. Acepta coma decimal. */
export function numeroDeTexto(texto: string): number {
  const limpio = texto.replace(',', '.').trim()
  if (limpio === '') return 0
  const valor = Number(limpio)
  return Number.isFinite(valor) ? valor : 0
}

/** Número → texto para precargar un input. `null`/`undefined` → ''. */
export function textoDeNumero(valor: number | null | undefined): string {
  if (valor === null || valor === undefined || Number.isNaN(valor)) return ''
  return String(valor)
}
