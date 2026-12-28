/**
 * Gestión del ciclo de vida de la capa de texto seleccionable (`TextLayer`) de
 * `pdfjs-dist` para una página individual del visor.
 *
 * **Integrada** en `PageSlot` y encendida por defecto
 * (`settings.textLayerEnabled`); `TextLayerPrototype.svelte` se conserva como
 * banco de medidas, accesible en desarrollo con `?proto=text`.
 *
 * Requisitos para que la medición sea comparable con el canvas:
 * - El contenedor debe llevar la clase `textLayer` y tener cargadas las
 *   reglas de `pdfjs-dist/web/pdf_viewer.css`.
 * - `--scale-factor` debe coincidir con la escala usada al pintar el canvas.
 *
 * La versión de `pdfjs-dist` debe estar fijada al medir: `TextLayer` y
 * `setLayerDimensions` no son API estable entre versiones mayores. En
 * `pdfjs-dist` 4.x, `TextLayer` se exporta desde la entrada principal.
 */

import { TextLayer, setLayerDimensions } from "pdfjs-dist";
import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";
import { getPageCached } from "./renderPage";

/**
 * Controlador de renderizado y cancelación de la capa de texto de una página.
 *
 * Usa un contador de generación monotónico (`#generation`) para descartar
 * resultados obsoletos cuando cambia el zoom, la página o se desmonta el slot
 * mientras hay operaciones asíncronas en vuelo.
 */
export class PageTextLayer {
  /** Instancia activa de `TextLayer` de pdf.js, o `null` si no hay render vigente. */
  #layer: TextLayer | null = null;
  /** Contenedor DOM destino; pdf.js exige un `HTMLDivElement` en `setLayerDimensions`. */
  #container: HTMLDivElement | null = null;
  /** Token monotónico para invalidar renders superados por llamadas posteriores o `cancel()`. */
  #generation = 0;

  /**
   * Construye y renderiza la capa de texto de `pageNumber` dentro de `container`
   * sincronizada con la escala del canvas.
   *
   * @param pdf Proxy del documento PDF abierto.
   * @param docId Identificador único del documento para el caché de páginas.
   * @param pageNumber Número de página (base 1).
   * @param scale Factor de escala actual coincidente con el render del canvas.
   * @param container Contenedor `<div>` con clase `textLayer` donde se insertarán los `span`.
   * @returns Promesa que resuelve cuando la capa termina de renderizarse (o al ser superada).
   * @throws Propaga el error de `layer.render()` únicamente si esta ejecución sigue siendo la generación vigente.
   *
   * Casos contemplados:
   * - Si `cancel()` o un nuevo `render()` incrementa `#generation` mientras se espera
   *   `getPageCached()`, retorna silenciosamente sin tocar el DOM.
   * - Limpia `container.textContent` y fija `--scale-factor` antes de llamar a `setLayerDimensions`.
   * - Si `layer.render()` falla tras haber sido invalidada por otra generación, absorbe el error.
   */
  async render(
    pdf: PDFDocumentProxy,
    docId: string,
    pageNumber: number,
    scale: number,
    container: HTMLDivElement,
  ): Promise<void> {
    const token = ++this.#generation;

    const page: PDFPageProxy = await getPageCached(pdf, pageNumber, docId);
    // Una cancelación o un nuevo render mientras cargaba la página invalida este trabajo.
    if (token !== this.#generation) return;

    container.textContent = "";
    this.#container = container;

    const viewport = page.getViewport({ scale });
    container.style.setProperty("--scale-factor", String(scale));
    // Igual que el visor de pdf.js: el tamaño se deriva de `--scale-factor`,
    // así que rotaciones y redondeos los resuelve pdf.js, no nosotros.
    setLayerDimensions(container, viewport);

    const layer = new TextLayer({
      textContentSource: page.streamTextContent(),
      container,
      viewport,
    });
    this.#layer = layer;

    try {
      await layer.render();
    } catch (error) {
      if (token !== this.#generation) return;
      console.error("[text-layer] Error al construir la capa de texto", error);
      this.#layer = null;
      throw error;
    }
  }

  /**
   * Aborta el render en curso, invalida la generación actual y vacía el
   * contenedor DOM asociado.
   *
   * Casos límite:
   * - Absorbe excepciones si `this.#layer.cancel()` se invoca sobre una capa ya
   *   cancelada o cuyo documento fue cerrado previamente.
   */
  cancel(): void {
    this.#generation++;
    try {
      this.#layer?.cancel();
    } catch {
      // Ya cancelado o el documento se cerró antes.
    }
    this.#layer = null;
    if (this.#container) this.#container.textContent = "";
  }

  /**
   * Suelta la capa y la referencia al contenedor DOM. Debe llamarse antes de
   * `pdf.destroy()` para que ningún render en curso toque un documento liberado.
   */
  destroy(): void {
    this.cancel();
    this.#container = null;
  }
}
