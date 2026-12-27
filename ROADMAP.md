# Roadmap de CheMol

La sección 1 describe el estado de partida; las casillas de la sección 2 indican qué ya se resolvió.

Estado de partida: v0.1.0 (diciembre de 2026).

CheMol se orienta principalmente a **investigación**, con **motor químico propio** y las dependencias mínimas.

CheMol ya cubre el dibujo 2D, las plantillas, los estilos editoriales y las propiedades en vivo. Lo que más lo limita hoy es la **confiabilidad**: algunas estructuras cambian de fórmula al importarse, la estereoquímica se pierde o se asigna mal, y las figuras exportadas no coinciden con el lienzo. Por eso el plan corrige primero los datos y las figuras, y después suma funciones.

| Versión | Objetivo | Resultado para quien lo usa |
|---|---|---|
| **0.1.x** | Corregir errores | Las fórmulas son correctas y no se pierde trabajo |
| **0.2** | Exportación fiel y edición básica | Lo que se ve es lo que se publica; hay copiar y pegar |
| **0.3** | Núcleo químico sólido | Aromaticidad, anillos y estereoquímica confiables |
| **0.4** | Interoperabilidad y reacciones | Intercambio con otros editores; esquemas con estequiometría |
| **0.5** | Productividad y análisis | Búsqueda, lotes, tablas y descriptores |
| **1.0** | Distribución estable | Instaladores, formato de archivo estable, documentación |

Tamaño relativo: **S** (cambio localizado), **M** (varios módulos), **L** (subsistema nuevo).

---

## 1. Problemas encontrados

`clippy` pasa sin advertencias y los 4 tests existentes pasan, pero esos tests casi no verifican química. «Probado» indica un caso ejecutado en una copia temporal del código; «lectura», un problema deducido del código sin ejecutarlo.

### Resultados químicos incorrectos

| # | Problema | Evidencia | Origen |
|---|---|---|---|
| Q1 | El import SMILES ignora los H entre corchetes | Probado: pirrol `c1cc[nH]c1` da C4H4N (correcto: C4H5N); indol e histidina también pierden un H; `[CH3]` da CH4 | `parse_bracket_atom` |
| Q2 | Los enlaces aromáticos cuentan 1,5 y se redondean | Probado: tiofeno da C4H5S (correcto: C4H4S); cafeína aromática da C8H13N4O2 (correcto: C8H10N4O2) | `implicit_hydrogens` |
| Q3 | La conversión a Kekulé trata cada anillo por separado | Probado: naftaleno e indol quedan con 2 átomos sobrevalentes | `set_aromaticity` |
| Q4 | R/S compara solo el número atómico vecino y desempata por orden de creación | Probado: la misma alanina da (S) o (R) según el orden en que se dibujó | `generate_stereo_descriptors` |
| Q5 | SMILES descarta `@`, `@@`, `/` y `\` | Probado: ambos enantiómeros de alanina se exportan iguales; también E/Z | `import_smiles`, `export_smiles` |
| Q6 | Los isótopos no usan masas reales | Probado: D2O da masa exacta 19,9949 (correcto: 20,0231) y peso 18,015 (correcto: 20,028) | `calculate_properties` |
| Q7 | El conteo de anillos falla en jaulas y macrociclos | Probado: cubano da 6 (correcto: 5); ciclododecano da 0 (correcto: 1) | `find_small_rings` |

### Pérdida de datos

| # | Problema | Evidencia | Origen |
|---|---|---|---|
| D1 | Guardar en `.mol` o `.xyz` escribe solo la página activa, pero marca todo el documento como guardado | Lectura | `perform_save` |
| D2 | Deshacer o rehacer después de guardar no marca cambios pendientes | Lectura | `undo`, `redo` |
| D3 | MOL pierde isótopos y radicales | Probado | `export_mol_v2000`, `import_mol_v2000` |
| D4 | Un archivo MOL V3000 se abre «con éxito» y con 0 átomos | Probado | `import_mol_v2000` |
| D5 | Un carácter no ASCII en la línea de conteos de un MOL provoca un pánico | Probado | `import_mol_v2000` |
| D6 | Con más de 999 átomos, el MOL declara 999 y escribe todos | Lectura | `export_mol_v2000` |
| D7 | El guardado sobrescribe el archivo directamente; no hay autoguardado ni recuperación | Lectura | `perform_save` |

### Figuras y edición

| # | Problema | Evidencia | Origen |
|---|---|---|---|
| F1 | El SVG dibuja las cuñas como líneas simples y omite cargas y flechas | Probado | `export_svg` |
| F2 | El SVG no escapa `<`, `>` ni `&`; una etiqueta con esos caracteres genera un archivo inválido | Probado | `export_svg` |
| F3 | Ni SVG ni PNG exportan flechas, signos +, corchetes de polímero u objetos de dibujo, ni los incluyen en el encuadre | Lectura (flecha en SVG, probado) | `export_svg`, `export_png` |
| F4 | El layout 2D falla en estructuras fusionadas o ramificadas | Probado: cafeína, 4 cruces de enlaces; atorvastatina, 7 | `layout_imported_atoms`, `clean_structure` |
| F5 | No se pueden copiar, cortar ni pegar estructuras | Lectura | `handle_shortcuts` |
| F6 | `Ctrl+Shift+Y` (agregar H explícitos) ejecuta Rehacer | Lectura: `Ctrl+Y` se evalúa antes | `handle_shortcuts` |
| F7 | Flechas, signos + y corchetes no se pueden seleccionar ni mover; los corchetes tampoco se pueden borrar con la goma | Lectura | `process_canvas_input` |

---

## 2. Versiones

### 0.1.x: correcciones urgentes

- [x] **S** Respetar los H explícitos en SMILES; agregar `explicit_h: Option<u8>` a `Atom` con `#[serde(default)]` (Q1)
- [x] **M** Calcular los H de átomos aromáticos a partir de una asignación Kekulé (Q2, Q3)
- [x] **S** Marcar R/S como «experimental» y no asignar nada en caso de empate, hasta tener CIP real (Q4)
- [x] **S** Avisar al importar o exportar un SMILES cuya estereoquímica se vaya a perder (Q5)
- [x] **S** Tabla de masas isotópicas (Q6)
- [x] **S** MOL: escribir y leer `M  ISO` y `M  RAD`; rechazar V3000 y más de 999 átomos con un mensaje claro; eliminar el pánico (D3 a D6)
- [x] **S** Avisar antes de guardar en un formato con pérdida y no marcar el documento como guardado (D1)
- [x] **S** Corregir el estado de cambios al deshacer y rehacer (D2)
- [x] **S** Guardado atómico: archivo temporal y luego renombrar (D7)
- [x] **S** Corregir `Ctrl+Shift+Y`; escapar texto en SVG (F6, F2)
- [x] **S** CI en GitHub Actions con `clippy` y `test`

