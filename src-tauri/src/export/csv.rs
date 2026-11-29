//! Exportación del historial a CSV.

use ruta_core::Viaje;

const CABECERAS: [&str; 22] = [
    "fecha",
    "origen",
    "destino",
    "distancia_km",
    "precio_combustible_l",
    "rendimiento_km_l",
    "litros",
    "horas_conduccion",
    "tarifa_hora",
    "porcentaje_ganancia",
    "es_nocturno",
    "recargo_nocturno_pct",
    "costo_combustible",
    "costo_conduccion",
    "costos_adicionales",
    "costo_total",
    "ganancia",
    "recargo_nocturno",
    "precio_final",
    "vehiculo_id",
    "notas",
    "creado_en",
];

/// Genera el CSV del historial.
///
/// - Separador `;` y BOM UTF-8: así Excel en español abre los acentos y las
///   columnas correctamente con doble clic.
/// - Los decimales van sin separador de miles para no romper el parseo.
/// - Los costos adicionales se aplanan como `Concepto: monto | …`.
pub fn historial(viajes: &[Viaje]) -> Result<Vec<u8>, String> {
    let mut escritor = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(vec![0xEF, 0xBB, 0xBF]);

    escritor
        .write_record(CABECERAS)
        .map_err(|e| format!("no se pudo escribir la cabecera: {e}"))?;

    for viaje in viajes {
        let adicionales = viaje
            .costos_adicionales
            .iter()
            .map(|costo| format!("{}: {}", costo.concepto, costo.monto))
            .collect::<Vec<_>>()
            .join(" | ");

        let fila = [
            viaje.fecha.as_str(),
            viaje.origen.as_str(),
            viaje.destino.as_str(),
            &viaje.distancia_km.to_string(),
            &viaje.precio_combustible_l.to_string(),
            &viaje.rendimiento_km_l.to_string(),
            &viaje.litros.to_string(),
            &viaje.horas_conduccion.to_string(),
            &viaje.tarifa_hora.to_string(),
            &viaje.porcentaje_ganancia.to_string(),
            if viaje.es_nocturno { "Sí" } else { "No" },
            &viaje.recargo_nocturno_pct.to_string(),
            &viaje.costo_combustible.to_string(),
            &viaje.costo_conduccion.to_string(),
            &adicionales,
            &viaje.costo_total.to_string(),
            &viaje.ganancia.to_string(),
            &viaje.recargo_nocturno.to_string(),
            &viaje.precio_final.to_string(),
            &viaje
                .vehiculo_id
                .map(|id| id.to_string())
                .unwrap_or_default(),
            viaje.notas.as_str(),
            viaje.created_at.as_str(),
        ];
        escritor
            .write_record(fila)
            .map_err(|e| format!("no se pudo escribir una fila: {e}"))?;
    }

    escritor
        .flush()
        .map_err(|e| format!("no se pudo terminar el CSV: {e}"))?;
    escritor
        .into_inner()
        .map_err(|error| format!("no se pudo cerrar el CSV: {}", error.into_error()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use ruta_core::CostoAdicional;
    use std::str::FromStr;

    fn d(valor: &str) -> Decimal {
        Decimal::from_str(valor).unwrap()
    }

    fn viaje() -> Viaje {
        Viaje {
            id: Some(1),
            fecha: "2026-11-29".into(),
            origen: "Santiago".into(),
            destino: "Valparaíso".into(),
            vehiculo_id: Some(3),
            distancia_km: d("120"),
            litros: d("10"),
            costo_total: d("34000"),
            ganancia: d("5100"),
            recargo_nocturno: d("7820"),
            precio_final: d("46920"),
            es_nocturno: true,
            costos_adicionales: vec![CostoAdicional::nuevo("Peaje", d("2000"))],
            notas: "Carga; frágil \"x\"".into(),
            created_at: "2026-11-29T12:00:00Z".into(),
            ..Default::default()
        }
    }

    #[test]
    fn empieza_con_bom_y_usa_punto_y_coma() {
        let bytes = historial(&[viaje()]).unwrap();

        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let texto = String::from_utf8(bytes).unwrap();
        let primera_linea = texto.lines().next().unwrap().trim_start_matches('\u{feff}');
        assert!(primera_linea.starts_with("fecha;origen;destino;"));
        assert!(primera_linea.contains("precio_final"));
    }

    #[test]
    fn escribe_los_valores_y_escapa_caracteres_especiales() {
        let bytes = historial(&[viaje()]).unwrap();
        let texto = String::from_utf8(bytes).unwrap();
        let filas: Vec<&str> = texto.lines().collect();

        assert_eq!(filas.len(), 2);
        let campos: Vec<&str> = filas[1].split(';').collect();
        assert_eq!(campos[0], "2026-11-29");
        assert_eq!(campos[1], "Santiago");
        assert_eq!(campos[2], "Valparaíso");
        assert_eq!(campos[3], "120");
        assert_eq!(campos[6], "10");
        assert_eq!(campos[10], "Sí");
        assert_eq!(campos[14], "Peaje: 2000");
        assert_eq!(campos[18], "46920");
        assert_eq!(campos[19], "3");

        // El campo con `;` y comillas viaja entre comillas y con comillas dobles.
        assert!(texto.contains("\"Carga; frágil \"\"x\"\"\""));
    }

    #[test]
    fn un_historial_vacio_solo_tiene_cabecera() {
        let bytes = historial(&[]).unwrap();
        let texto = String::from_utf8(bytes).unwrap();
        assert_eq!(texto.lines().count(), 1);
    }
}
