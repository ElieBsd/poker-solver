use engine_wasm::parse_line;
use wasm_bindgen_test::*;

#[wasm_bindgen_test]
fn parses_main_a() {
    let ctx = r#"{"players":["Héros","Léa","Marc"],"hero":0,"stacks":[6400,4150,9800],"levels":[{"sb":100,"bb":200}],"level_index":0,"default_button":0}"#;
    let out: serde_json::Value =
        serde_json::from_str(&parse_line(ctx, "basjd450fckh7s2dx350c9sxxjc900cg")).unwrap();
    assert_eq!(out["can_save"], true);
    assert_eq!(
        out["canonical"],
        "b AsJd 450 f c / Kh7s2d x 350 c / 9s x x / Jc 900 c g"
    );
    assert_eq!(
        out["record"]["final_stacks"],
        serde_json::json!([8200, 4050, 8100])
    );
}

#[wasm_bindgen_test]
fn bad_context_is_reported() {
    let out: serde_json::Value = serde_json::from_str(&parse_line("{", "b")).unwrap();
    assert!(out["error"].is_string());
}
