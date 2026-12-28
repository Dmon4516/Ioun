import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { render } from "@testing-library/svelte";
import FileTree from "./FileTree.svelte";
import { documents } from "$lib/stores/documents.svelte";
import { library, mergeRootSnapshot } from "$lib/stores/library.svelte";
import { tabs } from "$lib/stores/tabs.svelte";
import type { DocumentRecord, FolderRecord } from "$lib/types";

function makeDoc(id: string, title: string): DocumentRecord {
  return {
    id,
    path: `/biblioteca/${id}.pdf`,
    title,
    kind: "pdf",
    pages: 10,
    sizeBytes: 1024,
    hash: null,
    categoryIds: [],
    lastPage: 1,
    lastZoom: 100,
    lastOpened: null,
    inRecent: false,
    inLibrary: true,
    createdAt: 1000,
    view: {},
    viewState: {},
    position: 0,
  };
}

function makeFolder(id: string, name: string, expanded = false): FolderRecord {
  return {
    id,
    parentId: null,
    name,
    kind: "temp",
    path: null,
    expanded,
    position: 0,
    createdAt: 1000,
  };
}

describe("FileTree", () => {
  beforeEach(() => {
    documents.items.clear();
    library.folders = [];
    library.rootDocIds = [];
    library.folderDocs = {};
    tabs.items = [];
    tabs.activeId = null;
  });

  afterEach(() => {
    documents.items.clear();
    library.folders = [];
    library.rootDocIds = [];
    library.folderDocs = {};
    tabs.items = [];
    tabs.activeId = null;
  });

  it("muestra el estado vacío cuando no hay carpetas ni documentos", () => {
    const { getByText } = render(FileTree);
    expect(getByText("No hay archivos ni carpetas.")).toBeTruthy();
  });

  it("renderiza carpetas y documentos de la raíz", () => {
    documents.items.set("doc-1", makeDoc("doc-1", "Análisis Matemático"));
    mergeRootSnapshot({
      folders: [makeFolder("f-1", "Universidad", false)],
      rootDocIds: ["doc-1"],
      folderDocs: {},
      folderChildCounts: { "f-1": 0 },
    });

    const { getByText, queryByText } = render(FileTree);
    expect(queryByText("No hay archivos ni carpetas.")).toBeNull();
    expect(getByText("Universidad")).toBeTruthy();
    expect(getByText("Análisis Matemático")).toBeTruthy();
  });

  it("fija el documento activo al final cuando su carpeta está contraída", () => {
    documents.items.set("doc-oculto", makeDoc("doc-oculto", "Apuntes Ocultos"));
    mergeRootSnapshot({
      folders: [makeFolder("f-col", "Cerrada", false)],
      rootDocIds: [],
      folderDocs: { "f-col": ["doc-oculto"] },
      folderChildCounts: {},
    });
    tabs.items = [
      {
        id: "tab-1",
        docId: "doc-oculto",
        page: 1,
        zoom: 100,
        status: "active",
        lastActive: Date.now(),
        _restoreToken: 0,
      },
    ];
    tabs.activeId = "tab-1";

    const { getByLabelText, getByText } = render(FileTree);
    expect(getByLabelText("Documento activo en una carpeta contraída")).toBeTruthy();
    expect(getByText("Apuntes Ocultos")).toBeTruthy();
  });
});
