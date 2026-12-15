# Image du serveur DBB, à construire depuis la racine du dépôt :
#   docker build -f crates/dbb-server/Dockerfile -t dbb-server:<version> .

FROM rust:1-bookworm AS build
# Deux cœurs pour la compilation : le reste du serveur garde de la marge.
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p dbb-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home dbb
COPY --from=build /src/target/release/dbb-server /usr/local/bin/dbb-server
USER dbb
EXPOSE 8080
ENTRYPOINT ["dbb-server"]
CMD ["serve"]
