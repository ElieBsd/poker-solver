//! Notation de saisie pour le navigateur : enveloppe `wasm-bindgen` de `engine::notation::parse_line`.
//! Dépend du moteur sans la feature `solver` (ni équités, ni solveur, ni analyse dans le module).

use engine::notation::{SessionCtx, parse_line as parse};
use wasm_bindgen::prelude::*;

fn error_json(message: String) -> String {
    serde_json::json!({ "error": message }).to_string()
}

/// Analyse `line` avec le contexte `ctx_json` (un `SessionCtx` en JSON) ; rend un `ParseResult` en
/// JSON. Si le contexte est invalide : `{"error": "..."}` (côté TypeScript : `{ error: string }`,
/// à distinguer d'un `ParseResult` par la présence de `error`).
#[wasm_bindgen]
pub fn parse_line(ctx_json: &str, line: &str) -> String {
    match serde_json::from_str::<SessionCtx>(ctx_json) {
        Ok(ctx) => {
            serde_json::to_string(&parse(&ctx, line)).unwrap_or_else(|e| error_json(e.to_string()))
        }
        Err(e) => error_json(format!("contexte invalide : {e}")),
    }
}

/// Version du module (celle de la crate).
#[wasm_bindgen]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