Implementado en diciembre de 2026. Los tests están en `app/src/chemistry_tests.rs` y `app/src/app.rs`; la tabla de referencia, en `app/tests/data/`. Falta confirmar la primera ejecución de la CI.

**Criterio de cierre:** cada problema de esta lista tiene un test de regresión, y una tabla de al menos 50 moléculas conocidas verifica fórmula y masa.

### 0.2: figuras fieles y edición fluida

- [x] **L** Escena de dibujo única (líneas, polígonos, texto) que alimente el lienzo, SVG y PNG. Antes eran tres implementaciones separadas, y esa era la causa de F1 y F3
- [x] **M** Exportar PDF vectorial (con escritor propio) y PNG con DPI y fondo transparente
- [x] **M** Cortar, copiar, pegar y duplicar con `Ctrl+X/C/V/D` (F5)
- [x] **M** Pegar SMILES o MOL como estructura; copiar la figura como imagen
- [x] **M** Seleccionar, mover y borrar cualquier objeto; alinear y distribuir (F7)
- [x] **M** Autoguardado y recuperación tras un cierre inesperado (D7)
- [x] **S** Atajos sobre el átomo o enlace bajo el cursor (`N`, `O`, `1`, `2`, `3`)
- [x] **M** Dividir `app.rs` (6.826 líneas) en submódulos de `app/`: `commands`, `file_ops`, `menu_bar`, `panels`, `canvas_input`, `modals`, `widgets` y `tests`
- [ ] **M** Usar en el lienzo y en PNG la tipografía elegida en el estilo; hoy usan la de la interfaz
- [ ] **M** Incrustar las fuentes en el PDF, que algunas revistas exigen

**Criterio de cierre:** un documento de referencia con todos los tipos de objeto se exporta a SVG, PDF y PNG sin omitir ninguno.

### 0.3: núcleo químico confiable

- [x] **M** Grafo molecular separado del dibujo, con índice de adyacencia. Hoy `find_atom` y `neighbors` recorren listas completas
- [x] **M** Percepción de anillos SSSR (Q7)
- [x] **M** Modelo de aromaticidad documentado, con Kekulización por emparejamiento en sistemas fusionados (Q3)
- [x] **L** Estereoquímica: reglas CIP jerárquicas para R/S, E/Z, y lectura y escritura en SMILES (Q4, Q5)
- [x] **M** SMILES canónico (los átomos aromáticos ya se escriben en minúscula)
- [x] **L** Nuevo layout 2D: plantillas para sistemas de anillos, ángulos ideales y resolución de choques (F4)
- [x] **M** Panel de validación: valencia, carga, estereocentros sin definir y enlaces superpuestos, con acceso directo a cada problema
- [x] **S** Patrón isotópico simulado y aductos `[M+Na]+`, `[M+K]+`, `[M+NH4]+`

**Criterio de cierre:** importar, exportar y reimportar un conjunto amplio de moléculas conserva fórmula, conectividad y estereoquímica, comparado con valores de referencia externos guardados como datos de prueba.

