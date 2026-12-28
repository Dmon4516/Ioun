<script lang="ts">
  /**
   * Fila interactiva que representa un documento dentro del árbol de la barra lateral.
   *
   * Muestra el icono, el indicador de estado de la pestaña (activa, inactiva, hibernada
   * o restaurándose), el punto de la primera categoría válida, el título con efecto
   * marquee opcional al truncarse y acciones rápidas contextuales. Gestiona además el
   * arrastre y soltado en orden manual, el menú contextual completo, el selector flotante
   * de categorías y el estado skeleton cuando el registro aún no está cargado en memoria.
   */
  import { documents } from "$lib/stores/documents.svelte";
  import {
    tabs,
    setActiveTab,
    getTabByDocId,
    openDocument,
    closeTab,
    hibernateTab,
  } from "$lib/stores/tabs.svelte";
  import { settings } from "$lib/stores/settings.svelte";
  import { displayTitle, pathSummary } from "$lib/utils/format";
  import { computeMarquee } from "$lib/utils/marquee";
  import { observeMarquee } from "$lib/utils/marqueeObserver";
  import { dnd, startDrag, endDrag, setDropTarget, clearDropTarget, performDrop } from "$lib/dnd.svelte";
  import { removeDoc, removeFromLibrary as removeFromLibraryCommand } from "$lib/tauri/commands";
  import { isDocInLibrary, reloadLibrary } from "$lib/stores/library.svelte";
  import { ui, showContextMenu } from "$lib/stores/ui.svelte";
  import { showToast } from "$lib/stores/toast.svelte";
  import { confirmDialog } from "$lib/tauri/dialogs";
  import CategoryPicker from "./CategoryPicker.svelte";
  import Icon from "$components/Icon.svelte";

  let { docId }: { docId: string } = $props();
  let pickerPos = $state<{ x: number; y: number } | null>(null);
  let titleEl: HTMLElement | null = $state(null);
  let titleTextEl: HTMLElement | null = $state(null);
  let marqueeActive = $state(false);
  let marqueeDistance = $state(0);
  let marqueeDuration = $state(12);

  // Estado derivado del documento, su pestaña asociada y la primera categoría vigente.
  const doc = $derived(documents.items.get(docId) ?? null);
  const tab = $derived(getTabByDocId(docId));
  const isActive = $derived(tab?.id === tabs.activeId);
  const category = $derived.by(() =>
    doc?.categoryIds
      .map((id) => documents.categories.find((candidate) => candidate.id === id))
      .find((candidate) => candidate !== undefined) ?? null,
  );

  // Recalcula el desplazamiento del marquee cuando cambia el título o la preferencia del usuario.
  $effect(() => {
    void doc?.title;
    void settings.marqueeTitle;
    marqueeActive = false;
    marqueeDistance = 0;
    if (!settings.marqueeTitle || !titleEl || !titleTextEl) return;
    // Espera al siguiente frame para medir los anchos reales tras el renderizado.
    requestAnimationFrame(() => {
      if (!titleEl || !titleTextEl) return;
      const marquee = computeMarquee(titleTextEl, titleEl);
      if (!marquee) return;
      marqueeDistance = marquee.distance;
      marqueeDuration = marquee.duration;
      marqueeActive = true;
    });
  });

  // Observa cambios de tamaño en el contenedor del título para recalcular el marquee
  // al redimensionar la barra lateral o el viewport.
  $effect(() => {
    if (!titleEl || !titleTextEl) return;
    return observeMarquee(titleEl, () => {
      marqueeActive = false;
      requestAnimationFrame(() => {
        if (!titleEl || !titleTextEl || !settings.marqueeTitle) return;
        const marquee = computeMarquee(titleTextEl, titleEl);
        if (!marquee) return;
        marqueeDistance = marquee.distance;
        marqueeDuration = marquee.duration;
        marqueeActive = true;
      });
    });
  });

  // Indicadores visuales de arrastre y soltado respecto a esta fila.
  const isDragging = $derived(dnd.active && dnd.kind === "doc" && dnd.id === docId);
  const isDropBefore = $derived(
    dnd.active && dnd.targetId === docId && dnd.targetKind === "doc" && dnd.targetPosition === "before",
  );
  const isDropAfter = $derived(
    dnd.active && dnd.targetId === docId && dnd.targetKind === "doc" && dnd.targetPosition === "after",
  );

  /**
   * Activa la pestaña existente del documento o la abre si aún no estaba abierta.
   *
   * Casos contemplados / límite:
   * - No hace nada si el documento no está disponible en `documents.items`.
   */
  function handleClick() {
    if (!doc) return;
    if (tab) setActiveTab(tab.id);
    else openDocument(doc.id);
  }

  /**
   * Inicia el arrastre del documento cuando la ordenación está en modo manual.
   *
   * @param e Evento `dragstart` nativo del DOM.
   *
   * Casos contemplados / límite:
   * - Previene el arrastre si `settings.librarySort !== "manual"`.
   * - Aborta si `e.dataTransfer` no está presente.
   */
  function onDragStart(e: DragEvent) {
    if (settings.librarySort !== "manual") {
      e.preventDefault();
      return;
    }
    if (!e.dataTransfer) return;
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", docId);
    startDrag("doc", docId);
  }

  /**
   * Finaliza el estado global de arrastre.
   */
  function onDragEnd() {
    endDrag();
  }

  /**
   * Calcula si el elemento arrastrado debe insertarse antes o después de esta fila.
   *
   * @param e Evento `dragover` o `dragenter` nativo del DOM.
   *
   * Casos contemplados / límite:
   * - Ignora el evento si no hay arrastre activo o si se arrastra el mismo documento.
   * - Usa el punto medio vertical (`rect.height / 2`) como umbral entre `"before"` y `"after"`.
   */
  function onDragOver(e: DragEvent) {
    if (!dnd.active || (dnd.kind === "doc" && dnd.id === docId)) return;
    e.preventDefault();
    e.stopPropagation();
    if (!e.dataTransfer) return;
    e.dataTransfer.dropEffect = "move";
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const pos = e.clientY - rect.top < rect.height / 2 ? "before" : "after";
    setDropTarget(docId, "doc", pos);
  }

  /**
   * Limpia el destino de soltado al abandonar externamente la fila.
   *
   * @param e Evento `dragleave` nativo del DOM.
   *
   * Casos contemplados / límite:
   * - Ignora salidas hacia nodos descendientes de la misma fila.
   */
  function onDragLeave(e: DragEvent) {
    if ((e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) return;
    clearDropTarget();
  }

  /**
   * Aplica el movimiento del elemento soltado y recarga la biblioteca si procede.
   *
   * @param e Evento `drop` nativo del DOM.
   * @returns Promesa resuelta al terminar el movimiento y la recarga opcional.
   *
   * Casos contemplados / límite:
   * - Detiene la propagación para impedir que el árbol raíz procese un drop duplicado.
   * - Si `performDrop()` devuelve `false`, notifica al usuario sin recargar.
   */
  async function onDrop(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    const ok = await performDrop();
    if (ok) await reloadLibrary();
    else showToast("No se pudo mover el documento.");
  }

  /**
   * Retira el documento de la vista de archivos de la biblioteca sin borrar sus datos en Ioun.
   *
   * @returns Promesa resuelta una vez actualizado el backend, el store y el árbol.
   *
   * Casos contemplados / límite:
   * - Aborta si `doc` no existe en memoria.
   * - Marca `inLibrary: false` tras confirmar el IPC y recarga la biblioteca; ante error notifica.
   */
  async function removeFromLibrary() {
    if (!doc) return;
    try {
      await removeFromLibraryCommand(doc.id);
      documents.items.set(doc.id, {
        ...doc,
        inLibrary: false,
      });
      await reloadLibrary();
    } catch (err) {
      console.error("[sidebar] No se pudo quitar el documento de archivos", err);
      showToast("No se pudo quitar el documento de archivos.");
    }
  }

  /**
   * Elimina permanentemente los datos almacenados por la app para este documento.
   *
   * @returns Promesa resuelta tras borrar el registro, recargar la biblioteca y cerrar su pestaña.
   *
   * Casos contemplados / límite:
   * - Aborta si `doc` no está cargado en memoria.
   * - Cierra la pestaña asociada solo si existe y después de refrescar la biblioteca.
   * - Ante fallo en el backend, conserva el estado local y muestra un aviso de error.
   */
  async function deleteDocumentData() {
    if (!doc) return;
    try {
      await removeDoc(doc.id);
      documents.items.delete(doc.id);
      await reloadLibrary();
      if (tab) closeTab(tab.id);
    } catch (err) {
      console.error("[sidebar] No se pudieron eliminar los datos del documento", err);
      showToast("No se pudieron eliminar los datos del documento.");
    }
  }

  /**
   * Construye y abre el menú contextual adaptado al estado actual del documento y su pestaña.
   *
   * @param e Evento `contextmenu` nativo del DOM.
   *
   * Casos contemplados / límite:
   * - Aborta si el documento no existe en memoria.
   * - Incluye `"Restaurar pestaña"` si está hibernada, o `"Hibernar pestaña"` si está abierta y no es la activa.
   * - Incluye `"Asignar categoría…"` solo si las categorías están habilitadas y el documento está en la biblioteca;
   *   retarda 10 ms la apertura del `CategoryPicker` para evitar que el clic del menú dispare `clickOutside`.
   * - Muestra `"Quitar de archivos"` solo cuando el documento pertenece a la biblioteca y
   *   `"Cerrar pestaña"` únicamente si hay una pestaña abierta.
   * - La eliminación de datos solicita confirmación previa mediante `confirmDialog`.
   */
  function openContextMenu(e: MouseEvent) {
    if (!doc) return;
    e.preventDefault();
    e.stopPropagation();
    const items = [] as Parameters<typeof showContextMenu>[2];

    if (tab) {
      if (tab.status === "hibernated") {
        items.push({
          label: "Restaurar pestaña",
          action: () => setActiveTab(tab.id),
        });
      } else if (tab.id !== tabs.activeId) {
        items.push({
          label: "Hibernar pestaña",
          action: () => hibernateTab(tab.id),
        });
      }
    }

    items.push({
      label: "Mostrar información",
      action: () => {
        if (tab) setActiveTab(tab.id);
        else openDocument(doc.id);
        ui.inspector = "info";
      },
    });

    if (settings.categoriesEnabled && isDocInLibrary(doc.id)) {
      items.push({
        label: "Asignar categoría…",
        action: () => {
          // Pequeño diferido para que el cierre del menú contextual no interfiera con `clickOutside`.
          window.setTimeout(() => {
            pickerPos = { x: e.clientX, y: e.clientY };
          }, 10);
        },
      });
    }

    if (isDocInLibrary(doc.id)) {
      items.push({
        label: "Quitar de archivos",
        action: () => void removeFromLibrary(),
      });
    }

    items.push({
      label: "Eliminar datos de la app en este documento",
      danger: true,
      action: () => {
        void (async () => {
          if (!(await confirmDialog(`¿Eliminar los datos de "${doc.title}"?`))) return;
          void deleteDocumentData();
        })();
      },
    });

    if (tab) {
      items.push({
        label: "Cerrar pestaña",
        action: () => closeTab(tab.id),
      });
    }

    showContextMenu(e.clientX, e.clientY, items);
  }
</script>

{#if doc}
  <div
    class="file-block"
    class:drop-before={isDropBefore}
    class:drop-after={isDropAfter}
    class:dragging={isDragging}
  >
    <div
      class="file-row"
      class:active={isActive}
      draggable={settings.librarySort === "manual"}
      ondragstart={onDragStart}
      ondragend={onDragEnd}
      ondragover={onDragOver}
      ondragenter={onDragOver}
      ondragleave={onDragLeave}
      ondrop={onDrop}
      onclick={handleClick}
      oncontextmenu={openContextMenu}
      onkeydown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          handleClick();
        }
      }}
      role="button"
      tabindex="0"
      title={doc.path}
    >
      {#if settings.showIcons}
        <span class="file-icon"><Icon name="file" size={16} /></span>
      {/if}

      {#if tab}
        <span
          class="status-dot"
          class:active={tab.status === "active"}
          class:idle={tab.status === "idle"}
          class:hibernated={tab.status === "hibernated"}
          class:restoring={tab.status === "restoring"}
        ></span>
      {/if}

      {#if category}
        <span
          class="category-dot"
          style:background={category.color}
          title={`Categoría: ${category.name}`}
        ></span>
      {/if}

      <div class="side-text">
        <div class="side-title">
          <span
            class="title"
            class:marquee={marqueeActive}
            bind:this={titleEl}
            style:--marquee-distance={`${marqueeDistance}px`}
            style:--marquee-duration={`${marqueeDuration}s`}
          ><span class="title-text" bind:this={titleTextEl}>{displayTitle(doc.title, settings.showExtensions)}</span></span>
        </div>
        {#if settings.pathDisplay !== "hide"}
          <div class="side-meta">{pathSummary(doc.path, settings.pathDepth)}</div>
        {/if}
      </div>

      <div class="side-actions">
        {#if tab}
          <button
            class="mini-action"
            type="button"
            title="Cerrar pestaña"
            onclick={(e) => {
              e.stopPropagation();
              closeTab(tab.id);
            }}
          >
            <Icon name="close" size={12} />
          </button>
        {:else}
          <button
            class="mini-action"
            type="button"
            title="Quitar de archivos"
            onclick={(e) => {
              e.stopPropagation();
              void removeFromLibrary();
            }}
          >
            <Icon name="trash" size={12} />
          </button>
        {/if}
      </div>
    </div>
  </div>
  {#if pickerPos}
    <CategoryPicker
      docId={docId}
      x={pickerPos.x}
      y={pickerPos.y}
      onClose={() => (pickerPos = null)}
    />
  {/if}
{:else}
  <div class="file-row skeleton" aria-hidden="true">
    <span class="status-dot"></span>
    <div class="side-text">
      <div class="side-title">
        <span class="skeleton-bar"></span>
      </div>
    </div>
  </div>
{/if}

<style>
  .file-block {
    position: relative;
    min-width: 0;
  }

  .file-block.drop-before::before,
  .file-block.drop-after::after {
    content: "";
    position: absolute;
    left: 8px;
    right: 8px;
    height: 2px;
    background: var(--accent);
    border-radius: 2px;
    box-shadow: 0 0 6px color-mix(in srgb, var(--accent) 55%, transparent);
    pointer-events: none;
    z-index: 3;
  }

  .file-block.drop-before::before { top: -1px; }
  .file-block.drop-after::after { bottom: -1px; }

  .file-row {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
    gap: 8px;
    padding: 7px 10px;
    border-radius: var(--radius-card);
    cursor: pointer;
    transition: background var(--animation-fast);
    margin-bottom: 2px;
    outline: none;
  }

  .file-row:hover { background: var(--bg-active); }

  .file-row.active {
    background: var(--bg-active);
  }

  .file-row.active::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
    border-radius: var(--radius-card) 0 0 var(--radius-card);
    background: var(--state-active);
    pointer-events: none;
  }

  .file-row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .file-row.skeleton {
    pointer-events: none;
  }

  .file-row.skeleton .status-dot {
    background: var(--bg-button);
  }

  .skeleton-bar {
    display: block;
    height: 10px;
    width: 60%;
    border-radius: 4px;
    background: linear-gradient(
      90deg,
      var(--bg-button),
      var(--bg-active),
      var(--bg-button)
    );
    background-size: 220% 100%;
    animation: skeletonPulse 1.2s infinite linear;
  }

  @keyframes skeletonPulse {
    0% { background-position: 100% 0; }
    100% { background-position: -100% 0; }
  }

  .file-block.dragging {
    opacity: 0.45;
  }

  .file-icon {
    display: grid;
    place-items: center;
    color: var(--icon-color);
    flex: 0 0 auto;
  }

  .status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: 0 0 auto;
  }

  .status-dot.active { background: var(--state-active); }
  .status-dot.idle { background: var(--state-idle); }
  .status-dot.hibernated { background: var(--state-hibernated); }
  .status-dot.restoring { background: var(--state-restoring); }

  .category-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: 0 0 auto;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.18);
  }

  .side-text {
    flex: 1;
    min-width: 0;
    transition: padding-right var(--animation-fast);
  }

  .side-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 400;
    line-height: 1.3;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title-text {
    display: inline-block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: top;
    font-weight: 400;
  }

  /* El nombre se trunca; al pasar el ratón (o enfocar) se desplaza, como el título de la barra. */
  .file-row:hover .title.marquee,
  .file-row:focus-visible .title.marquee {
    text-overflow: clip;
  }

  .file-row:hover .title.marquee .title-text,
  .file-row:focus-visible .title.marquee .title-text {
    max-width: none;
    text-overflow: clip;
    will-change: transform;
    animation: titleMarquee var(--marquee-duration, 24s) linear infinite;
  }

  @keyframes titleMarquee {
    0% { transform: translateX(0); }
    45%, 55% { transform: translateX(calc(-1 * var(--marquee-distance, 0px))); }
    100% { transform: translateX(0); }
  }

  @media (prefers-reduced-motion: reduce) {
    .file-row:hover .title.marquee,
    .file-row:focus-visible .title.marquee {
      text-overflow: ellipsis;
    }

    .file-row:hover .title.marquee .title-text,
    .file-row:focus-visible .title.marquee .title-text {
      max-width: 100%;
      text-overflow: ellipsis;
      animation: none;
    }
  }

  .side-meta {
    margin-top: 2px;
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  :global(body[data-paths-mode="expand"]) .side-meta {
    max-height: 16px;
    opacity: 0.72;
    font-size: 10px;
    transition:
      max-height var(--animation-normal),
      opacity var(--animation-normal),
      font-size var(--animation-normal);
  }

  :global(body[data-paths-mode="expand"]) .file-row:hover .side-meta {
    max-height: 72px;
    white-space: normal;
    opacity: 1;
    font-size: 11px;
    overflow-wrap: anywhere;
  }

  .side-actions {
    position: absolute;
    right: 10px;
    top: 50%;
    display: flex;
    gap: 4px;
    opacity: 0;
    pointer-events: none;
    transform: translateY(-50%);
    transition: opacity var(--animation-fast);
  }

  .file-row:hover .side-actions,
  .file-row:focus-within .side-actions {
    opacity: 1;
    pointer-events: auto;
  }

  .file-row:hover .side-text,
  .file-row:focus-within .side-text {
    padding-right: 48px;
  }

  .mini-action {
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    display: grid;
    place-items: center;
  }

  .mini-action:hover {
    background: var(--bg-active);
    color: var(--text-primary);
  }
</style>
