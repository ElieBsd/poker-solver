//! L'ouvrier contre le vrai serveur (spec 1.2 § 10, critère § 14.5) : serveur de la crate `server`
//! lancé dans le test sur 127.0.0.1:0 (base en mémoire, abstraction triviale, bail court), binaire
//! `worker` lancé comme sous-processus.

use axum::response::IntoResponse;
use engine::preflop::{
    PreflopSolution, SolveSpec, Stability, TreeConfig, min_ram_mb, sha256_hex, solver_key,
};
use serde_json::Value;
use server::{AppState, AuthMode, Config, build_app, open_db, prepare_solutions_dir};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOKEN: &str = "jeton-mac";
const NAME: &str = "mac";
/// Second ouvrier, qui téléverse « à côté » (test du 409).
const OTHER_TOKEN: &str = "jeton-pc";
/// Délai maximal d'attente d'une condition (binaire en debug, machine chargée).
const WAIT: Duration = Duration::from_secs(120);

fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!(
        "worker-test-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Serveur de test : runtime tokio propre, routeur de la crate `server` servi sur 127.0.0.1:0.
struct TestServer {
    rt: tokio::runtime::Runtime,
    state: AppState,
    url: String,
    solutions_dir: PathBuf,
    outage: Arc<Outage>,
}

/// Panne simulée : nombre de requêtes de téléversement et de fin de job auxquelles le serveur
/// répond encore 503 (couche ajoutée au routeur par le test).
#[derive(Default)]
struct Outage {
    uploads: AtomicU32,
    completes: AtomicU32,
}

impl Outage {
    /// Consomme une réponse 503 de `counter` s'il en reste.
    fn take(counter: &AtomicU32) -> bool {
        counter
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.solutions_dir);
    }
}

impl TestServer {
    /// Bail `lease_s`, attente de revendication 0,5 s, un ouvrier `mac`, abstraction `abstraction`.
    fn start(lease_s: f64, abstraction: &str) -> TestServer {
        let solutions_dir = temp_dir("server");
        let config = Config {
            database_url: "sqlite::memory:".into(),
            bind: "127.0.0.1:0".into(),
            web_dir: "does-not-exist".into(),
            auth_mode: AuthMode::Dev,
            allowed_logins: Vec::new(),
            worker_tokens: vec![
                (NAME.into(), TOKEN.into()),
                ("pc".into(), OTHER_TOKEN.into()),
            ],
            solutions_dir: solutions_dir.clone(),
            solver_abstraction: abstraction.into(),
            lease_s,
            claim_wait_s: 0.5,
        };
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let outage = Arc::new(Outage::default());
        let fault = outage.clone();
        let (state, addr) = rt.block_on(async {
            prepare_solutions_dir(&config.solutions_dir).unwrap();
            let db = open_db(&config.database_url).await.unwrap();
            let state = AppState::start(db, config).await;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let app = build_app(state.clone()).layer(axum::middleware::from_fn(
                move |req: axum::extract::Request, next: axum::middleware::Next| {
                    let path = req.uri().path().to_string();
                    let refused = (path.starts_with("/api/worker/solutions/")
                        && Outage::take(&fault.uploads))
                        || (path.ends_with("/complete") && Outage::take(&fault.completes));
                    async move {
                        if refused {
                            axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response()
                        } else {
                            next.run(req).await
                        }
                    }
                },
            ));
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            (state, addr)
        });
        TestServer {
            rt,
            state,
            url: format!("http://{addr}"),
            solutions_dir,
            outage,
        }
    }

    /// Job `preflop` de la profondeur de `spec`, à la clé de la `solver_key` du serveur.
    fn insert_job(&self, spec: &SolveSpec) -> i64 {
        let key = format!("preflop:{}:{}", self.state.solver_key, spec.depth_bb);
        let json = serde_json::to_string(spec).unwrap();
        let ram = min_ram_mb(
            spec.depth_bb,
            &spec.tree,
            &self.state.config.solver_abstraction,
        );
        self.rt.block_on(async {
            let mut conn = self.state.db.acquire().await.unwrap();
            let id = server::jobs::insert_job(&mut conn, &key, "preflop", 2, &json, ram)
                .await
                .unwrap();
            self.state.jobs_notify.notify_waiters();
            id
        })
    }

    fn get(&self, path: &str) -> Value {
        ureq::get(format!("{}{path}", self.url))
            .call()
            .unwrap()
            .body_mut()
            .read_json()
            .unwrap()
    }

