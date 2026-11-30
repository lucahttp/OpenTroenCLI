# Avisos de terceros y política de contenido

Este documento define qué contiene OpenTroenCLI, qué material de terceros se
reconoce, y — lo más importante — **qué material deliberadamente NO se
distribuye** en este repositorio.

---

## 1. Política de exclusión (prevención de DMCA)

OpenTroenCLI es una **reimplementación independiente** del comportamiento de
diagnóstico de la familia de herramientas PSA (Lexia 3 / PP2000 / Diagbox).
Para evitar cualquier riesgo de infracción de copyright o notificación DMCA,
**este repositorio no contiene, no enlaza y no distribuye**:

| Material excluido | Motivo |
|---|---|
| Binarios, instaladores o ficheros de las suites comerciales originales | Software propietario de terceros |
| Datos extraídos de bases de datos OEM (DTC "FDB", perfiles de zona, catálogos) | Derivados de software propietario |
| Drivers propietarios (`VCommUSB.sys` y similares) o sus INF originales | Firmware/driver de terceros |
| Certificados o catálogos de firma extraídos de paquetes de terceros | Material de firma ajeno |
| Marca, logotipos o textos copiados de la documentación original | Propiedad intelectual de PSA/ACTIA |

Estos ficheros pueden existir en máquinas de desarrollo para análisis estático,
pero están excluidos por `.gitignore` y **nunca se commitean**.

El material original se utiliza (localmente) solo como referencia para análisis
estático de comportamiento; no se ejecuta ni se redistribuye ningún binario
original en el contexto de este proyecto.

---

## 2. Terceros con código o datos reconocidos

### 2.1 PyPSADiag

- **Proyecto**: <https://github.com/ludwig-v/PyPSADiag> (organización upstream;
  también mpostema09)
- **Licencia**: GNU GPL v2 **or later** (`LICENSE.txt` de PyPSADiag)
- **Qué se usó**:
  - El algoritmo PSA de **seed/key (servicio 0x27)** está implementado en
    `crates/psadiag-proto/src/seedkey.rs`. El procedimiento y los **vectores de
    prueba** se verificaron contra la implementación de referencia de PyPSADiag
    (comentarios `# Verified test vectors (from PyPSADiag reference implementation)`).
  - Conocimiento de protocolo (secuencias UDS/KWP, DTC, zonas, flash)
    contrastado con el comportamiento documentado por PyPSADiag.
- **Cumplimiento**: como PyPSADiag es GPL-2-or-later y se lo trató bajo GPL-3
  (compatible según la cláusula "or later"), este proyecto se publica bajo
  **AGPL-3.0-or-later**, que es compatible con GPL-3 por la sección 13 de
  ambas licencias.

### 2.2 psa-seedkey-algorithm (Vluds / ludwig-v)

- **Proyecto**: <https://github.com/ludwig-v/psa-seedkey-algorithm>
- La implementación original del algoritmo seed/key proviene de este proyecto
  (a su vez referenciado por PyPSADiag). Reconocido aquí como origen del
  algoritmo. Su autoría: Ludwig V., con contribuciones de Marc Postema.

### 2.3 Datos de diagnóstico (NO incluidos)

Los directorios `assets/data/`, `assets/json/` y `assets/simu/` **no se
distribuyen** en este repositorio porque son o derivan de datos con origen en
software comercial. Para desarrollo local puedes poblarlos desde una fuente que
ya poseas legalmente (por ejemplo, un checkout de PyPSADiag, que los distribuye
bajo GPL-2):

```powershell
# Ejemplo local (no forma parte del repo):
Copy-Item -Recurse <ruta-a-PyPSADiag>\data  <ruta-a-este-repo>\assets\data
Copy-Item -Recurse <ruta-a-PyPSADiag>\json   <ruta-a-este-repo>\assets\json
Copy-Item -Recurse <ruta-a-PyPSADiag>\simu   <ruta-a-este-repo>\assets\simu
```

Sin esos datos el motor compila y la mayoría de tests pasan; los tests que
requieren datos de ejemplo fallarán con un mensaje indicando el fichero
ausente.

### 2.4 Dependencias (Cargo / pip)

Todas las dependencias declaradas en `Cargo.toml` y `python/pyproject.toml`
son licencias estándar de OSS (MIT/Apache-2.0/BSD). Ver `Cargo.lock` y los
metadatos del paquete para el detalle.

---

## 3. Sin afiliación

Este proyecto **no está afiliado, patrocinado ni respaldado** por el Grupo
Stellantis (Citroën/Peugeot), por ACTIA ni por los autores de PyPSADiag.
"Lexia", "PP2000", "Diagbox", "Citroën" y "Peugeot" son marcas de sus
respectivos titulares, usadas aquí solo con fines descriptivos de
compatibilidad.

---

## 4. Contacto

Si identificas en este repositorio material que consideras propiedad de un
tercero, abre un *issue* o contacta al mantenedor para retirada inmediata.
