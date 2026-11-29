//! Comandos de cálculo. Son deliberadamente delgados: solo delegan en
//! `ruta_core`, que es donde viven las fórmulas y los tests.

use ruta_core::{DesgloseCosto, EntradaCalculo, ErrorValidacion};

/// Calcula el desglose de la ruta.
///
/// En caso de datos inválidos devuelve la lista completa de errores para que la
/// UI marque cada campo. El frontend recibe `{ campo, mensaje }[]`.
#[tauri::command]
pub fn calcular_ruta(entrada: EntradaCalculo) -> Result<DesgloseCosto, Vec<ErrorValidacion>> {
    entrada.calcular()
}
