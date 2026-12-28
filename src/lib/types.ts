/**
 * Tipos e interfaces de dominio compartidos entre stores, componentes y la
 * capa IPC de Ioun. Reflejan los modelos serializados desde el backend Rust.
 */

/** Modo de tema de la interfaz (`system` sigue la preferencia del sistema operativo). */
export type ThemeMode = "light" | "dark" | "system";

/** Estilo visual de las superficies flotantes y barras de la aplicación. */
export type SurfaceStyle = "frosted" | "opaque";

/** Estrategia de presentación de rutas de archivo en la interfaz. */
export type PathDisplay = "show" | "hide" | "expand";

/** Modo de ajuste inicial/automático de las páginas dentro del visor. */
export type FitMode = "spread" | "page" | "fill";

/** Visibilidad de las barras de desplazamiento personalizadas. */
export type ScrollbarMode = "auto" | "always";

/** Visibilidad de la barra inferior del visor. */
export type BottomBarMode = "auto" | "always";

/** Política de visibilidad de la barra de título principal. */
export type TitlebarVisibility = "always" | "never" | "auto" | "fullscreen";

/** Cuándo mostrar el indicador flotante de página. */
export type PageIndicatorMode = "always" | "change" | "never";

/** Formato textual del indicador de página (`page` incluye etiqueta o `number` solo el número). */
export type PageIndicatorFormat = "page" | "number";

/** Criterio de ordenación de elementos dentro de la biblioteca. */
export type LibrarySort = "manual" | "name" | "type" | "newest" | "oldest";

/** Formato lógico de documento soportado por el modelo de datos. */
export type DocumentKind = "pdf" | "markdown" | "typst" | "epub";

/** Estado del ciclo de vida en memoria de una pestaña abierta. */
export type TabStatus = "active" | "idle" | "hibernated" | "restoring";

/** Identificador de los paneles laterales disponibles en el inspector. */
export type PanelName = "info" | "outline" | "thumbs";

/** Preferencias de visualización específicas de un documento que sobrescriben los valores globales. */
export interface DocumentView {
  /** Número de páginas por fila para este documento si difiere del ajuste global. */
  pagesPerRow?: 1 | 2 | 3 | 4;
  /** Activa o desactiva el scroll continuo solo para este documento. */
  continuousScroll?: boolean;
}

/** Registro persistido de un documento conocido por la biblioteca o el historial reciente. */
export interface DocumentRecord {
  id: string;
  path: string;
  title: string;
  kind: DocumentKind;
  pages: number;
  sizeBytes: number | null;
  hash: string | null;
  categoryIds: string[];
  lastPage: number;
  lastZoom: number;
  lastOpened: number | null;
  inRecent: boolean;
  inLibrary: boolean;
  createdAt: number;
  view: DocumentView;
  viewState: Record<string, unknown>;
  position: number;
}

/** Carpeta de la biblioteca, ya sea virtual (`temp`) o sincronizada con disco (`synced`). */
export interface FolderRecord {
  id: string;
  parentId: string | null;
  name: string;
  kind: "temp" | "synced";
  path: string | null;
  expanded: boolean;
  position: number;
  createdAt: number;
}

/** Instantánea inicial o completa de la estructura jerárquica de la biblioteca. */
export interface LibrarySnapshot {
  folders: FolderRecord[];
  rootDocIds: string[];
  folderDocs: Record<string, string[]>;
  /** Subcarpetas de cada carpeta: el contador debe verse sin cargar el árbol. */
  folderChildCounts: Record<string, number>;
}

/** Hijos directos de una carpeta (el árbol se carga bajo demanda). */
export interface FolderChildren {
  folders: FolderRecord[];
}

/** Marcador de usuario asociado a una página concreta de un documento. */
export interface Bookmark {
  id: string;
  docId: string;
  page: number;
  name: string;
  createdAt: number;
}

/** Comentario o nota asociada a un documento completo (`page: null`) o a una página específica. */
export interface Comment {
  id: string;
  docId: string;
  page: number | null;
  text: string;
  createdAt: number;
}

/** Categoría o etiqueta de usuario con color y orden personalizables. */
export interface Category {
  id: string;
  name: string;
  color: string;
  position: number;
}

/** Estado transitorio de una pestaña abierta en el frontend. */
export interface Tab {
  id: string;
  docId: string;
  page: number;
  zoom: number;
  status: TabStatus;
  lastActive: number;
  /** Token incremental usado para descartar restauraciones asíncronas obsoletas. */
  _restoreToken: number;
}

/** Personalizaciones opcionales de color para un tema (`light` o `dark`). */
export interface ColorOverrides {
  accentColor?: string;
  activeBgColor?: string;
  barColor?: string;
  contentColor?: string;
  borderColor?: string;
  iconColor?: string;
  textPrimaryColor?: string;
  textSecondaryColor?: string;
  stateActiveColor?: string;
  stateIdleColor?: string;
  stateHibernatedColor?: string;
  stateRestoringColor?: string;
  /** Fondo del texto seleccionado en la capa de texto. */
  selectionColor?: string;
}

/** Configuración persistida completa de la aplicación. */
export interface Settings {
  settingsVersion: number;
  ramLimitMB: number;
  maxLoadedTabs: number;
  maxPagesLoaded: number;
  maxActiveFiles: number;
  maxRecentDocs: number;
  maxClosedTabs: number;
  inactiveTimeoutSec: number;
  libraryRefreshDelayMs: number;
  scrollbarMode: ScrollbarMode;
  defaultPanel: PanelName;
  pagesPerRow: 1 | 2 | 3 | 4;
  continuousScroll: boolean;
  surfaceStyle: SurfaceStyle;
  bottomBarMode: BottomBarMode;
  pathDepth: number;
  openLastLocation: boolean;
  titlebarVisibility: TitlebarVisibility;
  recenterOnToggle: boolean;
  categoriesEnabled: boolean;
  showTitlebarPath: boolean;
  showExtensions: boolean;
  showIcons: boolean;
  marqueeTitle: boolean;
  pathDisplay: PathDisplay;
  thumbSizePx: number;
  pageIndicatorMode: PageIndicatorMode;
  pageIndicatorFormat: PageIndicatorFormat;
  deleteFolderContents: boolean;
  themeMode: ThemeMode;
  consistentPageSize: boolean;
  consistentDocZoom: boolean;
  /** Capa de texto seleccionable sobre cada página (prototipo medido). */
  textLayerEnabled: boolean;
  /** Si la capa captura el ratón para poder seleccionar texto. */
  textLayerSelectable: boolean;
  /** Ignorar las líneas repetidas (marca de agua) al copiar texto. */
  ignoreWatermarkOnCopy: boolean;
  globalZoom: number;
  fitMode: FitMode;
  flushOnClose: boolean;
  allowReparentSyncedRoot: boolean;
  librarySort: LibrarySort;
  colors: { light: ColorOverrides; dark: ColorOverrides };
}

/** Elemento recuperable almacenado en la papelera interna de la biblioteca. */
export interface TrashItem {
  id: string;
  kind: string;
  label: string;
  createdAt: number;
}

/** Resumen devuelto tras importar una biblioteca desde JSON o archivo. */
export interface ImportSummary {
  inserted: number;
  skipped: number;
}

/** Definición descriptiva de un token de color configurable en el panel de ajustes. */
export interface ColorDef {
  key: keyof ColorOverrides;
  label: string;
  cssVar: string | null;
  light: string;
  dark: string;
  alpha?: number;
  group: "interface" | "text" | "state";
}
