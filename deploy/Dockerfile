# Contexte de build : la racine du dépôt. Plateforme de l'hôte par défaut ; la CI construit linux/amd64.
#   docker-buildx build --load -f deploy/Dockerfile --build-arg GIT_HASH=$(git rev-parse --short HEAD) -t poker-solver:dev .
# CARGO_BUILD_JOBS (build-arg, `default` = tous les cœurs, valeur de cargo) : un nombre limite la charge.
# Ne jamais le laisser vide : cargo refuse une valeur vide.

# 1. Module WebAssembly de la notation (même script qu'en développement : mêmes options de taille).
FROM rust:1.100-bookworm AS wasm
ARG CARGO_BUILD_JOBS=default
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
# wasm-pack : binaire publié (plus rapide que cargo install), épinglé par version et somme SHA-256
# (relevées le 2026-12-05 sur les archives de la version 0.15.1 ; pas de somme publiée par le projet).
ARG WASM_PACK_VERSION=0.15.1
RUN set -eu; \
    case "$(uname -m)" in \
      x86_64)  arch=x86_64;  sha=410101009739b9d01c7d5affaaad6e9c9a24b4cba6791a4805db8e89b9bf7af2 ;; \
      aarch64) arch=aarch64; sha=7004853c7925ae1984033b5f25866ec604bbc921ef956d5e6c5595bc5af6d30c ;; \
      *) echo "architecture non prévue" >&2; exit 1 ;; \
    esac; \
    name="wasm-pack-v${WASM_PACK_VERSION}-${arch}-unknown-linux-musl"; \
    curl -fsSL -o /tmp/wp.tgz "https://github.com/rustwasm/wasm-pack/releases/download/v${WASM_PACK_VERSION}/${name}.tar.gz"; \
    echo "${sha}  /tmp/wp.tgz" | sha256sum -c -; \
    tar -xzf /tmp/wp.tgz -C /usr/local/bin --strip-components=1 "${name}/wasm-pack"; \
    rm /tmp/wp.tgz; \
    rustup target add wasm32-unknown-unknown
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
COPY scripts/build-wasm.sh ./scripts/build-wasm.sh
RUN ./scripts/build-wasm.sh

# 2. Front statique.
FROM node:24-bookworm-slim AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web ./
COPY --from=wasm /src/web/src/lib/engine-pkg ./src/lib/engine-pkg
RUN npm run build

# 3. Serveur. .git n'est pas dans le contexte : build.rs lit GIT_HASH (sinon « +unknown »).
# Seul `server` est compilé : ni l'ouvrier ni postflop-solver (copiés avec crates/) n'entrent dans
# l'image, et aucune route ne calcule (spec 1.2 § 14.7).
FROM rust:1.100-bookworm AS server
ARG CARGO_BUILD_JOBS=default
ARG GIT_HASH=unknown
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS} GIT_HASH=${GIT_HASH}
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build -p server --release

# 4. Exécution.
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home-dir /app app \
 && mkdir -p /app/web /data \
 && chown app:app /data
COPY --from=server /src/target/release/server /app/server
COPY --from=web /src/web/build /app/web
ENV WEB_DIR=/app/web DATABASE_URL=sqlite:///data/app.db SOLUTIONS_DIR=/data/solutions BIND=0.0.0.0:8080
USER app
WORKDIR /app
VOLUME /data
EXPOSE 8080
CMD ["/app/server"]
