use super::hands::load_headlines;
use super::{ApiJson, ApiPath, from_json, internal, invalid, to_json};
use crate::app::AppState;
use crate::error::ApiError;
use crate::models::{HandSummary, NewSession, SessionListItem, SessionPatch, SessionView};
use crate::session_state::session_end;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use engine::notation::{Level, SessionCtx};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Session introuvable.")
}

fn validate_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid("Le nom de la session est vide."));
    }
    Ok(name.to_string())
}

fn validate_levels(levels: &[Level]) -> Result<(), ApiError> {
    if levels.is_empty() {
        return Err(invalid("Au moins un niveau de blindes est requis."));
    }
    if levels.iter().any(|l| l.sb == 0 || l.sb > l.bb) {
        return Err(invalid(
            "Niveau de blindes invalide : 0 < petite blinde ≤ grosse blinde.",
        ));
    }
    Ok(())
}

fn validate_stacks(stacks: &[u32]) -> Result<(), ApiError> {
    if stacks.contains(&0) {
        return Err(invalid("Un tapis doit être strictement positif."));
    }
    // Même limite que `HandState::new` : la somme doit tenir dans un u32.
    if stacks
        .iter()
        .try_fold(0u32, |a, &s| a.checked_add(s))
        .is_none()
    {
        return Err(invalid("Tapis trop grands."));
    }
    Ok(())
}

