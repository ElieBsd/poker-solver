use crate::app::AppState;
use crate::error::ApiError;
use crate::models::{HandSummary, NewSession, SessionListItem, SessionPatch, SessionView};
use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, Path, Request, State};
use axum::http::StatusCode;
use engine::notation::{Level, SessionCtx};
use serde::de::DeserializeOwned;
use sqlx::Row;

/// Comme `Json`, mais un corps invalide donne un 422 `{"error": …}`.
pub struct ApiJson<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(v)) => Ok(ApiJson(v)),
            Err(e) => Err(rejection(e)),
        }
    }
}

fn rejection(e: JsonRejection) -> ApiError {
    let status = match e {
        JsonRejection::MissingJsonContentType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    ApiError::new(status, "Corps JSON invalide.")
}

fn invalid(message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, message)
}

fn db_error(e: impl std::fmt::Display) -> ApiError {
    eprintln!("erreur base : {e}");
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne.")
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "Session introuvable.")
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, ApiError> {
    serde_json::to_string(v).map_err(db_error)
}

fn from_json<T: DeserializeOwned>(s: &str) -> Result<T, ApiError> {
    serde_json::from_str(s).map_err(db_error)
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
    .map_err(db_error)?;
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
    .execute(&state.db)
    .await
    .map_err(db_error)?
    .last_insert_rowid();
    let view = load_view(&state, id).await?.ok_or_else(not_found)?;
    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<SessionView>, ApiError> {
    load_view(&state, id).await?.map(Json).ok_or_else(not_found)
}

pub async fn patch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    ApiJson(patch): ApiJson<SessionPatch>,
) -> Result<Json<SessionView>, ApiError> {
    let mut view = load_view(&state, id).await?.ok_or_else(not_found)?;
    let mut estimated = view.stacks_estimated.clone();
    let mut name = view.name.clone();
    let ctx = &mut view.ctx;
    if let Some(n) = &patch.name {
        name = validate_name(n)?;
    }
    if let Some(levels) = patch.levels {
        validate_levels(&levels)?;
        ctx.levels = levels;
    }
    if let Some(i) = patch.level_index {
        ctx.level_index = i;
    }
    if ctx.level_index >= ctx.levels.len() {
        return Err(invalid(
            "Le niveau courant est hors de la liste des niveaux.",
        ));
    }
    if let Some(stacks) = patch.stacks {
        if stacks.len() != ctx.players.len() {
            return Err(invalid("Il faut un tapis par joueur."));
        }
        validate_stacks(&stacks)?;
        ctx.stacks = stacks;
        estimated = vec![false; ctx.players.len()];
    }
    sqlx::query(
        "UPDATE sessions SET name = ?, levels_json = ?, level_index = ?, stacks_json = ?, \
                             stacks_estimated_json = ? WHERE id = ?",
    )
    .bind(&name)
    .bind(to_json(&ctx.levels)?)
    .bind(ctx.level_index as i64)
    .bind(to_json(&ctx.stacks)?)
    .bind(to_json(&estimated)?)
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(db_error)?;
    load_view(&state, id).await?.map(Json).ok_or_else(not_found)
}

/// Seul endroit qui convertit une ligne `sessions` (et ses mains) en `SessionView`.
async fn load_view(state: &AppState, id: i64) -> Result<Option<SessionView>, ApiError> {
    let Some(r) = sqlx::query("SELECT * FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(db_error)?
    else {
        return Ok(None);
    };
    let ctx = SessionCtx {
        players: from_json(&r.get::<String, _>("players_json"))?,
        hero: r.get::<i64, _>("hero_index") as usize,
        stacks: from_json(&r.get::<String, _>("stacks_json"))?,
        levels: from_json(&r.get::<String, _>("levels_json"))?,
        level_index: r.get::<i64, _>("level_index") as usize,
        default_button: r.get::<i64, _>("next_button") as usize,
    };
    // Tâche 9 : `headline` sera renseigné à partir de `decisions`.
    let hand_rows = sqlx::query(
        "SELECT id, seq, canonical, is_draft, saw_flop_3way FROM hands \
         WHERE session_id = ? ORDER BY seq DESC, id DESC",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await
    .map_err(db_error)?;
    let flops_3way = hand_rows
        .iter()
        .filter(|h| h.get::<i64, _>("is_draft") == 0 && h.get::<i64, _>("saw_flop_3way") != 0)
        .count() as u32;
    let hands: Vec<HandSummary> = hand_rows
        .iter()
        .map(|h| HandSummary {
            id: h.get("id"),
            seq: h.get::<i64, _>("seq") as u32,
            canonical: h.get("canonical"),
            is_draft: h.get::<i64, _>("is_draft") != 0,
            headline: None,
        })
        .collect();
    Ok(Some(SessionView {
        id,
        name: r.get("name"),
        created_at: r.get("created_at"),
        ctx,
        stacks_estimated: from_json(&r.get::<String, _>("stacks_estimated_json"))?,
        hand_count: hands.len() as u32,
        hands,
        flops_3way,
    }))
}
