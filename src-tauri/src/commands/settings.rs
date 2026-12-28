//! Comandos IPC para leer y persistir la configuración de la aplicación.
//!
//! Utiliza `tauri-plugin-store` sobre el archivo `settings.json` almacenando el
//! objeto completo de preferencias bajo la clave `settings`.

use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

/// Nombre del archivo JSON gestionado por `tauri-plugin-store`.
const STORE_FILE: &str = "settings.json";
/// Clave raíz donde se serializan las preferencias del usuario.
const SETTINGS_KEY: &str = "settings";

/// Recupera la configuración persistida de la aplicación.
///
/// # Parámetros
///
/// - `app`: identificador de la aplicación Tauri usado para abrir el almacén
///   `settings.json`.
///
/// # Retorno
///
/// `Some(valor)` si existe la clave `settings`, o `None` si aún no se han
/// guardado preferencias.
///
/// # Errores
///
/// Devuelve un mensaje de error si no es posible abrir o leer `settings.json`.
///
/// # Casos límite
///
/// - En el primer arranque (sin archivo o sin clave `settings`) devuelve
///   `Ok(None)` para que el frontend aplique sus valores por defecto.
#[tauri::command]
pub async fn load_settings(app: AppHandle) -> Result<Option<serde_json::Value>, String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    Ok(store.get(SETTINGS_KEY))
}

/// Persiste el objeto de configuración de la aplicación en `settings.json`.
///
/// # Parámetros
///
/// - `app`: identificador de la aplicación Tauri usado para abrir el almacén.
/// - `settings`: valor JSON con las preferencias a guardar bajo `SETTINGS_KEY`.
///
/// # Retorno
///
/// `Ok(())` cuando las preferencias se escribieron en disco.
///
/// # Errores
///
/// Devuelve un mensaje de error si falla la apertura del almacén o la operación
/// de volcado `store.save`.
///
/// # Casos límite
///
/// - Sobrescribe íntegramente el valor previo guardado bajo la clave `settings`.
#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: serde_json::Value) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    store.set(SETTINGS_KEY, settings);
    // Fuerza la persistencia inmediata en disco tras actualizar la clave en memoria.
    store.save().map_err(|e| e.to_string())?;
    Ok(())
}
