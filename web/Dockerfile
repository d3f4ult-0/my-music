FROM rust:1.85-bookworm AS builder

WORKDIR /app
RUN rustup target add wasm32-unknown-unknown \
    && curl -sSL https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz | tar -xz -C /usr/local/cargo/bin

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

WORKDIR /app/crates/mymusic-web
RUN trunk build --release --skip-version-check --dist /app/dist

FROM nginx:alpine
COPY --from=builder /app/dist /usr/share/nginx/html
COPY web/nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