    fn post(&self, path: &str) -> Value {
        ureq::post(format!("{}{path}", self.url))
            .send_empty()
            .unwrap()
            .body_mut()
            .read_json()
            .unwrap()
    }

    fn status(&self) -> Value {
        self.get("/api/status")
    }

    fn job(&self, id: i64) -> Value {
        let s = self.status();
        s["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["id"] == id)
            .unwrap_or_else(|| panic!("job {id} absent de {s}"))
            .clone()
    }

    fn job_state(&self, id: i64) -> String {
        self.job(id)["state"].as_str().unwrap().to_string()
    }

    fn count(&self, table: &str) -> i64 {
        self.rt.block_on(async {
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
                .fetch_one(&self.state.db)
                .await
                .unwrap()
        })
    }
}

/// Spécification minuscule : 6 bb, premier point de mesure à 10⁴ itérations, point de contrôle
/// toutes les 0,5 s ; seuils nuls (jamais stable) : arrêt au plafond de `max_seconds` de calcul
/// cumulé (reprises comprises), quelle que soit la vitesse de la machine.
fn tiny_spec(max_seconds: f64) -> SolveSpec {
    SolveSpec {
        depth_bb: 6.0,
        tree: TreeConfig::v1(),
        seed: 1,
        threads: 1,
        first_check: 10_000,
        max_iterations: u64::MAX,
        max_seconds,
        stop: Stability {
            ev_bb: 0.0,
            freq_pts: 0.0,
        },
        eval_samples: 2_000,
        checkpoint_every_s: 0.5,
    }
}

/// Binaire `worker` lancé avec sa sortie (stdout et stderr) recueillie ligne à ligne.
struct WorkerProc {
    child: Child,
    out: Arc<Mutex<String>>,
}

impl Drop for WorkerProc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl WorkerProc {
    fn spawn(args: &[&str]) -> WorkerProc {
        WorkerProc::spawn_env(args, None)
    }

    /// `token` : passé par la variable `WORKER_TOKEN` (sinon la variable est retirée).
    fn spawn_env(args: &[&str], token: Option<&str>) -> WorkerProc {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_worker"));
        match token {
            Some(t) => cmd.env("WORKER_TOKEN", t),
            None => cmd.env_remove("WORKER_TOKEN"),
        };
        let mut child = cmd
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Arc::new(Mutex::new(String::new()));
        let pipes: [Box<dyn std::io::Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        for pipe in pipes {
            let out = out.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    let mut o = out.lock().unwrap();
                    o.push_str(&line);
                    o.push('\n');
                }
            });
        }
        WorkerProc { child, out }
    }

    /// `worker run` en abstraction triviale, heartbeat toutes les 0,3 s.
    fn run(server: &TestServer, data: &Path) -> WorkerProc {
        WorkerProc::run_with(server, data, "0.3")
    }

    /// `worker run`, jeton par `WORKER_TOKEN`, heartbeat toutes les `heartbeat_s` secondes.
    fn run_with(server: &TestServer, data: &Path, heartbeat_s: &str) -> WorkerProc {
        WorkerProc::spawn_env(
            &[
                "run",
                "--server",
                &server.url,
                "--name",
                NAME,
                "--threads",
                "1",
                "--ram-mb",
                "4000",
                "--abstraction",
                "trivial",
                "--data-dir",
                data.to_str().unwrap(),
                "--heartbeat-s",
                heartbeat_s,
                "--retry-s",
                "0.2",
                "--max-retry-s",
                "0.4",
            ],
            Some(TOKEN),
        )
    }

    fn output(&self) -> String {
        self.out.lock().unwrap().clone()
    }

    fn pid(&self) -> String {
        self.child.id().to_string()
    }

    fn alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    fn wait_exit(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s;
            }
            assert!(
                Instant::now() < deadline,
                "ouvrier toujours vivant :\n{}",
                self.output()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Attend `cond` (WAIT au plus) ; échec avec `what` et la sortie de l'ouvrier.
fn wait_for(what: &str, w: &WorkerProc, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !cond() {
        assert!(
            Instant::now() < deadline,
            "{what} : pas atteint en {WAIT:?}. Sortie de l'ouvrier :\n{}",
            w.output()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Fichiers `*.ck` complets (pas `.tmp`) d'un dossier de point de contrôle.
fn checkpoints(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "ck"))
                .collect()
        })
        .unwrap_or_default()
}

