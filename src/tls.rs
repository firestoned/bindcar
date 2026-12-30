// Copyright (c) 2025 Erick Bourgeois, firestoned
// SPDX-License-Identifier: MIT

//! TLS transport for the HTTP API.
//!
//! bindcar's REST API carries a privileged bearer credential on every request —
//! a Kubernetes ServiceAccount token under TokenReview auth, or the shared
//! `BIND_API_TOKEN`. Authentication proves *who* the caller is; it does nothing
//! for confidentiality. Without TLS that credential crosses the pod network in
//! the clear, readable by anything able to observe the link.
//!
//! This module resolves the TLS configuration and builds the [`rustls`] server
//! config. TLS is **opt-in**: with no certificate configured bindcar serves
//! plaintext exactly as before, so existing deployments are unaffected.
//!
//! # Configuration
//!
//! | CLI flag | Environment variable | Meaning |
//! |---|---|---|
//! | `--tls-cert` | `BIND_TLS_CERT` | PEM certificate chain, leaf first |
//! | `--tls-key` | `BIND_TLS_KEY` | PEM private key (PKCS#8, PKCS#1 or SEC1) |
//! | `--tls-client-ca` | `BIND_TLS_CLIENT_CA` | PEM CA bundle; presence turns on mTLS |
//! | `--tls-key-exchange` | `BIND_TLS_KEY_EXCHANGE` | `pqc-only` (default) or `pqc-preferred` |
//!
//! # Key exchange (ADR-0003)
//!
//! By default the listener is **PQC-only**: TLS 1.3 with a hybrid ML-KEM key
//! exchange ([`PQC_KX_GROUPS`]), and nothing else. A client that offers only
//! classical groups, or only TLS 1.2, fails the handshake: its session could
//! be recorded now and decrypted once a quantum computer exists.
//! `pqc-preferred` is the opt-out for such clients: hybrid first, classical
//! ECDHE and TLS 1.2 as fallbacks (the behavior of ADR-0002).
//!
//! # Fail-closed rules
//!
//! Misconfiguration is a startup error, never a silent downgrade:
//!
//! - Exactly one of cert/key set → [`TlsError::IncompleteKeyPair`]. Falling back
//!   to plaintext here would serve the API in the clear on a deployment whose
//!   operator believes TLS is on.
//! - A client CA with no key pair → [`TlsError::ClientCaWithoutTls`], rather than
//!   accepting the flag and ignoring it.
//! - Unreadable or unparseable PEM → an error before the listener binds.

#[cfg(feature = "tls")]
use std::sync::{Arc, RwLock};

#[cfg(feature = "tls")]
use tracing::{debug, info, warn};

#[cfg(feature = "tls")]
use rustls::server::WebPkiClientVerifier;
#[cfg(feature = "tls")]
use rustls::{RootCertStore, ServerConfig};
#[cfg(feature = "tls")]
use rustls_pki_types::pem::PemObject;
#[cfg(feature = "tls")]
use rustls_pki_types::{CertificateDer, PrivateKeyDer};

/// ALPN protocols advertised by the TLS listener, preferred order first.
#[cfg(feature = "tls")]
///
/// `h2` before `http/1.1` matches the HTTP versions the hyper auto-builder
/// serves, so a client negotiating either lands on a protocol bindcar speaks.
const ALPN_PROTOCOLS: [&[u8]; 2] = [b"h2", b"http/1.1"];

/// Install the process-wide rustls crypto provider (aws-lc-rs).
///
/// ADR-0002: bindcar's own TLS listener and kube's client stack may enable
/// different rustls provider features; with more than one provider feature
/// enabled, rustls has no compile-time default and the first
/// `ServerConfig::builder()` panics with "no process-level CryptoProvider".
/// Installing explicitly makes the provider deterministic: aws-lc-rs, which
/// carries the `X25519MLKEM768` hybrid post-quantum key exchange.
///
/// Idempotent: an already-installed provider is left in place, so this is
/// safe to call from `main()`, from [`build_server_config`] and from tests
/// in any order.
#[cfg(any(feature = "tls", feature = "k8s-token-review"))]
pub fn ensure_crypto_provider() {
    // The Err carries the provider that was already installed; that is the
    // desired end state, not a failure.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// The crypto provider the API listener is built with.
///
/// rustls 0.23.49 deprecates `ServerConfig::builder()` and
/// `WebPkiClientVerifier::builder()`, which read the process default
/// implicitly, in favour of `builder_with_provider()`. This passes that same
/// process default explicitly (installing aws-lc-rs first, ADR-0002), so the
/// listener's key exchange preference, hybrid `X25519MLKEM768` first, is
/// unchanged.
#[cfg(feature = "tls")]
pub fn server_crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    ensure_crypto_provider();
    rustls::crypto::CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
}

