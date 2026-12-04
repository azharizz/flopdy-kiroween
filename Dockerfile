# The demo: website + Gateway (`flopdy serve`). The Siyavula books and the picture cache are not
# in git; stage them in data/ (data/extracted, data/cache) before building, or mount them at /app/data.
#   docker build -t flopdy .   &&   docker run -p 8080:8080 flopdy
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY reader reader
COPY formulas formulas
RUN apt-get update && apt-get install -y --no-install-recommends nasm && apt-get clean
RUN cargo build --release -p flopdy

FROM debian:bookworm-slim
# avifenc makes Figures for pictures that are not in the cache; without it the Rust encoder is used.
RUN apt-get update && apt-get install -y --no-install-recommends libavif-bin && apt-get clean
COPY --from=build /src/target/release/flopdy /usr/local/bin/flopdy
COPY site /app/site
COPY data /app/data
EXPOSE 8080
CMD ["flopdy", "serve", "/app/data/extracted", "/app/site", "8080"]
