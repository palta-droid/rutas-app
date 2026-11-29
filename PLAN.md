# Plan — Rutas App (Rust, escritorio + SQLite)

## 1. Visión general
Aplicación de escritorio para calcular el costo de rutas y registrar un historial de viajes, guardando una **foto (snapshot)** de todas las variables usadas en el momento de crear cada viaje, de modo que el registro siga siendo fiel aunque después cambien precios o configuraciones.

## 2. Stack tecnológico recomendado

| Capa | Tecnología | Motivo |
|---|---|---|
| Lenguaje | Rust | Tu elección, ideal para lógica de negocio segura y testeable |
| Escritorio | **Tauri 2.x** | GUI nativa con backend 100% Rust + frontend web |
| Frontend | Svelte o React + una lib de gráficos | Reportes y tablas fáciles de construir |
| Base de datos | SQLite | Un solo archivo local, robusto, sin servidor |
| Acceso a BD | `rusqlite` (o `sqlx`) | Maduro y rápido |
| Exportación | `csv` + `printpdf` | CSV para datos, PDF para reportes |
| Serialización | `serde` + `serde_json` | Comunicación frontend ↔ backend |

> Alternativa más "puro Rust": **egui** para la interfaz. La mantengo como opción B si prefieres evitar todo HTML/JS, pero Tauri da mejor resultado visual para reportes/gráficos.

---

## 3. Modelo de dominio y variables

### Variables de entrada
1. **Distancia** (km)
2. **Valor de bencina** (precio por litro)
3. **Consumo del vehículo** (km/L *o* L/100km — decidir uno, recomendado km/L)
4. **Horas de conducción** (o distancia + velocidad media para calcularlas)
5. **Valor hora de conducción** (tarifa por hora)
6. **Porcentaje de ganancia**
7. **Recargo nocturno** (% aplicado al precio final al cliente)
8. *(Extensible)* **Costos adicionales**: peajes, estacionamiento, etc.

### Fórmulas (lógica central)
```
litros            = distancia / rendimiento_kmL
costo_combustible = litros × precio_litro
costo_conduccion  = horas × tarifa_hora
costo_total       = costo_combustible + costo_conduccion + costos_adicionales
ganancia          = costo_total × %ganancia
precio_cliente    = costo_total + ganancia
precio_final      = precio_cliente × (1 + %recargo_nocturno)
```
> **Punto a confirmar:** el recargo nocturno lo aplico sobre el precio final al cliente (como indicaste). Queda anotado para validar el orden exacto (¿sobre costo, o sobre precio con ganancia?).

---

## 4. Estructura del proyecto

```
rutas-app/
├─ src-tauri/            # Backend Rust (Tauri)
│  ├─ src/
│  │  ├─ core/           # LÓGICA PURA: cálculos, tipos, validaciones (sin I/O)
│  │  ├─ db/             # SQLite: conexión, migraciones, repositorios
│  │  ├─ commands/       # Comandos Tauri expuestos al frontend
│  │  └─ export/         # CSV y PDF
│  ├─ migrations/        # Esquema de BD versionado
│  └─ Cargo.toml
├─ src/                  # Frontend (Svelte/React)
├─ tests/                # Tests de integración
└─ tauri.conf.json
```
Separar `core/` (cálculo puro, sin base de datos) es clave: ahí viven las funciones de costo, que serán las más fáciles de testear.

---

## 5. Modelo de datos (SQLite)

- **`vehiculos`** — perfil de vehículo con valores por defecto:
  `id, nombre, rendimiento_km_l, tarifa_hora, porcentaje_ganancia, recargo_nocturno_pct, activo`

- **`viajes`** — snapshot completo de cada viaje (los valores usados se congelan aquí):
  `id, fecha, origen, destino, distancia_km, precio_combustible_l, rendimiento_km_l, horas_conduccion, tarifa_hora, porcentaje_ganancia, recargo_nocturno_pct, es_nocturno, costo_combustible, costo_conduccion, costo_total, precio_final, notas, created_at`

- **`viajes_costos_adicionales`** — costos extra por viaje:
  `id, viaje_id, concepto, monto`

- **`configuracion`** — pares clave/valor para defaults globales (precio bencina actual, moneda, % recargo por defecto).

> Al guardar cada `viaje` con los **valores numéricos reales** usados (no solo la referencia al vehículo), el historial sigue siendo correcto aunque edites el vehículo después.

---

## 6. Funcionalidades (MVP completo)

1. **Calculadora de ruta** — formulario con todas las variables y resultado en vivo.
2. **Guardar viaje** — registra el cálculo completo en el historial.
3. **Historial de viajes** — tabla consultable con filtros (fecha, origen/destino).
4. **Perfiles de vehículo** — crear/editar y precargar valores por defecto.
5. **Configuración** — precio de bencina por defecto, % ganancia, recargo nocturno, moneda (CLP).
6. **Reportes** — resumen mensual/anual: km totales, costo, ganancia, nº viajes.
7. **Exportación** — historial a CSV y reporte a PDF.

---

## 7. Detalles a definir antes de programar (decisiones pendientes)

- **Unidad de consumo**: km/L vs L/100km.
- **Cómo se determina "nocturno"**: checkbox manual o por hora del viaje.
- **Horas de conducción**: las ingresa el usuario o se calculan con velocidad media.
- **Moneda/precisión**: CLP (sin decimales) — usar decimal de precisión fija en los cálculos internos.
- **IVA**: ¿el precio final debe incluir o excluir IVA? (no lo mencionaste, queda como pregunta abierta).

---

## 8. Plan de trabajo por fases

| Fase | Entregable | Criterio de salida |
|---|---|---|
| **1. Base** | Proyecto Tauri + Rust funcionando, estructura de carpetas, `cargo` + CI básico | App abre una ventana |
| **2. Core de cálculo** | Módulo `core/` con tipos y funciones de costo | Tests unitarios de fórmulas en verde |
| **3. Persistencia** | Migraciones SQLite + repositorios | Crear/leer viajes y vehículos |
| **4. UI de cálculo** | Formulario + resultado en vivo conectado al backend | Calcular y ver desglose |
| **5. Registro e historial** | Guardar viaje + tabla con filtros | Guardar y re-listar viajes |
| **6. Vehículos y configuración** | CRUD de vehículos + pantalla de settings | Precargar defaults |
| **7. Reportes y export** | Resumen + export CSV/PDF | Descargar CSV y PDF |
| **8. Pulido** | Validaciones, redondeo, empaquetado (instalador) | Build de release instalable |

**Orden de riesgo:** las fases 1–3 eliminan la incertidumbre técnica temprano (GUI + BD + cálculo); después solo queda ensamblar pantallas.

---

## 9. Testing

- **Unit tests** para todas las fórmulas de costo (fase 2), incluyendo casos límite (0 km, consumo 0, recargo 0%, etc.).
- **Integration tests** para repositorios SQLite (fase 3) usando una BD en memoria.
- Validación de redondeo monetario para evitar errores de centavos/pesos.

---

## Próximo paso
Cuando se dé luz verde, se arranca con la **Fase 1** (estructura base del proyecto).