/// Errors raised while resolving or loading the TLS transport configuration.
///
/// Every variant is fatal at startup — bindcar refuses to bind rather than
/// downgrade to plaintext.
#[derive(Debug, thiserror::Error)]
pub enum TlsError {
    /// Exactly one of the certificate/key pair was supplied.
    #[error(
        "TLS is half-configured: {supplied} was set but {missing} was not; \
         set both to enable TLS, or neither to serve plaintext"
    )]
    IncompleteKeyPair {
        /// The option that was supplied.
        supplied: &'static str,
        /// The option that was missing.
        missing: &'static str,
    },

    /// A client CA was supplied without a server certificate and key.
    #[error(
        "a TLS client CA was configured but no server certificate/key was; \
         mutual TLS requires a TLS listener"
    )]
    ClientCaWithoutTls,

    /// The certificate file could not be read or contained no certificates.
    #[error("failed to read TLS certificate from {path}: {reason}")]
    CertRead {
        /// The configured certificate path.
        path: String,
        /// The underlying error, rendered.
        reason: String,
    },

    /// The private key file could not be read.
    #[error("failed to read TLS private key from {path}: {reason}")]
    KeyRead {
        /// The configured key path.
        path: String,
        /// The underlying error, rendered.
        reason: String,
    },

    /// The private key did not match the certificate, or was otherwise rejected.
    #[error("TLS private key from {path} was rejected: {message}")]
    KeyParse {
        /// The configured key path.
        path: String,
        /// Why rustls rejected the key.
        message: String,
    },

    /// rustls rejected the protocol versions for the chosen key exchange mode.
    #[error("TLS key exchange mode {mode} could not be configured: {message}")]
    KeyExchangeConfig {
        /// The configured mode.
        mode: TlsKeyExchange,
        /// Why rustls rejected it.
        message: String,
    },

    /// The client CA bundle could not be read.
    #[error("failed to read TLS client CA bundle from {path}: {reason}")]
    ClientCaRead {
        /// The configured client CA path.
        path: String,
        /// The underlying error, rendered.
        reason: String,
    },

    /// The client CA bundle parsed but produced no usable trust anchors.
    #[error("TLS client CA bundle from {path} yielded no usable certificates: {message}")]
    ClientCaInvalid {
        /// The configured client CA path.
        path: String,
        /// Why the bundle was rejected.
        message: String,
    },
}

/// Which key exchanges the TLS listener accepts (ADR-0003).
///
/// Parsed from `--tls-key-exchange` / `BIND_TLS_KEY_EXCHANGE`, case- and
/// whitespace-insensitively.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TlsKeyExchange {
    /// TLS 1.3 with a hybrid ML-KEM group only; classical clients are refused.
    #[default]
    PqcOnly,
    /// Hybrid ML-KEM preferred, classical ECDHE and TLS 1.2 accepted as
    /// fallbacks, for clients without ML-KEM support.
    PqcPreferred,
}

/// The `pqc-only` spelling of [`TlsKeyExchange::PqcOnly`].
const KEY_EXCHANGE_PQC_ONLY: &str = "pqc-only";
/// The `pqc-preferred` spelling of [`TlsKeyExchange::PqcPreferred`].
const KEY_EXCHANGE_PQC_PREFERRED: &str = "pqc-preferred";

impl std::fmt::Display for TlsKeyExchange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::PqcOnly => KEY_EXCHANGE_PQC_ONLY,
            Self::PqcPreferred => KEY_EXCHANGE_PQC_PREFERRED,
        })
    }
}

