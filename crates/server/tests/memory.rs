//! Mesure de substitution du critère § 14.7 de la spec 1.2 (conteneur `app` sous 256 Mo,
//! bibliothèque chargée) quand Docker n'est pas disponible : le vrai binaire `server` (release
//! dans la seconde passe de la CI) en sous-processus, les 46 profondeurs téléversées comme le ferait
//! un ouvrier (solutions `uniform` brouillées : mêmes tableaux qu'une vraie solution, et des
//! fichiers aussi peu compressibles), 50 mains analysées sur la bibliothèque, puis le pic de
//! mémoire résidente du processus (`VmHWM` de `/proc/<pid>/status`). Linux seulement.
#![cfg(target_os = "linux")]

use engine::preflop::{DEPTHS, PreflopSolution, TreeConfig, sha256_hex};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TOKEN: &str = "jeton";
const LOGIN: &str = "t@x";
/// Plafond du conteneur `app` (`deploy/compose.yml`, `mem_limit: 256m`).
const LIMIT_KIB: u64 = 256 * 1024;

/// Solution `uniform` de la profondeur, valeurs remplacées par du bruit déterministe (fréquences
/// normalisées par classe, EV dans [−5, 5] bb, atteintes dans [0, 1]) : une solution uniforme se
/// compresse en moins de 1 Ko, une vraie non.
fn noisy(depth: f64) -> PreflopSolution {
    let mut s = PreflopSolution::uniform(depth, &TreeConfig::v1(), "trivial");
    let mut x = depth.to_bits() | 1;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1u64 << 24) as f32
    };
    for n in &mut s.nodes {
        let k = n.actions.len();
        for class in n.freq.chunks_mut(k) {
            class.iter_mut().for_each(|f| *f = next() + 1e-3);
            let sum: f32 = class.iter().sum();
            class.iter_mut().for_each(|f| *f /= sum);
        }
        n.ev.iter_mut().for_each(|e| *e = 10.0 * next() - 5.0);
        for r in &mut n.reach {
            r.iter_mut().for_each(|v| *v = next());
        }
    }
    s
}

