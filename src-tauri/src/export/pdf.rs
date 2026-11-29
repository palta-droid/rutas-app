//! Reporte PDF (A4) con printpdf y las fuentes estándar (sin embeber).
//!
//! Se dibuja a mano: cabecera, tarjetas de resumen, detalle del período y tabla
//! por mes. Si hay más meses que filas, se agregan páginas de continuación.

use printpdf::*;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use ruta_core::{ResumenMes, Totales};

const ANCHO: f32 = 210.0;
const ALTO: f32 = 297.0;
const MARGEN: f32 = 18.0;

const FILAS_PRIMERA_PAGINA: usize = 16;
const FILAS_CONTINUACION: usize = 36;

const TINTA: (f32, f32, f32) = (0.09, 0.13, 0.17);
const GRIS: (f32, f32, f32) = (0.40, 0.46, 0.52);
const ACENTO: (f32, f32, f32) = (0.06, 0.46, 0.43);
const FONDO_SUAVE: (f32, f32, f32) = (0.94, 0.97, 0.96);
const BLANCO: (f32, f32, f32) = (1.0, 1.0, 1.0);

pub struct DatosReporte<'a> {
    pub desde: Option<&'a str>,
    pub hasta: Option<&'a str>,
    pub total: &'a Totales,
    pub meses: &'a [ResumenMes],
}

pub fn reporte(datos: &DatosReporte<'_>) -> Vec<u8> {
    let mut paginas = vec![pagina_principal(datos)];

    let mut indice = FILAS_PRIMERA_PAGINA.min(datos.meses.len());
    while indice < datos.meses.len() {
        let fin = (indice + FILAS_CONTINUACION).min(datos.meses.len());
        let numero = paginas.len() + 1;
        paginas.push(pagina_continuacion(&datos.meses[indice..fin], numero));
        indice = fin;
    }

    let mut documento = PdfDocument::new("Reporte de rutas");
    documento.with_pages(paginas);
    documento.save(&PdfSaveOptions::default(), &mut Vec::new())
}

fn pagina_principal(datos: &DatosReporte<'_>) -> PdfPage {
    let mut ops = Vec::new();
    cabecera(&mut ops, &texto_periodo(datos), 1);

    // Tarjetas de resumen
    let tarjetas = [
        ("FACTURADO", pesos(datos.total.facturado)),
        ("COSTOS", pesos(datos.total.costo_total)),
        ("GANANCIA", pesos(datos.total.ganancia)),
        ("VIAJES", datos.total.viajes.to_string()),
    ];
    for (i, (etiqueta, valor)) in tarjetas.iter().enumerate() {
        let x = MARGEN + i as f32 * 44.0;
        rect(&mut ops, x, 248.0, 42.0, 24.0, FONDO_SUAVE);
        texto(&mut ops, x + 3.0, 265.0, 7.0, etiqueta, true, GRIS);
        texto(&mut ops, x + 3.0, 255.0, 12.0, valor, true, TINTA);
    }

    let derivados = match (datos.total.costo_por_km, datos.total.precio_por_km) {
        (Some(costo_km), Some(precio_km)) => format!(
            "Distancia: {} km    Combustible: {} L    Costo/km: {}    Precio/km: {}",
            decimal(datos.total.distancia_km, 1),
            decimal(datos.total.litros, 1),
            pesos(costo_km),
            pesos(precio_km)
        ),
        _ => "Sin distancia registrada en el período.".to_string(),
    };
    texto(&mut ops, MARGEN, 240.0, 8.5, &derivados, false, GRIS);

    // Detalle
    texto(
        &mut ops,
        MARGEN,
        226.0,
        11.0,
        "Detalle del período",
        true,
        TINTA,
    );

    if datos.total.viajes == 0 {
        texto(
            &mut ops,
            MARGEN,
            210.0,
            9.5,
            "No hay viajes en el período seleccionado.",
            false,
            GRIS,
        );
    } else {
        let filas = [
            (
                "Distancia total",
                format!("{} km", decimal(datos.total.distancia_km, 1)),
            ),
            (
                "Combustible consumido",
                format!("{} L", decimal(datos.total.litros, 1)),
            ),
            ("Costo total", pesos(datos.total.costo_total)),
            ("Ganancia", pesos(datos.total.ganancia)),
            ("Recargo nocturno", pesos(datos.total.recargo_nocturno)),
            ("Facturado (precio final)", pesos(datos.total.facturado)),
            (
                "Promedio por viaje",
                datos
                    .total
                    .promedio_por_viaje
                    .map(pesos)
                    .unwrap_or_else(|| "—".to_string()),
            ),
            (
                "Precio por kilómetro",
                datos
                    .total
                    .precio_por_km
                    .map(pesos)
                    .unwrap_or_else(|| "—".to_string()),
            ),
        ];

        let mut y = 217.0;
        for (etiqueta, valor) in filas {
            texto(&mut ops, MARGEN + 2.0, y, 9.0, etiqueta, false, GRIS);
            texto(&mut ops, 120.0, y, 9.0, &valor, true, TINTA);
            y -= 6.5;
        }
    }

    if !datos.meses.is_empty() {
        texto(
            &mut ops,
            MARGEN,
            158.0,
            11.0,
            "Resumen por mes",
            true,
            TINTA,
        );
        encabezado_tabla(&mut ops, 149.0);
        let filas = datos.meses.iter().take(FILAS_PRIMERA_PAGINA);
        dibujar_meses(&mut ops, filas, 142.0);
    }

    pie(&mut ops);
    PdfPage::new(Mm(ANCHO), Mm(ALTO), ops)
}