impl std::str::FromStr for TlsKeyExchange {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let normalized = value.trim().to_ascii_lowercase();
        if normalized == KEY_EXCHANGE_PQC_ONLY {
            return Ok(Self::PqcOnly);
        }
        if normalized == KEY_EXCHANGE_PQC_PREFERRED {
            return Ok(Self::PqcPreferred);
        }
        Err(format!(
            "unknown TLS key exchange mode {value:?}: expected \"{KEY_EXCHANGE_PQC_ONLY}\" or \"{KEY_EXCHANGE_PQC_PREFERRED}\""
        ))
    }
}

/// The key exchange groups a PQC-only listener offers, preferred first.
///
/// Both are hybrids (draft-ietf-tls-ecdhe-mlkem): ML-KEM-768 combined with a
/// classical ECDH share, so the session stays secure if either half holds.
/// `X25519MLKEM768` is what browsers, OpenSSL 3.5+, Go 1.24+ and aws-lc-rs
/// clients offer by default; `secp256r1MLKEM768` serves clients limited to
/// NIST curves.
#[cfg(feature = "tls")]
pub static PQC_KX_GROUPS: [&dyn rustls::crypto::SupportedKxGroup; 2] = [
    rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
    rustls::crypto::aws_lc_rs::kx_group::SECP256R1MLKEM768,
];

/// A resolved, syntactically valid TLS configuration.
///
/// Holding one of these means the operator asked for TLS and the combination of
/// options is coherent. It does **not** mean the files exist or parse — that is
/// [`build_server_config`]'s job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsSettings {
    /// Path to the PEM certificate chain, leaf first.
    pub cert_path: String,
    /// Path to the PEM private key.
    pub key_path: String,
    /// Path to a PEM CA bundle used to verify client certificates, when mTLS is on.
    pub client_ca_path: Option<String>,
    /// Which key exchanges the listener accepts; PQC-only unless overridden.
    pub key_exchange: TlsKeyExchange,
}

impl TlsSettings {
    /// Whether this configuration demands a client certificate (mutual TLS).
    #[must_use]
    pub fn requires_client_auth(&self) -> bool {
        self.client_ca_path.is_some()
    }

    /// Return these settings with the given key exchange mode.
    ///
    /// # Arguments
    /// * `key_exchange` - the mode from `--tls-key-exchange` / `BIND_TLS_KEY_EXCHANGE`
    #[must_use]
    pub fn with_key_exchange(mut self, key_exchange: TlsKeyExchange) -> Self {
        self.key_exchange = key_exchange;
        self
    }
}

/// Normalize an option, treating an empty string as absent.
///
/// An unset environment variable that expands to `""` in a shell wrapper or a
/// Kubernetes manifest must not half-configure the listener.
fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

/// Resolve TLS settings from the certificate, key and client-CA options.
///
/// # Arguments
/// * `cert_path` - PEM certificate chain path, if configured
/// * `key_path` - PEM private key path, if configured
/// * `client_ca_path` - PEM client CA bundle path, if configured
///
/// # Returns
/// `Ok(None)` when no TLS material is configured — bindcar serves plaintext.
/// `Ok(Some(settings))` when the combination is coherent.
///
/// # Errors
/// Returns [`TlsError::IncompleteKeyPair`] when exactly one of the certificate
/// and key is set, and [`TlsError::ClientCaWithoutTls`] when a client CA is set
/// without a server key pair. Both fail closed rather than serving plaintext.
pub fn resolve_tls_settings(
    cert_path: Option<String>,
    key_path: Option<String>,
    client_ca_path: Option<String>,
) -> Result<Option<TlsSettings>, TlsError> {
    let cert_path = non_empty(cert_path);
    let key_path = non_empty(key_path);
    let client_ca_path = non_empty(client_ca_path);

    let (cert_path, key_path) = match (cert_path, key_path) {
        (Some(cert), Some(key)) => (cert, key),
        (Some(_), None) => {
            return Err(TlsError::IncompleteKeyPair {
                supplied: "--tls-cert / BIND_TLS_CERT",
                missing: "--tls-key / BIND_TLS_KEY",
            })
        }
        (None, Some(_)) => {
            return Err(TlsError::IncompleteKeyPair {
                supplied: "--tls-key / BIND_TLS_KEY",
                missing: "--tls-cert / BIND_TLS_CERT",
            })
        }
        (None, None) if client_ca_path.is_some() => return Err(TlsError::ClientCaWithoutTls),
        (None, None) => return Ok(None),
    };

    Ok(Some(TlsSettings {
        cert_path,
        key_path,
        client_ca_path,
        key_exchange: TlsKeyExchange::default(),
    }))
}

