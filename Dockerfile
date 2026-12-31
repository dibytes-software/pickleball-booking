# The release build: pages first, then one program file with the pages inside, then a small image without tools.
# Railway builds the test copy and the live site from this file. Nobody needs Docker on their own computer.

FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6 AS pages
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

FROM rust:1.99.0-slim-trixie@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581 AS rust

# A version changes nothing but its number in these two files. Without the number the layer with the packages stays.
FROM rust AS numbers
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
RUN sed -i 's/^version = ".*"$/version = "0.0.0"/' Cargo.toml \
 && sed -i '/^name = "\(papers\|pictures\|rules\|server\)"$/{n;s/.*/version = "0.0.0"/}' Cargo.lock

FROM rust AS packages
# sqlx checks every query against real tables while it compiles, so a throwaway PostgreSQL lives in this stage.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates postgresql-common \
 && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
 && apt-get install -y --no-install-recommends postgresql-18
ENV DATABASE_URL="postgres:///booking?host=/var/run/postgresql&user=root"
WORKDIR /src
# The packages of others, compiled once. This layer is made again only when a Cargo file changes in more than its number.
COPY --from=numbers /src/Cargo.toml /src/Cargo.lock ./
COPY crates/papers/Cargo.toml crates/papers/
COPY crates/pictures/Cargo.toml crates/pictures/
COPY crates/rules/Cargo.toml crates/rules/
COPY crates/server/Cargo.toml crates/server/
RUN mkdir -p crates/papers/src crates/pictures/src crates/rules/src crates/server/src \
 && touch crates/papers/src/lib.rs crates/pictures/src/lib.rs crates/rules/src/lib.rs crates/server/src/lib.rs \
 && echo 'fn main() {}' > crates/server/src/main.rs \
 && cargo build --release --locked

FROM packages AS program
COPY . .
COPY --from=pages /src/web/dist web/dist
RUN find crates -name '*.rs' -exec touch {} + \
 && pg_ctlcluster 18 main start \
 && su postgres -c 'createuser --superuser root && createdb --owner root booking' \
 && bash ops/ci-schema.sh \
 && cargo build --release --locked \
 && pg_ctlcluster 18 main stop

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
# pg_dump 18 writes the copies. tzdata knows the time in Manila.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata postgresql-common \
 && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
 && apt-get install -y --no-install-recommends postgresql-client-18 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home booking
COPY --from=program /src/target/release/pickleball-booking /usr/local/bin/
USER 10001
ENV PORT=8080
EXPOSE 8080
# Alive, not ready: an app whose database is away must not be started again and again.
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/$PORT && printf 'GET /healthz HTTP/1.0\\r\\n\\r\\n' >&3 && head -n 1 <&3 | grep -q ' 200 '"]
CMD ["pickleball-booking", "serve"]