fn validate_new(new: &NewSession) -> Result<(String, Vec<String>), ApiError> {
    let name = validate_name(&new.name)?;
    if !(2..=3).contains(&new.players.len()) {
        return Err(invalid("Une session compte 2 ou 3 joueurs."));
    }
    let players: Vec<String> = new.players.iter().map(|p| p.trim().to_string()).collect();
    if players.iter().any(String::is_empty) {
        return Err(invalid("Un nom de joueur est vide."));
    }
    for (i, p) in players.iter().enumerate() {
        if players[..i].contains(p) {
            return Err(invalid("Les noms de joueurs doivent être distincts."));
        }
    }
    if new.hero_index >= players.len() {
        return Err(invalid("Le siège du héros est hors de la table."));
    }
    validate_stacks(&vec![new.start_stack; players.len()])?;
    validate_levels(&new.levels)?;
    Ok((name, players))
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<SessionListItem>>, ApiError> {
    let rows = sqlx::query(
        "SELECT s.id, s.name, s.created_at, \
                (SELECT COUNT(*) FROM hands h WHERE h.session_id = s.id) AS hand_count \
         FROM sessions s ORDER BY s.created_at DESC, s.id DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    let items = rows
        .iter()
        .map(|r| SessionListItem {
            id: r.get("id"),
            name: r.get("name"),
            created_at: r.get("created_at"),
            hand_count: r.get::<i64, _>("hand_count") as u32,
        })
        .collect();
    Ok(Json(items))
}

pub async fn create(
    State(state): State<AppState>,
    ApiJson(new): ApiJson<NewSession>,
) -> Result<(StatusCode, Json<SessionView>), ApiError> {
    let (name, players) = validate_new(&new)?;
    let stacks = vec![new.start_stack; players.len()];
    let mut conn = state.db.acquire().await.map_err(internal)?;
    let id = sqlx::query(
        "INSERT INTO sessions (name, created_at, players_json, hero_index, levels_json, \
                               level_index, stacks_json, stacks_estimated_json, next_button) \
         VALUES (?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), ?, ?, ?, 0, ?, ?, 0)",
    )
    .bind(&name)
    .bind(to_json(&players)?)
    .bind(new.hero_index as i64)
    .bind(to_json(&new.levels)?)
    .bind(to_json(&stacks)?)
    .bind(to_json(&vec![false; players.len()])?)
    .execute(&mut *conn)
    .await
    .map_err(internal)?
    .last_insert_rowid();
    let view = load_view(&mut conn, id).await?.ok_or_else(not_found)?;
    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn get(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<SessionView>, ApiError> {
    let mut conn = state.db.acquire().await.map_err(internal)?;
    load_view(&mut conn, id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

/// Lecture, validation et écriture dans une transaction : seules les colonnes demandées sont
/// écrites, de sorte qu'un PATCH ne réécrit pas un état de session modifié entre-temps par
/// l'enregistrement d'une main.
pub async fn patch(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(patch): ApiJson<SessionPatch>,
) -> Result<Json<SessionView>, ApiError> {
    let mut tx = state.db.begin().await.map_err(internal)?;
    let (mut ctx, _) = load_ctx(&mut tx, id).await?.ok_or_else(not_found)?;
    let name = patch.name.as_deref().map(validate_name).transpose()?;
    if let Some(levels) = &patch.levels {
        validate_levels(levels)?;
        ctx.levels = levels.clone();
    }
    if let Some(i) = patch.level_index {
        ctx.level_index = i;
    }
    if ctx.level_index >= ctx.levels.len() {
        return Err(invalid(
            "Le niveau courant est hors de la liste des niveaux.",
        ));
    }
    if let Some(stacks) = &patch.stacks {
        if stacks.len() != ctx.players.len() {
            return Err(invalid("Il faut un tapis par joueur."));
        }
        validate_stacks(stacks)?;
    }
    let estimated = patch
        .stacks
        .as_ref()
        .map(|_| to_json(&vec![false; ctx.players.len()]))
        .transpose()?;
    sqlx::query(
        "UPDATE sessions SET name = COALESCE(?, name), levels_json = COALESCE(?, levels_json), \
                             level_index = COALESCE(?, level_index), \
                             stacks_json = COALESCE(?, stacks_json), \
                             stacks_estimated_json = COALESCE(?, stacks_estimated_json) \
         WHERE id = ?",
    )
    .bind(name)
    .bind(patch.levels.as_ref().map(to_json).transpose()?)
    .bind(patch.level_index.map(|i| i as i64))
    .bind(patch.stacks.as_ref().map(to_json).transpose()?)
    .bind(estimated)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;
    let view = load_view(&mut tx, id).await?.ok_or_else(not_found)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json(view))
}

/// Contexte d'analyse courant d'une session et drapeaux « tapis estimés ».
pub(crate) async fn load_ctx(
    conn: &mut SqliteConnection,
    id: i64,
) -> Result<Option<(SessionCtx, Vec<bool>)>, ApiError> {
    let row = sqlx::query("SELECT * FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(internal)?;
    row.as_ref().map(ctx_from_row).transpose()
}

pub(crate) fn ctx_from_row(r: &SqliteRow) -> Result<(SessionCtx, Vec<bool>), ApiError> {
    let ctx = SessionCtx {
        players: from_json(&r.get::<String, _>("players_json"))?,
        hero: r.get::<i64, _>("hero_index") as usize,
        stacks: from_json(&r.get::<String, _>("stacks_json"))?,
        levels: from_json(&r.get::<String, _>("levels_json"))?,
        level_index: r.get::<i64, _>("level_index") as usize,
        default_button: r.get::<i64, _>("next_button") as usize,
    };
    Ok((
        ctx,
        from_json(&r.get::<String, _>("stacks_estimated_json"))?,
    ))
}

/// Seul endroit qui convertit une ligne `sessions` (et ses mains) en `SessionView`.
async fn load_view(conn: &mut SqliteConnection, id: i64) -> Result<Option<SessionView>, ApiError> {
    let Some(r) = sqlx::query("SELECT * FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(internal)?
    else {
        return Ok(None);
    };
    let (ctx, stacks_estimated) = ctx_from_row(&r)?;
    let hand_rows = sqlx::query(
        "SELECT id, seq, canonical, is_draft, saw_flop_3way FROM hands \
         WHERE session_id = ? ORDER BY seq DESC, id DESC",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal)?;
    let mut headlines = load_headlines(conn, id).await?;
    let flops_3way = hand_rows
        .iter()
        .filter(|h| h.get::<i64, _>("is_draft") == 0 && h.get::<i64, _>("saw_flop_3way") != 0)
        .count() as u32;
    let hands: Vec<HandSummary> = hand_rows
        .iter()
        .map(|h| {
            let id: i64 = h.get("id");
            HandSummary {
                id,
                seq: h.get::<i64, _>("seq") as u32,
                canonical: h.get("canonical"),
                is_draft: h.get::<i64, _>("is_draft") != 0,
                headline: headlines.remove(&id),
            }
        })
        .collect();
    Ok(Some(SessionView {
        id,
        name: r.get("name"),
        created_at: r.get("created_at"),
        ended: session_end(&ctx).map(String::from),
        ctx,
        stacks_estimated,
        hand_count: hands.len() as u32,
        hands,
        flops_3way,
    }))
}
