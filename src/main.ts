/**
 * Punto de entrada del frontend de Ioun.
 * Inicializa la detección temprana de plataforma, carga los estilos base y
 * monta la aplicación raíz Svelte (`App`) o el prototipo aislado de capa de
 * texto cuando se ejecuta en desarrollo con `?proto=text`.
 */
import { mount } from "svelte";
import App from "./components/App.svelte";
import "./styles/tokens.css";
import "./styles/base.css";
import { detectPlatform, detectPlatformSync } from "$lib/platform";

// Establece el atributo `data-platform` de forma síncrona antes del montaje para
// evitar parpadeos de layout específicos de SO y luego confirma el valor vía Tauri.
document.documentElement.dataset.platform = detectPlatformSync();
void detectPlatform();

// Guardia obligatoria: sin contenedor raíz `#app` no se puede montar Svelte.
const target = document.getElementById("app");
if (!target) throw new Error("#app no encontrado");

// Prototipo aislado de capa de texto: `npm run dev -- ?proto=text`
// (ver TECH_DEBT.md). Solo se habilita en modo desarrollo.
const isPrototype =
  import.meta.env.DEV &&
  new URLSearchParams(window.location.search).get("proto") === "text";

// Carga diferida del prototipo para no incluirlo en el flujo normal de arranque.
const app = isPrototype
  ? mount(
      (await import("$components/Prototype/TextLayerPrototype.svelte")).default,
      { target },
    )
  : mount(App, { target });

export default app;