fn job_checkpoint_dir(data: &Path, server: &TestServer, depth: f64) -> PathBuf {
    data.join("checkpoints").join(worker::dir_name(&format!(
        "preflop:{}:{depth}",
        server.state.solver_key
    )))
}

fn local_solutions(data: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(data.join("solutions"))
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default()
}

fn sigint(w: &WorkerProc) {
    let st = Command::new("kill")
        .args(["-INT", &w.pid()])
        .status()
        .unwrap();
    assert!(st.success());
}

#[test]
fn runs_a_job_end_to_end() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("e2e");
    let id = server.insert_job(&tiny_spec(1.0));
    let w = WorkerProc::run(&server, &data);
    wait_for("job fini", &w, || server.job_state(id) == "done");
    // Solution en base, fichier sur le serveur et dans la copie locale, profondeur calculée.
    assert_eq!(server.count("solutions"), 1);
    let local = local_solutions(&data);
    assert_eq!(local.len(), 1, "{local:?}");
    let bytes = std::fs::read(&local[0]).unwrap();
    let sha = sha256_hex(&bytes);
    assert_eq!(
        local[0].file_name().unwrap().to_str().unwrap(),
        format!("{sha}.pfsol")
    );
    assert!(server.solutions_dir.join(format!("{sha}.pfsol")).exists());
    let solution = PreflopSolution::decode(&bytes).unwrap();
    solution.validate().unwrap();
    let h = &solution.header;
    assert_eq!(h.depth_bb, 6.0);
    assert_eq!(h.worker, NAME);
    assert_eq!(h.solver_key, solver_key("trivial", &TreeConfig::v1()));
    assert!(h.iterations > 0 && h.duration_s >= 1.0, "{h:?}");
    let s = server.status();
    let depth = s["depths"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["depth_bb"] == 6.0)
        .unwrap();
    assert_eq!(depth["state"], "computed", "{s}");
    // Point de contrôle effacé après la fin du job.
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    wait_for("point de contrôle effacé", &w, || !ck.exists());
    assert!(
        w.output().contains(&format!("Job {id} terminé")),
        "{}",
        w.output()
    );
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn kill_then_resume() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("kill");
    let id = server.insert_job(&tiny_spec(4.0));
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    {
        let mut w = WorkerProc::run(&server, &data);
        wait_for("point de contrôle écrit", &w, || {
            !checkpoints(&ck).is_empty()
        });
        assert_eq!(server.job_state(id), "running");
        // kill -9 : ni point de contrôle final ni remise en file.
        w.child.kill().unwrap();
        w.wait_exit();
    }
    // Bail expiré (2 s) : le job revient en file.
    let deadline = Instant::now() + WAIT;
    while server.job_state(id) != "queued" {
        assert!(Instant::now() < deadline, "job jamais revenu en file");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(server.job(id)["attempts"], 1);
    // Relancé : l'ouvrier reprend au point de contrôle et finit.
    let w = WorkerProc::run(&server, &data);
    wait_for("job fini après reprise", &w, || {
        server.job_state(id) == "done"
    });
    let out = w.output();
    let line = out
        .lines()
        .find(|l| l.contains("Reprise au point de contrôle"))
        .unwrap_or_else(|| panic!("pas de reprise annoncée :\n{out}"));
    let start: u64 = line
        .split("itération ")
        .nth(1)
        .and_then(|s| s.trim_end_matches(").").parse().ok())
        .unwrap_or_else(|| panic!("itération illisible : {line}"));
    assert!(start > 0, "{line}");
    assert_eq!(server.count("solutions"), 1);
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn cancel_stops_worker() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("cancel");
    let id = server.insert_job(&tiny_spec(600.0));
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    let mut w = WorkerProc::run(&server, &data);
    wait_for("calcul commencé", &w, || {
        server.job(id)["progress"]["iterations"]
            .as_u64()
            .unwrap_or(0)
            > 0
    });
    let v = server.post(&format!("/api/jobs/{id}/cancel"));
    assert_eq!(v["state"], "cancelled");
    wait_for("calcul arrêté", &w, || {
        w.output().contains(&format!("Job {id} arrêté"))
    });
    // L'ouvrier garde son point de contrôle et attend le job suivant.
    assert!(!checkpoints(&ck).is_empty(), "point de contrôle gardé");
    assert!(w.alive());
    assert_eq!(server.job_state(id), "cancelled");
    assert_eq!(server.count("solutions"), 0);
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn ctrl_c_releases() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("ctrlc");
    let id = server.insert_job(&tiny_spec(600.0));
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    let mut w = WorkerProc::run(&server, &data);
    wait_for("calcul commencé", &w, || {
        server.job(id)["progress"]["iterations"]
            .as_u64()
            .unwrap_or(0)
            > 0
    });
    sigint(&w);
    let status = w.wait_exit();
    assert!(status.success(), "{status:?}\n{}", w.output());
    // Rendu à la file tout de suite (pas d'attente du bail), tentative rendue, point de contrôle.
    let job = server.job(id);
    assert_eq!(job["state"], "queued", "{job}");
    assert_eq!(job["attempts"], 0);
    assert!(!checkpoints(&ck).is_empty(), "point de contrôle écrit");
    assert!(
        w.output().contains(&format!("Job {id} rendu à la file")),
        "{}",
        w.output()
    );
    let _ = std::fs::remove_dir_all(&data);
}