fn pagina_continuacion(meses: &[ResumenMes], numero: usize) -> PdfPage {
    let mut ops = Vec::new();
    cabecera(&mut ops, "Resumen por mes (continuación)", numero);
    encabezado_tabla(&mut ops, 268.0);
    dibujar_meses(&mut ops, meses.iter(), 261.0);
    pie(&mut ops);
    PdfPage::new(Mm(ANCHO), Mm(ALTO), ops)
}

fn dibujar_meses<'a>(ops: &mut Vec<Op>, meses: impl Iterator<Item = &'a ResumenMes>, mut y: f32) {
    for mes in meses {
        texto(ops, MARGEN + 2.0, y, 8.5, &mes.periodo, false, TINTA);
        texto(
            ops,
            62.0,
            y,
            8.5,
            &mes.totales.viajes.to_string(),
            false,
            TINTA,
        );
        texto(
            ops,
            85.0,
            y,
            8.5,
            &decimal(mes.totales.distancia_km, 1),
            false,
            TINTA,
        );
        texto(
            ops,
            112.0,
            y,
            8.5,
            &pesos(mes.totales.costo_total),
            false,
            TINTA,
        );
        texto(
            ops,
            140.0,
            y,
            8.5,
            &pesos(mes.totales.ganancia),
            false,
            TINTA,
        );
        texto(
            ops,
            165.0,
            y,
            8.5,
            &pesos(mes.totales.facturado),
            true,
            TINTA,
        );
        y -= 6.0;
    }
}

fn encabezado_tabla(ops: &mut Vec<Op>, y: f32) {
    for (x, etiqueta) in [
        (20.0, "PERIODO"),
        (62.0, "VIAJES"),
        (85.0, "KM"),
        (112.0, "COSTO"),
        (140.0, "GANANCIA"),
        (165.0, "FACTURADO"),
    ] {
        texto(ops, x, y, 7.0, etiqueta, true, GRIS);
    }
}

fn cabecera(ops: &mut Vec<Op>, subtitulo: &str, pagina: usize) {
    rect(ops, 0.0, 277.0, ANCHO, 20.0, ACENTO);
    texto(ops, MARGEN, 286.0, 15.0, "Reporte de rutas", true, BLANCO);
    texto(ops, MARGEN, 281.0, 8.5, subtitulo, false, BLANCO);
    texto(
        ops,
        178.0,
        281.0,
        8.0,
        &format!("Página {pagina}"),
        false,
        BLANCO,
    );
}

fn pie(ops: &mut Vec<Op>) {
    texto(
        ops,
        MARGEN,
        10.0,
        7.0,
        "Rutas App · generado desde el historial local",
        false,
        GRIS,
    );
}

fn texto(
    ops: &mut Vec<Op>,
    x: f32,
    y: f32,
    tam: f32,
    contenido: &str,
    negrita: bool,
    color: (f32, f32, f32),
) {
    if contenido.is_empty() {
        return;
    }
    ops.push(Op::SetFillColor {
        col: Color::Rgb(Rgb::new(color.0, color.1, color.2, None)),
    });
    ops.push(Op::StartTextSection);
    ops.push(Op::SetTextCursor {
        pos: Point::new(Mm(x), Mm(y)),
    });
    ops.push(Op::SetFont {
        font: PdfFontHandle::Builtin(if negrita {
            BuiltinFont::HelveticaBold
        } else {
            BuiltinFont::Helvetica
        }),
        size: Pt(tam),
    });
    ops.push(Op::ShowText {
        items: vec![TextItem::Text(contenido.to_string())],
    });
    ops.push(Op::EndTextSection);
}

