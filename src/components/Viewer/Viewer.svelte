<script lang="ts">
  /**
   * Contenedor raíz del visor de documentos.
   *
   * Resuelve dinámicamente el componente de vista registrado para el tipo
   * (`doc.kind`) de la pestaña activa a través de `getModule`. Cuando no hay
   * pestaña activa o el formato carece de un visor registrado, presenta el
   * estado vacío correspondiente.
   */
  import { getActiveTab } from "$lib/stores/tabs.svelte";
  import { documents } from "$lib/stores/documents.svelte";
  import { getModule } from "$lib/modules/registry";

  /** Pestaña activa actual. */
  const activeTab = $derived(getActiveTab());
  /** Documento correspondiente a la pestaña activa, o `null` si no hay ninguno cargado. */
  const doc = $derived(activeTab ? documents.items.get(activeTab.docId) ?? null : null);
  /**
   * Componente de vista asociado al tipo de documento activo.
   * Casos límite: devuelve `null` si no hay documento o si el registro no tiene
   * un módulo con `View` para `doc.kind`.
   */
  const ModuleView = $derived.by(() => {
    if (!doc) return null;
    return getModule(doc.kind)?.View ?? null;
  });
</script>

{#if doc && activeTab && ModuleView}
  <ModuleView {doc} tab={activeTab}></ModuleView>
{:else}
  <section class="empty-wrap">
    <div class="empty-state">
      {#if doc}
        <h2>Formato no compatible</h2>
        <p>Ioun todavía no tiene un visor para este tipo de documento.</p>
      {:else}
        <h2>Ninguna pestaña activa</h2>
        <p>Abre un documento desde la barra de documentos o usa la búsqueda.</p>
      {/if}
    </div>
  </section>
{/if}

<style>
  .empty-wrap {
    flex: 1;
    display: flex;
    flex-direction: column;
    background: var(--bg-content);
  }

  .empty-state {
    width: min(620px, 100%);
    margin: 6vh auto 0;
    border: 1px solid var(--border);
    background: var(--bg-card);
    border-radius: 26px;
    padding: 30px;
    box-shadow: var(--shadow);
  }

  .empty-state h2 { margin: 0 0 8px; font-size: 24px; }
  .empty-state p { margin: 0; color: var(--text-secondary); line-height: 1.6; }
</style>
