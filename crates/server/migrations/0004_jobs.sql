-- File de jobs, ouvriers et manifeste des solutions (spec 1.2 § 10.1). Dates : texte ISO 8601 UTC
-- à la milliseconde (`strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`), comparables comme chaînes.

CREATE TABLE solutions (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    sha256         TEXT    NOT NULL UNIQUE,
    kind           TEXT    NOT NULL,
    solver_key     TEXT    NOT NULL,
    depth_bb       REAL    NOT NULL,
    tree_json      TEXT    NOT NULL,
    -- Nom du fichier dans SOLUTIONS_DIR (`{sha256}.pfsol`).
    path           TEXT    NOT NULL,
    size           INTEGER NOT NULL,
    stability_json TEXT    NOT NULL,
    iterations     INTEGER NOT NULL,
    -- Nul : durée non mesurée (infinie dans l'en-tête).
    duration_s     REAL,
    worker         TEXT    NOT NULL,
    created_at     TEXT    NOT NULL
);

CREATE INDEX solutions_key_depth ON solutions(solver_key, depth_bb);

CREATE TABLE jobs (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    key           TEXT    NOT NULL UNIQUE,
    kind          TEXT    NOT NULL,
    priority      INTEGER NOT NULL,
    spec_json     TEXT    NOT NULL,
    min_ram_mb    INTEGER NOT NULL,
    state         TEXT    NOT NULL DEFAULT 'queued',
    attempts      INTEGER NOT NULL DEFAULT 0,
    worker        TEXT,
    lease_until   TEXT,
    heartbeat_at  TEXT,
    progress_json TEXT,
    solution_id   INTEGER REFERENCES solutions(id),
    error         TEXT,
    -- Rapport d'un `selftest`.
    result_json   TEXT,
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
);

CREATE INDEX jobs_state_priority ON jobs(state, priority, created_at);

CREATE TABLE workers (
    name       TEXT    PRIMARY KEY,
    ram_mb     INTEGER NOT NULL,
    threads    INTEGER NOT NULL,
    arch       TEXT    NOT NULL,
    solver_key TEXT    NOT NULL,
    last_seen  TEXT    NOT NULL
);

-- Remarque différée du jalon 1.1 : un `seq` par main dans sa session.
DROP INDEX hands_session_seq;
CREATE UNIQUE INDEX hands_session_seq_unique ON hands(session_id, seq);