fn rect(ops: &mut Vec<Op>, x: f32, y: f32, ancho: f32, alto: f32, color: (f32, f32, f32)) {
    ops.push(Op::SetFillColor {
        col: Color::Rgb(Rgb::new(color.0, color.1, color.2, None)),
    });
    ops.push(Op::DrawRectangle {
        rectangle: Rect {
            x: Mm(x).into(),
            y: Mm(y).into(),
            width: Mm(ancho).into(),
            height: Mm(alto).into(),
            mode: Some(PaintMode::Fill),
            winding_order: Some(WindingOrder::NonZero),
        },
    });
}

fn texto_periodo(datos: &DatosReporte<'_>) -> String {
    match (datos.desde, datos.hasta) {
        (Some(desde), Some(hasta)) => format!("Del {desde} al {hasta}"),
        (Some(desde), None) => format!("Desde {desde}"),
        (None, Some(hasta)) => format!("Hasta {hasta}"),
        (None, None) => "Todo el historial".to_string(),
    }
}

/// Formatea CLP con separador de miles (`$1.234.567`).
fn pesos(valor: Decimal) -> String {
    let entero = valor.round().to_i64().unwrap_or(0);
    let signo = if entero < 0 { "-" } else { "" };
    let digitos = entero.abs().to_string();
    let mut salida = String::with_capacity(digitos.len() + digitos.len() / 3);
    for (i, digito) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            salida.push('.');
        }
        salida.push(digito);
    }
    format!("{signo}${salida}")
}

fn decimal(valor: Decimal, decimales: u32) -> String {
    valor.round_dp(decimales).to_string().replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use ruta_core::reportes::{por_mes, resumir};
    use ruta_core::Viaje;
    use std::str::FromStr;

    fn d(valor: &str) -> Decimal {
        Decimal::from_str(valor).unwrap()
    }

    fn viaje(fecha: &str) -> Viaje {
        Viaje {
            fecha: fecha.into(),
            origen: "Santiago".into(),
            destino: "Valparaíso".into(),
            distancia_km: d("120"),
            litros: d("10"),
            costo_total: d("34000"),
            ganancia: d("5100"),
            precio_final: d("46920"),
            ..Default::default()
        }
    }

    #[test]
    fn genera_un_pdf_valido_de_una_pagina() {
        let viajes = vec![viaje("2026-11-29"), viaje("2026-11-15")];
        let total = resumir(&viajes);
        let meses = por_mes(&viajes);
        let datos = DatosReporte {
            desde: Some("2026-01-01"),
            hasta: Some("2026-12-31"),
            total: &total,
            meses: &meses,
        };

        let bytes = reporte(&datos);
        std::fs::write("/tmp/opencode/reporte-muestra.pdf", &bytes).unwrap();

        assert!(bytes.starts_with(b"%PDF"));
        let mut avisos = Vec::new();
        let documento = PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut avisos)
            .expect("el PDF generado debe poder releerse");
        assert_eq!(documento.page_count(), 1);
    }

    #[test]
    fn agrega_paginas_cuando_hay_muchos_meses() {
        let mut viajes = Vec::new();
        for anio in 2024..=2025 {
            for mes in 1..=12 {
                viajes.push(viaje(&format!("{anio}-{mes:02}-10")));
            }
        }
        let total = resumir(&viajes);
        let meses = por_mes(&viajes);
        let datos = DatosReporte {
            desde: Some("2026-01-01"),
            hasta: Some("2026-12-31"),
            total: &total,
            meses: &meses,
        };

        let bytes = reporte(&datos);
        let documento =
            PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut Vec::new()).unwrap();

        assert_eq!(documento.page_count(), 2);
    }

    #[test]
    fn un_periodo_vacio_tambien_genera_pdf() {
        let viajes: Vec<Viaje> = Vec::new();
        let total = resumir(&viajes);
        let meses = por_mes(&viajes);
        let datos = DatosReporte {
            desde: None,
            hasta: None,
            total: &total,
            meses: &meses,
        };
        let bytes = reporte(&datos);

        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 500);
    }

    #[test]
    fn formatea_montos_y_decimales() {
        assert_eq!(pesos(d("1234567")), "$1.234.567");
        assert_eq!(pesos(d("0")), "$0");
        assert_eq!(pesos(d("-1500")), "-$1.500");
        assert_eq!(decimal(d("1234.567"), 1), "1234,6");
    }
}
