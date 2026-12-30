# Copyright (c) 2025 Erick Bourgeois, firestoned
# SPDX-License-Identifier: MIT

# Makefile for bindcar

# Configuration
# Note: the k8s-openapi API version is pinned via the `k8s-token-review` feature
# in Cargo.toml (k8s-openapi/v1_33), so no K8S_OPENAPI_ENABLED_VERSION env is
# needed — setting it to a different version would conflict with the feature.
IMAGE_NAME ?= bindcar
IMAGE_TAG ?= latest
REGISTRY ?= ghcr.io/firestoned
PLATFORMS ?= linux/amd64,linux/arm64
NAMESPACE ?= dns-system
KIND_CLUSTER ?= bindy-test

# kind e2e: which bindcar image to run, and whether to build it locally.
# CI overrides these to reuse the image built+pushed by an earlier pipeline
# stage, e.g. `make kind-e2e BINDCAR_IMAGE=ghcr.io/org/bindcar:tag SKIP_IMAGE_BUILD=true`.
BINDCAR_IMAGE ?= bindcar:e2e
SKIP_IMAGE_BUILD ?= false

.PHONY: help
help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-20s\033[0m %s\n", $$1, $$2}'

.PHONY: build
build: ## Build the binary in release mode
	cargo build --release

.PHONY: test
test: ## Run tests
	cargo test

.PHONY: fmt
fmt: ## Format code
	cargo fmt

.PHONY: clippy
clippy: ## Run clippy
	cargo clippy -- -D warnings

.PHONY: check
check: fmt clippy test ## Run all checks

#
# Regression suite
#

.PHONY: fmt-check
fmt-check: ## Verify formatting without modifying files
	@echo "==> fmt --check"
	cargo fmt --check

.PHONY: clippy-all
clippy-all: ## Clippy for default AND k8s-token-review features (deny warnings)
	@echo "==> clippy (default features)"
	cargo clippy --all-targets -- -D warnings
	@echo "==> clippy (k8s-token-review feature)"
	cargo clippy --all-targets --features k8s-token-review -- -D warnings

.PHONY: cargo-deny
cargo-deny: ## Supply-chain gate: advisories, bans (no ring), licenses, sources (deny.toml)
	@echo "==> cargo deny check"
	cargo deny check

.PHONY: unit-tests
unit-tests: ## Unit + doctests for BOTH feature sets — no cluster required
	@echo "==> unit tests (default features)"
	cargo test
	@echo "==> unit tests (k8s-token-review feature)"
	cargo test --features k8s-token-review

# Back-compat alias.
.PHONY: test-all
test-all: unit-tests ## Alias for unit-tests

.PHONY: deploy-validate
deploy-validate: ## Static validation of deploy manifests + security invariants (no cluster)
	@echo "==> deploy manifest & security-invariant checks"
	./scripts/validate-deploy.sh

.PHONY: manifest-dry-run
manifest-dry-run: ## kubectl client dry-run of deploy manifests (only when a cluster is reachable)
	@echo "==> kubectl --dry-run=client (deploy manifests)"
	@# Modern kubectl needs API discovery even for client dry-run, so only run it
	@# when a cluster is actually reachable. Otherwise skip — deploy-validate does
	@# the offline static checks, and kind-e2e does a real server-side dry-run.
	@if command -v kubectl >/dev/null 2>&1 && kubectl cluster-info >/dev/null 2>&1; then \
		kubectl apply --dry-run=client -f deploy/ >/dev/null && echo "  ✓ deploy/ manifests valid (client dry-run)"; \
	else \
		echo "  · no reachable cluster — skipping (deploy-validate covers static checks)"; \
	fi

.PHONY: regression
regression: fmt-check clippy-all unit-tests deploy-validate manifest-dry-run ## No-cluster regression gate (fmt, clippy, unit-tests, deploy validate + dry-run — both feature sets)
	@echo ""
	@echo "✅ regression suite passed (no cluster)"

.PHONY: regression-full
regression-full: regression kind-e2e ## FULL regression: no-cluster gate + end-to-end tests ON kind (requires docker, kind, kubectl)
	@echo ""
	@echo "✅ full regression suite passed (incl. kind e2e)"

#
# Integration tests
#

.PHONY: kind-e2e
kind-e2e: ## End-to-end test on kind (vars: BINDCAR_IMAGE, SKIP_IMAGE_BUILD; requires docker, kind, kubectl, curl, dig)
	BINDCAR_IMAGE='$(BINDCAR_IMAGE)' SKIP_IMAGE_BUILD='$(SKIP_IMAGE_BUILD)' KIND_CLUSTER='$(KIND_CLUSTER)' ./integration-test/kind-e2e.sh

.PHONY: drone-integration-test
drone-integration-test: ## Run drone mode integration test (requires Docker, curl, dig)
	cargo build
	./integration-test/drone-external-bind9.sh

.PHONY: drone-integration-test-ci
drone-integration-test-ci: ## Run drone integration test in CI (uses pre-built binary via BINDCAR_BIN env var)
	./integration-test/drone-external-bind9.sh

.PHONY: check-no-default-features
check-no-default-features: ## Verify the library still builds/tests with no features (no server, no TLS)
	@echo "==> build + clippy + test with --no-default-features (TLS off)"
	cargo build --no-default-features
	cargo clippy --all-targets --no-default-features -- -D warnings
	cargo test --no-default-features
	@echo "==> the shared-types example must build for a library-only consumer"
	cargo build --example use_shared_types --no-default-features

.PHONY: tls-transport-test
tls-transport-test: ## Run TLS transport e2e test (no BIND9 needed; requires openssl, curl)
	cargo build
	./integration-test/tls-transport.sh

.PHONY: tls-transport-test-ci
tls-transport-test-ci: ## Run TLS transport e2e in CI (uses pre-built binary via BINDCAR_BIN env var)
	./integration-test/tls-transport.sh

#
# CI end-to-end gate
#
# The CI shape (e2e.yaml) is one job per suite, sharing one build: `e2e-image`
# packages the Dockerfile.chef image AND its musl-static binary into dist/
# once, and each `e2e-<suite>` target consumes them. Mirrors bindy/banlieue.
# `ci-e2e` remains the serial local variant of the same gate.

# Dedicated cluster name so the CI e2e never collides with a developer's
# long-lived bindy-test cluster when run locally.
CI_E2E_KIND_CLUSTER ?= bindcar-e2e

# Image tag and hand-off directory shared by the e2e-* targets.
E2E_IMAGE ?= bindcar:ci-e2e
E2E_DIST ?= dist

# Built with --provenance=false --sbom=false: an attestation manifest in the
# image index breaks kind's ctr import ("mismatched image rootfs and manifest
# layers"), see the kind-e2e.sh image build.
.PHONY: e2e-image
e2e-image: ## Build the e2e image (Dockerfile.chef) once; package image tarball + musl binary into dist/ for the suite jobs
	mkdir -p $(E2E_DIST)
	docker build --provenance=false --sbom=false -f docker/Dockerfile.chef -t $(E2E_IMAGE) .
	docker save $(E2E_IMAGE) -o $(E2E_DIST)/bindcar-e2e-image.tar
	docker rm -f bindcar-e2e-extract 2>/dev/null || true
	docker create --name bindcar-e2e-extract $(E2E_IMAGE)
	docker cp bindcar-e2e-extract:/usr/local/bin/bindcar $(E2E_DIST)/bindcar
	docker rm bindcar-e2e-extract
	chmod +x $(E2E_DIST)/bindcar

.PHONY: e2e-image-load
e2e-image-load: ## Load dist/bindcar-e2e-image.tar (produced by e2e-image) into the local docker daemon
	docker load -i $(E2E_DIST)/bindcar-e2e-image.tar

.PHONY: e2e-tls
e2e-tls: ## TLS transport suite against the prebuilt dist/ binary (requires openssl, curl; no docker/kind/BIND9)
	chmod +x $(E2E_DIST)/bindcar
	BINDCAR_BIN=$(abspath $(E2E_DIST)/bindcar) ./integration-test/tls-transport.sh

.PHONY: e2e-drone
e2e-drone: ## Drone suite: prebuilt dist/ binary against a dockerized external BIND9 (requires docker, curl, dig)
	chmod +x $(E2E_DIST)/bindcar
	BINDCAR_BIN=$(abspath $(E2E_DIST)/bindcar) ./integration-test/drone-external-bind9.sh

.PHONY: e2e-kind
e2e-kind: e2e-image-load ## kind suite (incl. DNSSEC lifecycle stage) with the prebuilt e2e image (requires docker, kind, kubectl, curl, dig, jq)
	$(MAKE) kind-e2e BINDCAR_IMAGE=$(E2E_IMAGE) SKIP_IMAGE_BUILD=true KIND_CLUSTER=$(CI_E2E_KIND_CLUSTER)

.PHONY: ci-e2e
ci-e2e: ## Serial local variant of the full e2e gate: TLS transport + drone integration + kind e2e (builds its own image; requires docker, kind, kubectl, curl, dig, jq). CI runs the same suites as a matrix via e2e.yaml.
	@echo "==> TLS transport e2e (no cluster or BIND9 required)"
	cargo build
	./integration-test/tls-transport.sh
	@echo "==> Drone-mode integration test (bindcar binary + dockerized BIND9)"
	./integration-test/drone-external-bind9.sh
	@echo "==> kind e2e (BIND9 + bindcar sidecar pod on kind)"
	$(MAKE) kind-e2e KIND_CLUSTER=$(CI_E2E_KIND_CLUSTER)
	@echo ""
	@echo "✅ ci-e2e passed (TLS transport + drone integration + kind e2e)"

#
# Docker targets
#

.PHONY: docker-build
docker-build: ## Build Docker image (uses cargo-chef strategy)
	./scripts/build-docker-fast.sh chef

.PHONY: docker-build-local
docker-build-local: ## Build Docker image locally (fastest: ~10s)
	./scripts/build-docker-fast.sh local

.PHONY: docker-build-chainguard
docker-build-chainguard: ## Build Chainguard production image (requires binaries/)
	./scripts/build-docker-fast.sh chainguard

.PHONY: docker-build-distroless
docker-build-distroless: ## Build Distroless production image (requires binaries/)
	./scripts/build-docker-fast.sh distroless

.PHONY: docker-push
docker-push: ## Push Docker image to registry
	docker push $(REGISTRY)/$(IMAGE_NAME):$(IMAGE_TAG)

.PHONY: docker-push-kind
docker-push-kind: docker-build
	kind load docker-image $(REGISTRY)/$(IMAGE_NAME):$(IMAGE_TAG) --name $(KIND_CLUSTER)

.PHONY: docker-buildx
docker-buildx: ## Build multi-arch Docker image
	docker buildx build --platform $(PLATFORMS) -t $(REGISTRY)/$(IMAGE_NAME):$(IMAGE_TAG) --push .

.PHONY: run
run: ## Run the API server locally
	@mkdir -p .tmp/zones
	RUST_LOG=debug BIND_ZONE_DIR=.tmp/zones cargo run

.PHONY: clean
clean: ## Clean build artifacts
	cargo clean
	rm -rf target/

# Documentation targets
.PHONY: docs
docs: export PATH := $(HOME)/.local/bin:$(HOME)/.cargo/bin:$(PATH)
docs: ## Build all documentation (MkDocs + rustdoc + OpenAPI)
	@echo "Building all documentation..."
	@echo "Checking Poetry installation..."
	@command -v poetry >/dev/null 2>&1 || { echo "Error: Poetry not found. Install with: curl -sSL https://install.python-poetry.org | python3 -"; exit 1; }
	@echo "Ensuring documentation dependencies are installed..."
	@cd docs && poetry install --no-interaction --quiet
	@echo "Building rustdoc API documentation..."
	@cargo doc --no-deps --all-features
	@echo "Building MkDocs documentation..."
	@cd docs && poetry run mkdocs build
	@echo "Copying rustdoc into documentation..."
	@mkdir -p docs/site/rustdoc
	@cp -r target/doc/* docs/site/rustdoc/
	@echo "Creating rustdoc index redirect..."
	@echo '<!DOCTYPE html>' > docs/site/rustdoc/index.html
	@echo '<html>' >> docs/site/rustdoc/index.html
	@echo '<head>' >> docs/site/rustdoc/index.html
	@echo '    <meta charset="utf-8">' >> docs/site/rustdoc/index.html
	@echo '    <title>bindcar API Documentation</title>' >> docs/site/rustdoc/index.html
	@echo '    <meta http-equiv="refresh" content="0; url=bindcar/index.html">' >> docs/site/rustdoc/index.html
	@echo '</head>' >> docs/site/rustdoc/index.html
	@echo '<body>' >> docs/site/rustdoc/index.html
	@echo '    <p>Redirecting to <a href="bindcar/index.html">bindcar API Documentation</a>...</p>' >> docs/site/rustdoc/index.html
	@echo '</body>' >> docs/site/rustdoc/index.html
	@echo '</html>' >> docs/site/rustdoc/index.html
	@echo "Generating OpenAPI specification..."
	@$(MAKE) --no-print-directory docs-openapi
	@echo "✓ Documentation built successfully in docs/site/"
	@echo "  - User guide: docs/site/index.html"
	@echo "  - API reference: docs/site/rustdoc/bindcar/index.html"
	@echo "  - OpenAPI spec: docs/site/openapi.json"

.PHONY: docs-openapi
docs-openapi: ## Generate OpenAPI/Swagger specification
	@echo "Building bindcar (needed before the spec can be extracted)..."
	@mkdir -p .tmp/zones docs/site
#
# Notes on the env below:
#   BIND_ENABLE_DOCS=true   mounts /api/v1/openapi.json, which is off by default (A13).
#   BIND_API_ADDRESS=127... satisfies the startup auth-posture guard (B-4) without
#                           needing the insecure override.
#   RNDC_*                  placeholders — extracting the OpenAPI document never opens
#                           the control channel, the executor just has to construct.
#
# The binary is built FIRST and the server is then polled for readiness. The previous
# `cargo run & sleep 3` raced: on a cold CI checkout the 3s elapsed while cargo was
# still compiling, so curl hit nothing and a stale spec was published (PR #124).
	@cargo build --quiet
	@BIND_ZONE_DIR=.tmp/zones BIND_API_ADDRESS=127.0.0.1 BIND_ENABLE_DOCS=true \
	  RNDC_KEY_NAME=docs-placeholder RNDC_ALGORITHM=hmac-sha256 \
	  RNDC_SECRET=$$(printf 'openapi-spec-generation-only' | base64) \
	  ./target/debug/bindcar run >.tmp/openapi-server.log 2>&1 & \
		SERVER_PID=$$!; \
		echo "Waiting for API server (pid $$SERVER_PID)..."; \
		for i in $$(seq 1 60); do \
			curl -sf --max-time 2 http://127.0.0.1:8080/api/v1/openapi.json >/dev/null 2>&1 && break; \
			kill -0 $$SERVER_PID 2>/dev/null || { echo "ERROR: server exited early"; cat .tmp/openapi-server.log; exit 1; }; \
			sleep 0.5; \
		done; \
		echo "Fetching OpenAPI specification..."; \
		curl -sf --max-time 10 http://127.0.0.1:8080/api/v1/openapi.json > docs/site/openapi.json && \
		echo "OpenAPI specification saved to docs/site/openapi.json" || \
		{ echo "ERROR: failed to fetch OpenAPI specification"; cat .tmp/openapi-server.log; kill $$SERVER_PID 2>/dev/null; exit 1; }; \
		echo "Stopping server..."; \
		kill $$SERVER_PID 2>/dev/null || true; \
		wait $$SERVER_PID 2>/dev/null || true

.PHONY: docs-serve
docs-serve: export PATH := $(HOME)/.local/bin:$(PATH)
docs-serve: ## Serve documentation locally with live reload (MkDocs)
	@echo "Starting MkDocs development server with live reload..."
	@command -v poetry >/dev/null 2>&1 || { echo "Error: Poetry not found. Install with: curl -sSL https://install.python-poetry.org | python3 -"; exit 1; }
	@echo "Ensuring documentation dependencies are installed..."
	@cd docs && poetry install --no-interaction --quiet
	@echo ""
	@echo "Documentation server starting at http://127.0.0.1:8000"
	@echo "Live reload enabled - changes will auto-refresh your browser"
	@echo ""
	@echo "Watching:"
	@echo "  - Documentation content: docs/src/"
	@echo "  - Configuration: docs/mkdocs.yml"
	@echo "  - Theme files: docs/theme/"
	@echo ""
	@echo "Press Ctrl+C to stop"
	@echo ""
	@cd docs && poetry run mkdocs serve --watch-theme --livereload

.PHONY: docs-rustdoc
docs-rustdoc: ## Build and open rustdoc API documentation only
	@echo "Building rustdoc API documentation..."
	@cargo doc --no-deps --all-features --open

.PHONY: docs-clean
docs-clean: ## Clean documentation build artifacts
	@echo "Cleaning documentation build artifacts..."
	@rm -rf docs/site/
	@rm -rf target/doc/
	@rm -rf docs/.venv/
	@rm -rf docs/poetry.lock
	@echo "✓ Documentation artifacts cleaned"

#
# Code Coverage
#

.PHONY: coverage
coverage: ## Generate code coverage report
	@command -v cargo-tarpaulin >/dev/null 2>&1 || { echo "Installing cargo-tarpaulin..."; cargo install cargo-tarpaulin; }
	@echo "Generating coverage report..."
	cargo tarpaulin --lib --out Html --out Lcov --output-dir coverage
	@echo "Coverage report generated in coverage/"
	@echo "  - HTML: coverage/index.html"
	@echo "  - LCOV: coverage/lcov.info"

.PHONY: coverage-open
coverage-open: coverage ## Generate and open coverage report in browser
	@command -v open >/dev/null 2>&1 && open coverage/index.html || \
	command -v xdg-open >/dev/null 2>&1 && xdg-open coverage/index.html || \
	echo "Coverage report available at coverage/index.html"

.PHONY: coverage-clean
coverage-clean: ## Clean coverage artifacts
	rm -rf coverage/ cobertura.xml