**Quedan para más adelante:** reglas CIP 3 a 5, alenos y atropisómeros; lectura de estereoquímica en vistas 3D rotadas.

### 0.4: interoperabilidad y reacciones

- [ ] **L** Importar y luego exportar CDXML, el formato XML de ChemDraw
- [ ] **M** MOL/SDF V3000, conservando los campos de datos del SDF
- [ ] **M** Archivos RXN y SMILES de reacción, usando los números de mapeo que ya existen en el modelo
- [ ] **M** Reacción como objeto: reactivos, productos y condiciones reconocidos a partir de la flecha
- [ ] **M** Tabla de estequiometría: equivalentes, masa, moles, volumen y rendimiento, con verificación de balance
- [ ] **M** Flechas curvas de mecanismo (uno y dos electrones), ancladas a átomos y enlaces
- [ ] **S** Abreviaturas expandibles (Ph, Boc, Ts, OMe) que cuenten en la fórmula. Hoy una etiqueta personalizada anula los H implícitos y se calcula con el elemento de base

**Criterio de cierre:** un esquema de varios pasos se importa desde CDXML, se edita y se exporta sin pérdida de estructura.

### 0.5: productividad y análisis

- [ ] **L** Búsqueda por subestructura (SMARTS) y resaltado de coincidencias
- [ ] **M** Vista de tabla para SDF grandes: miniaturas, orden, filtros y exportación CSV
- [ ] **M** Modo de línea de comandos para convertir y renderizar por lotes, sin ventana
- [ ] **M** Descriptores: TPSA, donores y aceptores de H, enlaces rotables, logP estimado y reglas de Lipinski
- [ ] **M** Biblioteca de plantillas propias: guardar la selección, organizar e intercambiar
- [ ] **L** Vista 3D real con un campo de fuerzas publicado (por ejemplo, MMFF94), en reemplazo de la optimización aproximada actual

### 1.0: distribución estable

- [ ] **S** Compilación en macOS: `main.rs` usa `winit` sin declararlo como dependencia; agregar macOS a la CI
- [ ] **M** Paquetes para Linux, Windows y macOS, generados por CI
- [ ] **S** Número de versión en `.chemol.json` y migraciones. Conviene agregar el campo ya en 0.1.x
- [ ] **S** Carpeta de preferencias correcta en Windows; hoy depende de `HOME` o `XDG_CONFIG_HOME`
- [ ] **S** Mejorar los diálogos de archivo actuales: filtros por formato y confirmación de sobrescritura en todos los sistemas
- [ ] **M** Interfaz en español e inglés, navegación por teclado y escala de texto
- [ ] **M** Manual de usuario y documentación de los métodos de cálculo

### Ideas para después de 1.0

Se evaluarán según el uso real: nombre IUPAC a partir de la estructura, predicción de RMN, reconocimiento de estructuras en imágenes, péptidos y oligonucleótidos (HELM), versión web (WASM) y complementos.

Dos funciones útiles para investigación quedan aquí porque exigen dependencias nuevas: **InChI/InChIKey** (en la práctica requiere la biblioteca oficial) y la **consulta a PubChem y ChEMBL** (requiere un cliente HTTPS y envía la estructura a un servicio externo). Si se incorporan, deberían ser opcionales al compilar.

---

## 3. Orden recomendado

1. **Tabla de moléculas de prueba y CI.** Sin eso, no se puede saber si una corrección química rompe otra.
2. **Q1, Q2 y Q3 juntos.** Comparten la misma causa: falta una asignación de enlaces e hidrógenos coherente.
3. **D1 y D2.** Son cambios pequeños que evitan perder trabajo.
4. **Escena de dibujo única.** Va antes del PDF y de las flechas curvas; si no, cada objeto nuevo se programa tres veces.
5. **Grafo molecular y CIP.** Van antes de SMARTS y SMILES canónico, que dependen de ellos.

## 4. Decisiones

**Tomadas**

- **Público principal:** investigación. Tienen prioridad la exactitud, las figuras para publicar y el intercambio de archivos.
- **Motor químico propio.** No se integra RDKit ni otra biblioteca química. Los valores de referencia se guardan como datos de prueba.
- **Dependencias mínimas.** Cada dependencia nueva requiere una justificación.
- **Documentación propia.** `app/DESIGN.md` describe las reglas de CheMol y su fundamento.

**Pendientes**

- **Catálogo de plantillas y valores por defecto.** Revisar las categorías, los niveles de zoom y los límites de entrada según las necesidades de investigación.

## 5. Reglas para cada entrega

- Todo cambio químico incluye un test con un valor de referencia externo.
- Ningún formato pierde datos en silencio: los conserva o avisa.
- Los valores aproximados siguen marcados como estimados.
- Los archivos `.chemol.json` y `.molsketch.json` anteriores siguen abriéndose.
- `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan antes de cada commit.