/// The URL scheme bindcar serves under, for log lines and the advertised docs URL.
///
/// # Arguments
/// * `settings` - the resolved TLS settings, or `None` for plaintext
#[must_use]
pub fn scheme_for(settings: Option<&TlsSettings>) -> &'static str {
    if settings.is_some() {
        return "https";
    }
    "http"
}

#[cfg(feature = "tls")]
/// Load the client CA bundle and build a verifier demanding a valid client certificate.
///
/// # Errors
/// Returns [`TlsError::ClientCaRead`] if the bundle cannot be read and
/// [`TlsError::ClientCaInvalid`] if it yields no usable trust anchors.
pub(crate) fn build_client_verifier(
    path: &str,
) -> Result<Arc<dyn rustls::server::danger::ClientCertVerifier>, TlsError> {
    let mut roots = RootCertStore::empty();

    for cert in CertificateDer::pem_file_iter(path).map_err(|e| TlsError::ClientCaRead {
        path: path.to_string(),
        reason: e.to_string(),
    })? {
        let cert = cert.map_err(|e| TlsError::ClientCaRead {
            path: path.to_string(),
            reason: e.to_string(),
        })?;
        roots.add(cert).map_err(|e| TlsError::ClientCaInvalid {
            path: path.to_string(),
            message: e.to_string(),
        })?;
    }

    if roots.is_empty() {
        return Err(TlsError::ClientCaInvalid {
            path: path.to_string(),
            message: "bundle contained no certificates".to_string(),
        });
    }

    WebPkiClientVerifier::builder_with_provider(Arc::new(roots), server_crypto_provider())
        .build()
        .map_err(|e| TlsError::ClientCaInvalid {
            path: path.to_string(),
            message: e.to_string(),
        })
}

/// The rustls crypto provider for a key exchange mode: the process provider
/// ([`server_crypto_provider`], aws-lc-rs), with its key exchange groups
/// narrowed to [`PQC_KX_GROUPS`] for PQC-only.
///
/// # Arguments
/// * `key_exchange` - the configured mode
#[cfg(feature = "tls")]
#[must_use]
pub fn crypto_provider_for(key_exchange: TlsKeyExchange) -> Arc<rustls::crypto::CryptoProvider> {
    let provider = server_crypto_provider();
    if key_exchange == TlsKeyExchange::PqcPreferred {
        return provider;
    }
    Arc::new(rustls::crypto::CryptoProvider {
        kx_groups: PQC_KX_GROUPS.to_vec(),
        ..(*provider).clone()
    })
}

/// Start a [`ServerConfig`] builder with an explicit provider and the
/// protocol versions for `key_exchange`: TLS 1.3 only for PQC-only (TLS 1.2
/// has no ML-KEM group), the safe defaults (1.2 and 1.3) otherwise.
#[cfg(feature = "tls")]
fn server_config_builder(
    key_exchange: TlsKeyExchange,
) -> Result<rustls::ConfigBuilder<ServerConfig, rustls::WantsVerifier>, TlsError> {
    let builder = ServerConfig::builder_with_provider(crypto_provider_for(key_exchange));
    let versioned = match key_exchange {
        TlsKeyExchange::PqcOnly => builder.with_protocol_versions(&[&rustls::version::TLS13]),
        TlsKeyExchange::PqcPreferred => builder.with_safe_default_protocol_versions(),
    };
    versioned.map_err(|e| TlsError::KeyExchangeConfig {
        mode: key_exchange,
        message: e.to_string(),
    })
}

