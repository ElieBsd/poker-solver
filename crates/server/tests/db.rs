use server::open_db;

#[tokio::test]
async fn deleting_a_session_cascades_to_hands_and_decisions() {
    let db = open_db("sqlite::memory:").await.unwrap();
    sqlx::query(
        "INSERT INTO sessions (id, name, created_at, players_json, hero_index, levels_json, \
         level_index, stacks_json, stacks_estimated_json, next_button) \
         VALUES (1, 's', 't', '[]', 0, '[]', 0, '[]', '[]', 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO hands (id, session_id, seq, created_at, notation, canonical, ctx_json, \
         n_players, engine_version) VALUES (1, 1, 1, 't', '', '', '{}', 2, 'v')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO decisions (hand_id, idx, street, played, quality, engine_version) \
         VALUES (1, 0, 'preflop', 'jam', 'exact', 'v')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("DELETE FROM sessions WHERE id = 1")
        .execute(&db)
        .await
        .unwrap();
    for t in ["hands", "decisions"] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}")))
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(n, 0, "{t}");
    }
}