/// Processus du serveur et son dossier, tués et effacés même si le test échoue.
struct Server {
    child: Child,
    dir: PathBuf,
    port: u16,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Server {
    fn start() -> Server {
        let dir = std::env::temp_dir().join(format!("server-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Port libre : réservé puis rendu (course négligeable sur 127.0.0.1).
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        // Configuration de production (en-tête Tailscale, base sur disque), sauf l'abstraction :
        // `trivial`, celle des solutions téléversées.
        let child = Command::new(env!("CARGO_BIN_EXE_server"))
            .env("AUTH_MODE", "tailscale")
            .env("ALLOWED_LOGINS", LOGIN)
            .env("DATABASE_URL", format!("sqlite://{}/app.db", dir.display()))
            .env("SOLUTIONS_DIR", dir.join("solutions"))
            .env("SOLVER_ABSTRACTION", "trivial")
            .env("WORKER_TOKENS", format!("mac:{TOKEN}"))
            .env("WEB_DIR", dir.join("web"))
            .env("BIND", format!("127.0.0.1:{port}"))
            .stdout(Stdio::null())
            .spawn()
            .expect("lancement du serveur");
        let server = Server { child, dir, port };
        let deadline = Instant::now() + Duration::from_secs(30);
        while server.try_request("GET", "/api/health", &[], &[]).is_err() {
            assert!(Instant::now() < deadline, "serveur muet après 30 s");
            std::thread::sleep(Duration::from_millis(50));
        }
        server
    }

    /// Requête HTTP/1.1 minimale (`Connection: close`) ; statut et corps.
    fn try_request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> std::io::Result<(u16, String)> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port))?;
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
             Content-Length: {}\r\n",
            body.len()
        );
        for (k, v) in headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        s.write_all(head.as_bytes())?;
        s.write_all(body)?;
        let mut raw = Vec::new();
        s.read_to_end(&mut raw)?;
        let text = String::from_utf8_lossy(&raw);
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .ok_or_else(|| std::io::Error::other(format!("réponse illisible : {head}")))?;
        Ok((status, body.to_string()))
    }

    /// Requête de l'interface (en-tête Tailscale, JSON) ; statut attendu, corps JSON.
    fn api(&self, method: &str, path: &str, body: Value, expected: u16) -> Value {
        let (st, text) = self
            .try_request(
                method,
                path,
                &[
                    ("Tailscale-User-Login", LOGIN),
                    ("Content-Type", "application/json"),
                ],
                body.to_string().as_bytes(),
            )
            .unwrap();
        assert_eq!(st, expected, "{method} {path} : {text}");
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }

    fn vm_kib(&self, field: &str) -> u64 {
        let status = std::fs::read_to_string(format!("/proc/{}/status", self.child.id())).unwrap();
        status
            .lines()
            .find_map(|l| l.strip_prefix(field))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .unwrap_or_else(|| panic!("{field} absent de /proc/<pid>/status"))
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release")]
fn server_memory_with_full_library() {
    let server = Server::start();
    let base_kib = server.vm_kib("VmRSS:");

    // Les 46 profondeurs, téléversées une par une (rechargement de la bibliothèque à chaque fois).
    let mut files = 0usize;
    for depth in DEPTHS {
        let bytes = noisy(depth).encode();
        files += bytes.len();
        let path = format!("/api/worker/solutions/{}", sha256_hex(&bytes));
        let auth = format!("Bearer {TOKEN}");
        let (st, text) = server
            .try_request(
                "PUT",
                &path,
                &[
                    ("Authorization", &auth),
                    ("Content-Type", "application/octet-stream"),
                ],
                &bytes,
            )
            .unwrap();
        assert_eq!(st, 201, "{depth} bb : {text}");
    }
    let status = server.api("GET", "/api/status", Value::Null, 200);
    let computed = status["depths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["state"] == "computed")
        .count();
    assert_eq!(computed, DEPTHS.len(), "{status}");
    let library_kib = server.vm_kib("VmRSS:");

    // 50 mains : la main B du jalon 1.1, à des profondeurs qui parcourent la bibliothèque
    // (exactes, interpolées, 150 bb).
    let session = server.api(
        "POST",
        "/api/sessions",
        json!({
            "name": "Mesure mémoire",
            "players": ["Héros", "Léa"],
            "hero_index": 0,
            "start_stack": 3600,
            "levels": [{"sb": 200, "bb": 400}],
        }),
        201,
    );
    let sid = session["id"].as_i64().unwrap();
    let depths_bb = [5.0, 9.0, 13.4, 20.0, 27.5, 40.0, 63.0, 100.0, 150.0, 7.2];
    let started = Instant::now();
    for i in 0..50 {
        let hero = (depths_bb[i % depths_bb.len()] * 400.0_f64).round() as u32;
        server.api(
            "PATCH",
            &format!("/api/sessions/{sid}"),
            json!({"stacks": [hero, 80_000]}),
            200,
        );
        let hand = server.api(
            "POST",
            &format!("/api/sessions/{sid}/hands"),
            json!({"line": "s k9s a", "draft": false}),
            201,
        );
        assert_eq!(hand["decisions"][0]["node"], "SbOpen", "{hand}");
    }
    let hands_s = started.elapsed().as_secs_f64();

    let rss_kib = server.vm_kib("VmRSS:");
    let hwm_kib = server.vm_kib("VmHWM:");
    println!(
        "serveur : RSS {:.1} Mio au démarrage, {:.1} Mio avec les 46 solutions ({:.0} Ko de \
         fichiers), {:.1} Mio après 50 mains ({:.2} s) ; pic (VmHWM) {:.1} Mio, plafond {} Mio",
        base_kib as f64 / 1024.0,
        library_kib as f64 / 1024.0,
        files as f64 / 1e3,
        rss_kib as f64 / 1024.0,
        hands_s,
        hwm_kib as f64 / 1024.0,
        LIMIT_KIB / 1024
    );
    assert!(hwm_kib < LIMIT_KIB, "pic {hwm_kib} kio");
}