/// Whether a failed handshake means the client shares no key exchange group or
/// protocol version with this listener, as when a classical-only client meets
/// a PQC-only listener.
///
/// The accept loop logs these at `warn`, with the opt-out named, rather than
/// at `debug` with the routine failures (probes, disconnects, bad client
/// certificates): a refused client is a configuration mismatch an operator
/// has to act on.
///
/// # Arguments
/// * `err` - the error returned by `TlsAcceptor::accept`
#[cfg(feature = "tls")]
#[must_use]
pub fn is_client_incompatible(err: &std::io::Error) -> bool {
    err.get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|e| matches!(e, rustls::Error::PeerIncompatible(_)))
}

#[cfg(feature = "tls")]
/// Build the [`rustls::ServerConfig`] for the API listener.
///
/// Loads the certificate chain and private key from disk, and — when a client
/// CA is configured — a verifier that makes a valid client certificate
/// mandatory.
///
/// # Arguments
/// * `settings` - resolved TLS settings from [`resolve_tls_settings`]
///
/// # Errors
/// Returns [`TlsError::CertRead`], [`TlsError::KeyRead`], [`TlsError::KeyParse`],
/// [`TlsError::ClientCaRead`] or [`TlsError::ClientCaInvalid`] depending on which
/// piece of material failed to load, and [`TlsError::KeyExchangeConfig`] if
/// rustls rejects the key exchange mode. All are fatal at startup.
pub fn build_server_config(settings: &TlsSettings) -> Result<ServerConfig, TlsError> {
    let certs = CertificateDer::pem_file_iter(&settings.cert_path)
        .map_err(|e| TlsError::CertRead {
            path: settings.cert_path.clone(),
            reason: e.to_string(),
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| TlsError::CertRead {
            path: settings.cert_path.clone(),
            reason: e.to_string(),
        })?;

    let key = PrivateKeyDer::from_pem_file(&settings.key_path).map_err(|e| TlsError::KeyRead {
        path: settings.key_path.clone(),
        reason: e.to_string(),
    })?;

    let builder = server_config_builder(settings.key_exchange)?;

    let mut config = match &settings.client_ca_path {
        Some(ca_path) => builder
            .with_client_cert_verifier(build_client_verifier(ca_path)?)
            .with_single_cert(certs, key),
        None => builder.with_no_client_auth().with_single_cert(certs, key),
    }
    .map_err(|e| TlsError::KeyParse {
        path: settings.key_path.clone(),
        message: e.to_string(),
    })?;

    config.alpn_protocols = ALPN_PROTOCOLS.iter().map(|p| p.to_vec()).collect();

    Ok(config)
}

// ---------------------------------------------------------------------------
// Hot-reload (roadmap 06)
// ---------------------------------------------------------------------------

/// How often the certificate files are re-examined, in seconds.
///
/// Three file reads and three hashes a minute is negligible next to the cost of
/// a rotation that silently never takes effect.
pub const DEFAULT_RELOAD_INTERVAL_SECS: u64 = 60;

#[cfg(feature = "tls")]
/// Fingerprint the TLS material currently on disk.
///
/// Kubernetes `Secret` and projected volumes do not rewrite files in place —
/// they swap a `..data` symlink — so mtime and inode are both unreliable across
/// a renewal. Hashing the bytes is what actually detects the change.
///
/// The client CA is included so mTLS trust is part of the reloadable surface,
/// not just the server certificate.
///
/// # Arguments
/// * `settings` - the resolved TLS settings naming the files to hash
///
/// # Returns
/// A SHA-256 digest over the certificate, key and (when configured) client CA.
///
/// # Errors
/// Returns [`TlsError::CertRead`], [`TlsError::KeyRead`] or
/// [`TlsError::ClientCaRead`] if a file cannot be read. Callers polling for
/// changes should treat an error as "no change" and retry: a file is routinely
/// unreadable for a moment during a renewal.
pub fn fingerprint(settings: &TlsSettings) -> Result<[u8; 32], TlsError> {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();

    let cert = std::fs::read(&settings.cert_path).map_err(|e| TlsError::CertRead {
        path: settings.cert_path.clone(),
        reason: e.to_string(),
    })?;
    hasher.update(&cert);

    let key = std::fs::read(&settings.key_path).map_err(|e| TlsError::KeyRead {
        path: settings.key_path.clone(),
        reason: e.to_string(),
    })?;
    hasher.update(&key);

    if let Some(ca_path) = &settings.client_ca_path {
        let ca = std::fs::read(ca_path).map_err(|e| TlsError::ClientCaRead {
            path: ca_path.clone(),
            reason: e.to_string(),
        })?;
        hasher.update(&ca);
    }

    Ok(hasher.finalize().into())
}

#[cfg(feature = "tls")]
/// Holds the live [`rustls::ServerConfig`] and swaps it when the files change.
///
/// The accept loop reads [`TlsReloader::current`] once per connection, so a swap
/// affects new connections only — established ones finish under the certificate
/// they started with, which is what makes rotation non-disruptive.
///
/// # Failure behaviour
///
/// A reload that cannot be built is a **non-event**: the error is logged and the
/// existing configuration keeps serving. This is deliberate and differs from
/// startup, where bad TLS material is fatal. At startup, continuing would mean
/// silently serving plaintext; here there is already a working configuration in
/// memory, so retaining it is strictly safer than either failing or downgrading.
///
/// It also makes non-atomic renewals safe. A poll can easily observe a new
/// certificate alongside a not-yet-replaced key; that pair does not build, the
/// swap is skipped, and the next poll picks up the completed write.
#[derive(Debug)]
pub struct TlsReloader {
    settings: TlsSettings,
    config: RwLock<Arc<ServerConfig>>,
    last_fingerprint: RwLock<[u8; 32]>,
}

#[cfg(feature = "tls")]
impl TlsReloader {
    /// Build the initial configuration and capture its fingerprint.
    ///
    /// # Arguments
    /// * `settings` - resolved TLS settings
    ///
    /// # Errors
    /// Propagates any [`TlsError`] from [`build_server_config`]. Unlike a later
    /// reload, a failure here **is** fatal: there is no known-good config to
    /// fall back to.
    pub fn new(settings: TlsSettings) -> Result<Self, TlsError> {
        let config = Arc::new(build_server_config(&settings)?);
        // A fingerprint failure at startup cannot happen in practice — the files
        // were just read successfully — but treat it as "unknown" rather than
        // failing the server, so the first poll simply reloads.
        let fp = fingerprint(&settings).unwrap_or([0u8; 32]);

        Ok(Self {
            settings,
            config: RwLock::new(config),
            last_fingerprint: RwLock::new(fp),
        })
    }

    /// The configuration new connections should use.
    ///
    /// Cheap: clones an `Arc` while holding the read lock only for that clone,
    /// never across an `await`.
    #[must_use]
    pub fn current(&self) -> Arc<ServerConfig> {
        self.config
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Whether a reload interval enables reloading at all.
    ///
    /// Zero restores the startup-only behaviour of earlier releases.
    #[must_use]
    pub fn reloading_enabled(interval_secs: u64) -> bool {
        interval_secs > 0
    }

    /// Re-read the files and swap the live config if they changed and still build.
    ///
    /// # Returns
    /// `true` only when a new configuration was actually installed. An unchanged
    /// fingerprint, an unreadable file and a material that fails to build all
    /// return `false` and leave the current configuration serving.
    pub fn reload_if_changed(&self) -> bool {
        let current_fp = match fingerprint(&self.settings) {
            Ok(fp) => fp,
            Err(e) => {
                // Routine during a renewal; the next poll retries.
                debug!("TLS material not readable while polling for changes: {}", e);
                return false;
            }
        };

        {
            let last = self
                .last_fingerprint
                .read()
                .unwrap_or_else(|p| p.into_inner());
            if *last == current_fp {
                return false;
            }
        }

        let rebuilt = match build_server_config(&self.settings) {
            Ok(config) => config,
            Err(e) => {
                warn!(
                    "TLS material changed but the new configuration is not usable, \
continuing with the previous certificate: {}",
                    e
                );
                // Deliberately do NOT record the fingerprint: the write may still
                // be in progress, and the next poll must try again.
                return false;
            }
        };

        *self.config.write().unwrap_or_else(|p| p.into_inner()) = Arc::new(rebuilt);
        *self
            .last_fingerprint
            .write()
            .unwrap_or_else(|p| p.into_inner()) = current_fp;

        info!("reloaded TLS certificate material; new connections will use it");
        true
    }
}
