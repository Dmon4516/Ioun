/**
 * Transporte de datos por rangos de bytes para `pdfjs-dist` respaldado por IPC
 * de Tauri sobre el archivo en disco.
 *
 * Evita que pdf.js materialice archivos PDF completos en memoria cuando se
 * sirven con un esquema personalizado (`ioun-pdf://`), leyendo únicamente los
 * bloques solicitados mediante `requestDataRange`.
 */
import type { PDFDataRangeTransport } from "pdfjs-dist";
import { readPdfRange } from "$lib/tauri/commands";

/**
 * Crea una instancia de transporte por rangos sobre el disco que hereda de la
 * clase `PDFDataRangeTransport` del módulo `pdfjs-dist` ya cargado.
 *
 * pdf.js solo añade la cabecera `Range` cuando la URL es `http(s)`
 * (`isHttp` en su `NetworkManager`), así que con el esquema propio
 * `ioun-pdf://` pedía siempre el archivo completo: un PDF de 300 MB se
 * materializaba entero en Rust y en el webview. Con este transporte pdf.js pide
 * solo los bloques que necesita (`requestDataRange`) y cada bloque se lee del
 * disco por IPC.
 *
 * Es de acceso aleatorio puro: no hay lectura progresiva, así que se declara
 * `progressiveDone` en el constructor y todo lo demás llega por `getRangeReader`.
 *
 * ## Por qué una fábrica y no una clase exportada
 *
 * pdf.js exige que el transporte sea `instanceof` **de su propia** clase
 * (`src.range instanceof PDFDataRangeTransport` en `getDocument`), así que tiene
 * que heredar de la clase del módulo que use el cargador. Heredar de la clase
 * importada aquí obligaría a importar `pdfjs-dist` de forma estática, y eso
 * arrastra pdf.js (334 KB) al chunk inicial, cuando `loader.ts` lo carga aparte
 * con `import()` a propósito. Con la fábrica, la clase base se pasa ya cargada.
 *
 * @param base Constructor `PDFDataRangeTransport` proveniente del chunk dinámico de `pdfjs-dist`.
 * @param path Ruta absoluta del PDF en disco que se pasa al comando Rust `readPdfRange`.
 * @param length Longitud total del archivo PDF en bytes.
 * @returns Instancia de `PDFDataRangeTransport` lista para pasarse a `pdfjs.getDocument({ range })`.
 *
 * Casos contemplados:
 * - Si el transporte es abortado (`abort()`), ignora nuevas solicitudes y descarta
 *   respuestas IPC que lleguen tardíamente.
 * - Si una lectura IPC falla, marca el transporte en estado fallido (`#failed`)
 *   y entrega `failureChunk()` a esta y a todas las solicitudes posteriores en
 *   una microtarea para que pdf.js rechace la promesa en lugar de colgarse.
 * - El progreso reportado se acota con `Math.min(..., this.length)` para no exceder el tamaño total.
 */
export function createRangeTransport(
  base: typeof PDFDataRangeTransport,
  path: string,
  length: number,
): PDFDataRangeTransport {
  /** Subclase dinámica que vincula las peticiones de rango de pdf.js con el backend Tauri. */
  class RangeTransport extends base {
    /** Ruta absoluta del archivo PDF en disco. */
    #path = path;
    /** Bandera que impide procesar peticiones o respuestas tras `abort()`. */
    #aborted = false;
    /** Indica si una lectura previa falló y debe responderse inmediatamente con fallo. */
    #failed = false;

    /**
     * Inicializa el transporte con `initialData = null` y `progressiveDone = true`
     * para forzar acceso exclusivamente por rangos desde el primer bloque.
     */
    constructor() {
      // `initialData` vacío: el primer bloque también se pide por rango, así que
      // no se duplica la lectura del encabezado.
      super(length, null, true);
    }

    /**
     * Atiende la petición de un intervalo de bytes `[begin, end)` hecha por pdf.js.
     *
     * @param begin Desplazamiento inicial en bytes (inclusivo).
     * @param end Desplazamiento final en bytes (exclusivo).
     *
     * Casos límite:
     * - Si `#aborted` es `true`, ignora la solicitud.
     * - Si `#failed` es `true`, responde en una microtarea porque pdf.js registra
     *   el lector justo después de invocar `requestDataRange`.
     */
    override requestDataRange(begin: number, end: number): void {
      if (this.#aborted) return;
      // Una lectura ya falló: lo que pida a partir de ahora se cierra igual en
      // vez de quedarse esperando para siempre. Se entrega en una microtarea
      // porque pdf.js registra el lector justo **después** de llamar aquí, y
      // entregar el bloque antes haría saltar su comprobación interna.
      if (this.#failed) {
        queueMicrotask(() => this.onDataRange(begin, failureChunk()));
        return;
      }
      void this.#read(begin, end);
    }

    /**
     * Marca el transporte como abortado para silenciar lecturas pendientes y futuras.
     */
    override abort(): void {
      this.#aborted = true;
    }

    /** Indica si el transporte fue abortado. Expuesto para las pruebas. */
    get aborted(): boolean {
      return this.#aborted;
    }

    /**
     * Lee el rango `[begin, end)` por IPC desde Rust y entrega los bytes a pdf.js.
     *
     * @param begin Desplazamiento inicial en bytes.
     * @param end Desplazamiento final en bytes.
     *
     * Casos límite:
     * - Si `abort()` ocurre mientras espera la respuesta IPC, descarta el buffer sin llamar a `onDataRange`.
     * - Ante error IPC, registra el fallo y delega en `#failRead` para destrabar al lector de pdf.js.
     */
    async #read(begin: number, end: number): Promise<void> {
      let chunk: Uint8Array;
      try {
        const buffer = await readPdfRange(this.#path, begin, end);
        if (this.#aborted) return;
        // Llega como `ArrayBuffer` porque la orden Rust devuelve bytes crudos.
        chunk = new Uint8Array(buffer);
      } catch (error) {
        console.error(`[pdf] No se pudo leer el rango ${begin}-${end} de ${this.#path}`, error);
        this.#failRead(begin);
        return;
      }
      this.onDataRange(begin, chunk);
      this.onDataProgress(Math.min(begin + chunk.byteLength, this.length), this.length);
    }

    /**
     * Avisa a pdf.js de que un bloque no se pudo leer.
     *
     * Medido con pdf.js 4.10 (ver `rangeTransport.test.ts`): `PDFDataRangeTransport`
     * no tiene ningún gancho de error —solo `onDataRange`/`onDataProgress`, y ni
     * llamar a `abort()` ni destruir la `PDFDocumentLoadingTask` desbloquean a un
     * lector que espera su bloque—, y un bloque **vacío** tampoco: pdf.js lo trata
     * como «todavía no hay datos» y sigue esperando. Lo único que hace terminar la
     * espera con un error real (que `getDocument().promise` rechaza) es entregarle
     * al rango bytes que no puede analizar.
     *
     * @param begin Desplazamiento inicial del rango que falló.
     */
    #failRead(begin: number): void {
      this.#failed = true;
      this.onDataRange(begin, failureChunk());
    }
  }

  return new RangeTransport();
}

/**
 * Construye el payload sentinela de un byte usado para desbloquear un rango
 * fallido y forzar un error real en pdf.js. Ver `#failRead`.
 *
 * @returns `Uint8Array` de longitud 1 inicializado a cero.
 */
function failureChunk(): Uint8Array {
  return new Uint8Array(1);
}
