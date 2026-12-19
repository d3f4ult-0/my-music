# MyMusic Task Runner (100% Pure Rust Workspace)

.PHONY: help dev server build test android-sync docker-up docker-down

help:
	@echo "MyMusic Rust Platform Commands:"
	@echo "  make server       - Run Rust Axum backend server on :8000"
	@echo "  make dev          - Build frontend into web/dist and start server"
	@echo "  make build        - Build Rust Leptos WASM bundle into web/dist"
	@echo "  make test         - Run Rust core & server integration test suite"
	@echo "  make android-sync - Build WASM bundle and sync Capacitor Android"
	@echo "  make docker-up    - Run Rust API + Nginx Web via Docker Compose"
	@echo "  make docker-down  - Stop Docker Compose containers"

server:
	cargo run --release -p mymusic-server

build:
	cd crates/mymusic-web && trunk build --release --skip-version-check --dist ../../web/dist
	rm -f web/dist/.trunk-lock

dev: build server

test:
	cargo test --workspace --exclude mymusic-web

android-sync: build
	cd web && npx cap sync android

docker-up:
	docker compose up -d --build

docker-down:
	docker compose down