fn push_mirror(server: &TestServer, data: &Path) -> (bool, String) {
    let mut w = WorkerProc::spawn(&[
        "push-mirror",
        "--server",
        &server.url,
        "--token",
        TOKEN,
        "--data-dir",
        data.to_str().unwrap(),
    ]);
    let ok = w.wait_exit().success();
    // Laisse les fils de lecture finir la sortie.
    std::thread::sleep(Duration::from_millis(100));
    (ok, w.output())
}

/// `push-mirror --dir` : dossier source explicite (solutions calculées ailleurs, copiées ici),
/// sans dossier de données.
#[test]
fn push_mirror_from_dir() {
    let server = TestServer::start(2.0, "trivial");
    let dir = temp_dir("mirror-dir");
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = PreflopSolution::uniform(9.0, &TreeConfig::v1(), "trivial").encode();
    std::fs::write(dir.join(format!("{}.pfsol", sha256_hex(&bytes))), &bytes).unwrap();
    let mut w = WorkerProc::spawn(&[
        "push-mirror",
        "--server",
        &server.url,
        "--token",
        TOKEN,
        "--dir",
        dir.to_str().unwrap(),
    ]);
    let ok = w.wait_exit().success();
    std::thread::sleep(Duration::from_millis(100));
    let out = w.output();
    assert!(ok, "{out}");
    assert!(
        out.contains("1 fichier(s), 1 téléversé(s), 0 déjà présent(s), 0 ignoré(s)"),
        "{out}"
    );
    assert_eq!(server.count("solutions"), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn push_mirror_is_idempotent() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("mirror");
    let dir = data.join("solutions");
    std::fs::create_dir_all(&dir).unwrap();
    let mut shas = Vec::new();
    for (depth, abstraction) in [
        (6.0, "trivial"),
        (7.0, "trivial"),
        (8.0, "0123456789abcdef"),
    ] {
        let bytes = PreflopSolution::uniform(depth, &TreeConfig::v1(), abstraction).encode();
        let sha = sha256_hex(&bytes);
        std::fs::write(dir.join(format!("{sha}.pfsol")), &bytes).unwrap();
        shas.push(sha);
    }
    // Autres fichiers du dossier : ignorés.
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    let (ok, out) = push_mirror(&server, &data);
    assert!(ok, "{out}");
    assert!(
        out.contains("3 fichier(s), 2 téléversé(s), 0 déjà présent(s), 1 ignoré(s)"),
        "{out}"
    );
    assert_eq!(server.count("solutions"), 2);
    // Rejoué : rien de nouveau.
    let (ok, out) = push_mirror(&server, &data);
    assert!(ok, "{out}");
    assert!(
        out.contains("3 fichier(s), 0 téléversé(s), 2 déjà présent(s), 1 ignoré(s)"),
        "{out}"
    );
    assert_eq!(server.count("solutions"), 2);
    let mut files: Vec<String> = std::fs::read_dir(&server.solutions_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let mut expected: Vec<String> = shas[..2].iter().map(|s| format!("{s}.pfsol")).collect();
    expected.sort();
    assert_eq!(files, expected);
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn mismatched_key_gets_nothing() {
    // Serveur à d'autres tables d'abstraction : l'ouvrier en abstraction triviale ne reçoit rien.
    let server = TestServer::start(2.0, "0123456789abcdef");
    let data = temp_dir("key");
    let id = server.insert_job(&tiny_spec(1.0));
    let w = WorkerProc::run(&server, &data);
    // Plusieurs revendications (attente de 0,5 s chacune) sans job.
    wait_for("ouvrier en attente", &w, || {
        w.output().contains("En attente d'un job")
    });
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(server.job_state(id), "queued");
    assert_eq!(server.job(id)["attempts"], 0);
    let s = server.status();
    let me = &s["workers"][0];
    assert_eq!(me["name"], NAME);
    assert_eq!(me["solver_key"], solver_key("trivial", &TreeConfig::v1()));
    assert_ne!(me["solver_key"], s["solver_key"]);
    assert!(!data.join("checkpoints").exists());
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn refuses_missing_tables() {
    let data = temp_dir("tables");
    let mut w = WorkerProc::spawn(&[
        "run",
        "--server",
        "http://127.0.0.1:9",
        "--token",
        TOKEN,
        "--name",
        NAME,
        "--threads",
        "1",
        "--ram-mb",
        "4000",
        "--data-dir",
        data.to_str().unwrap(),
    ]);
    assert!(!w.wait_exit().success());
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        w.output().contains(
            "Tables d'abstraction absentes ou différentes de celles attendues : lancer worker \
             abstraction build."
        ),
        "{}",
        w.output()
    );
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn offline_solve_writes_solution() {
    let data = temp_dir("solve");
    let spec_path = data.join("spec.json");
    std::fs::write(&spec_path, serde_json::to_vec(&tiny_spec(0.5)).unwrap()).unwrap();
    let out = data.join("out.pfsol");
    let mut w = WorkerProc::spawn(&[
        "solve",
        spec_path.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--threads",
        "2",
        "--abstraction",
        "trivial",
        "--data-dir",
        data.to_str().unwrap(),
    ]);
    assert!(w.wait_exit().success(), "{}", w.output());
    let s = PreflopSolution::decode(&std::fs::read(&out).unwrap()).unwrap();
    s.validate().unwrap();
    assert_eq!(s.header.depth_bb, 6.0);
    assert_eq!(s.header.worker, "hors-ligne");
    // Point de contrôle effacé à la fin.
    assert!(
        std::fs::read_dir(data.join("checkpoints"))
            .map(|r| r.count() == 0)
            .unwrap_or(true)
    );
    let _ = std::fs::remove_dir_all(&data);
}

/// Contrôles factices (les vrais durent plusieurs minutes) : un contrôle conforme.
fn fake_selftest(_threads: usize) -> Value {
    let check = engine::selftest::Check {
        name: "Contrôle factice".into(),
        ok: true,
        detail: "rien à signaler".into(),
    };
    worker::run::report(&[check], 0.25)
}

#[test]
fn selftest_job_reports_result() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("selftest");
    let created = ureq::post(format!("{}/api/jobs", server.url))
        .send_json(serde_json::json!({ "kind": "selftest" }))
        .unwrap()
        .body_mut()
        .read_json::<Value>()
        .unwrap();
    let id = created[0]["id"].as_i64().unwrap();
    let opts = worker::run::RunOptions {
        server: server.url.clone(),
        token: TOKEN.into(),
        name: NAME.into(),
        threads: 1,
        ram_mb: 4000,
        data: worker::DataDir::new(&data),
        abstraction: Arc::new(engine::abstraction::TrivialAbstraction),
        heartbeat: Duration::from_millis(300),
        retry: Duration::from_millis(200),
        max_retry: Duration::from_millis(400),
        selftest: fake_selftest,
    };
    let interrupt = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let runner = {
        let interrupt = interrupt.clone();
        std::thread::spawn(move || worker::run::run(&opts, &interrupt))
    };
    let deadline = Instant::now() + WAIT;
    while server.job_state(id) != "done" {
        assert!(Instant::now() < deadline, "selftest jamais fini");
        std::thread::sleep(Duration::from_millis(20));
    }
    let job = server.job(id);
    assert_eq!(job["result"]["ok"], true, "{job}");
    assert_eq!(job["result"]["checks"][0]["name"], "Contrôle factice");
    assert_eq!(server.status()["last_selftest"]["id"], id);
    // Interruption : la boucle sort après la revendication en cours.
    interrupt.store(true, Ordering::Relaxed);
    runner.join().unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&data);
}

/// Critère du contrôleur : un 409 au `complete` (job réglé par la solution d'un autre ouvrier
/// pendant le calcul) efface le point de contrôle, que personne ne reprendra.
#[test]
fn complete_conflict_removes_checkpoint() {
    let server = TestServer::start(30.0, "trivial");
    let data = temp_dir("conflict");
    let id = server.insert_job(&tiny_spec(1.5));
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    // Pas de heartbeat pendant le calcul : l'ouvrier n'apprend rien avant son `complete`.
    let w = WorkerProc::run_with(&server, &data, "600");
    wait_for("calcul commencé", &w, || !checkpoints(&ck).is_empty());
    let bytes = PreflopSolution::uniform(6.0, &TreeConfig::v1(), "trivial").encode();
    let other = worker::client::Client::new(&server.url, OTHER_TOKEN)
        .upload(&sha256_hex(&bytes), &bytes)
        .unwrap();
    assert!(other.created);
    assert_eq!(server.job_state(id), "done");
    wait_for("409 au complete", &w, || {
        w.output().contains("n'est plus attribué à cet ouvrier")
    });
    assert!(!ck.exists(), "point de contrôle effacé\n{}", w.output());
    // Notre solution est téléversée quand même (copie locale et ligne), le job reste celui de pc.
    assert_eq!(server.count("solutions"), 2);
    assert_eq!(local_solutions(&data).len(), 1);
    assert_eq!(server.job(id)["solution_id"], other.id);
    let _ = std::fs::remove_dir_all(&data);
}

/// Panne du serveur à la fin d'un calcul (503 au téléversement puis au `complete`, plus long que
/// le bail) : la solution est livrée une fois, sans recalcul.
#[test]
fn outage_at_the_end_delivers_once() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("outage");
    // Plus de réponses 503 que les 5 essais d'avant la correction ; 0,2 + 7 × 0,4 = 3 s d'attente
    // pour chaque route : le bail de 2 s expire avant la fin.
    server.outage.uploads.store(8, Ordering::SeqCst);
    server.outage.completes.store(8, Ordering::SeqCst);
    let id = server.insert_job(&tiny_spec(1.0));
    let w = WorkerProc::run(&server, &data);
    // Le bail expire pendant la panne ; le téléversement règle alors le job revenu en file, et
    // le `complete` rejoué avec la même solution est accepté.
    wait_for("job fini", &w, || {
        w.output().contains(&format!("Job {id} terminé"))
    });
    assert_eq!(server.job_state(id), "done");
    let out = w.output();
    assert_eq!(server.outage.uploads.load(Ordering::SeqCst), 0);
    assert_eq!(server.outage.completes.load(Ordering::SeqCst), 0);
    assert_eq!(
        out.matches("Téléversement : réponse 503").count(),
        8,
        "{out}"
    );
    assert_eq!(out.matches("Fin du job : réponse 503").count(), 8, "{out}");
    // Un seul calcul, une seule solution, une seule tentative.
    assert_eq!(out.matches(&format!("Job {id} (")).count(), 1, "{out}");
    assert_eq!(server.count("solutions"), 1);
    assert_eq!(local_solutions(&data).len(), 1);
    assert_eq!(server.job(id)["attempts"], 1);
    let ck = job_checkpoint_dir(&data, &server, 6.0);
    wait_for("point de contrôle effacé", &w, || !ck.exists());
    let _ = std::fs::remove_dir_all(&data);
}

/// Ctrl+C pendant une panne au téléversement : sortie, solution gardée pour `push-mirror`.
#[test]
fn ctrl_c_during_outage_keeps_solution() {
    let server = TestServer::start(2.0, "trivial");
    let data = temp_dir("outage-ctrlc");
    server.outage.uploads.store(u32::MAX, Ordering::SeqCst);
    let id = server.insert_job(&tiny_spec(0.5));
    let mut w = WorkerProc::run(&server, &data);
    wait_for("téléversement refusé", &w, || {
        w.output().contains("Téléversement : réponse 503")
    });
    sigint(&w);
    assert!(w.wait_exit().success(), "{}", w.output());
    std::thread::sleep(Duration::from_millis(100));
    let out = w.output();
    assert!(out.contains("à téléverser par worker push-mirror"), "{out}");
    assert_eq!(local_solutions(&data).len(), 1);
    assert_eq!(server.count("solutions"), 0);
    assert_eq!(server.job_state(id), "queued");
    // La copie locale part ensuite par push-mirror, une fois le serveur rétabli.
    server.outage.uploads.store(0, Ordering::SeqCst);
    let (ok, out) = push_mirror(&server, &data);
    assert!(ok, "{out}");
    assert_eq!(server.count("solutions"), 1);
    assert_eq!(server.job_state(id), "done");
    let _ = std::fs::remove_dir_all(&data);
}
