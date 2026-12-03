CREATE TABLE sessions (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    name                  TEXT    NOT NULL,
    created_at            TEXT    NOT NULL,
    players_json          TEXT    NOT NULL,
    hero_index            INTEGER NOT NULL,
    levels_json           TEXT    NOT NULL,
    level_index           INTEGER NOT NULL,
    stacks_json           TEXT    NOT NULL,
    stacks_estimated_json TEXT    NOT NULL,
    next_button           INTEGER NOT NULL
);

CREATE TABLE hands (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id     INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    seq            INTEGER NOT NULL,
    created_at     TEXT    NOT NULL,
    notation       TEXT    NOT NULL,
    canonical      TEXT    NOT NULL,
    ctx_json       TEXT    NOT NULL,
    record_json    TEXT,
    is_draft       INTEGER NOT NULL DEFAULT 0,
    n_players      INTEGER NOT NULL,
    saw_flop_3way  INTEGER NOT NULL DEFAULT 0,
    engine_version TEXT    NOT NULL
);

CREATE INDEX hands_session_seq ON hands(session_id, seq);

CREATE TABLE decisions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    hand_id           INTEGER NOT NULL REFERENCES hands(id) ON DELETE CASCADE,
    idx               INTEGER NOT NULL,
    street            TEXT    NOT NULL,
    played            TEXT    NOT NULL,
    node_kind         TEXT,
    stack_bb          REAL,
    quality           TEXT    NOT NULL,
    reason            TEXT,
    best_json         TEXT,
    ev_loss_bb        REAL,
    actions_json      TEXT,
    exploitability_bb REAL,
    engine_version    TEXT    NOT NULL
);

CREATE INDEX decisions_hand_idx ON decisions(hand_id, idx);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
