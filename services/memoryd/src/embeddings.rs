//! Local deterministic Turkish-safe trigram embeddings and optional OpenAI-compatible remote embedder.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::tokenize;

/// Default dimensionality for `LocalTrigramEmbedder`.
pub const DEFAULT_EMBEDDING_DIMS: usize = 256;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// Trait abstracting dense vector text embedding models.
pub trait Embedder: Send + Sync {
    fn dims(&self) -> usize;
    fn embed(&self, text: &str) -> Vec<f32>;
}

/// Deterministic FNV-1a 64-bit hash into a signed L2-normalized dense vector over
/// word tokens and overlapping character 3-grams (Turkish-safe via `tokenize()`).
#[derive(Debug, Clone)]
pub struct LocalTrigramEmbedder {
    dims: usize,
}

impl Default for LocalTrigramEmbedder {
    fn default() -> Self {
        Self {
            dims: DEFAULT_EMBEDDING_DIMS,
        }
    }
}

impl LocalTrigramEmbedder {
    pub fn new(dims: usize) -> Self {
        Self { dims: dims.max(1) }
    }
}

impl Embedder for LocalTrigramEmbedder {
    fn dims(&self) -> usize {
        self.dims
    }

    fn embed(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0_f32; self.dims];
        let tokens = tokenize(text);
        if tokens.is_empty() {
            return vec;
        }

        let mut feature_weights: HashMap<String, f32> = HashMap::new();
        for token in &tokens {
            *feature_weights.entry(format!("tok:{token}")).or_insert(0.0) += 2.0;

            let chars: Vec<char> = token.chars().collect();
            if chars.len() >= 3 {
                for window in chars.windows(3) {
                    let mut trigram = String::with_capacity(9);
                    trigram.push(window[0]);
                    trigram.push(window[1]);
                    trigram.push(window[2]);
                    *feature_weights.entry(trigram).or_insert(0.0) += 1.0;
                }
            }
        }

        for (feature, raw_weight) in &feature_weights {
            let hash = fnv1a_64(feature.as_bytes());
            let idx = (hash as usize) % self.dims;
            let sign = if (hash >> 8) & 1 == 0 {
                1.0_f32
            } else {
                -1.0_f32
            };
            let sublinear = 1.0_f32 + (*raw_weight).ln();
            vec[idx] += sign * sublinear;
        }

        l2_normalize(&mut vec);
        vec
    }
}

#[inline]
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn l2_normalize(vec: &mut [f32]) {
    let norm_sq: f32 = vec.iter().map(|v| v * v).sum();
    let norm = norm_sq.sqrt();
    if norm > f32::EPSILON && norm.is_finite() {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

/// Computes cosine similarity between two equal-length dense vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }

    let mut dot = 0.0_f32;
    let mut norm_a = 0.0_f32;
    let mut norm_b = 0.0_f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }

    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= f32::EPSILON || !denom.is_finite() {
        return 0.0;
    }

    (dot / denom).clamp(-1.0, 1.0)
}

/// Serializes an `f32` embedding slice into a little-endian byte vector for SQLite `BLOB` storage.
pub fn encode_embedding_blob(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * std::mem::size_of::<f32>());
    for &v in vec {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Deserializes a little-endian byte `BLOB` back into an `f32` embedding vector.
pub fn decode_embedding_blob(blob: &[u8]) -> Vec<f32> {
    blob.chunks_exact(std::mem::size_of::<f32>())
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

/// Optional OpenAI-compatible remote embedding client targeting `/v1/embeddings`
/// (e.g., local `llama.cpp` server or Ollama configured via `AIOS_EMBEDDING_URL`).
#[derive(Debug, Clone)]
pub struct OpenAiCompatEmbedder {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: Option<String>,
    dims: usize,
}

#[derive(Serialize)]
struct EmbeddingRequest<'a> {
    model: &'a str,
    input: &'a str,
}

#[derive(Deserialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingItem>,
}

#[derive(Deserialize)]
struct EmbeddingItem {
    embedding: Vec<f32>,
}

impl OpenAiCompatEmbedder {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>, dims: usize) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            client,
            base_url: base_url.into(),
            model: model.into(),
            api_key: None,
            dims: dims.max(1),
        }
    }

    pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
        let key = api_key.into();
        if !key.trim().is_empty() {
            self.api_key = Some(key);
        }
        self
    }

    /// Constructs an embedder from `AIOS_EMBEDDING_URL` (and optional `AIOS_EMBEDDING_MODEL`,
    /// `AIOS_EMBEDDING_DIMS`, `AIOS_EMBEDDING_API_KEY`). Returns `None` if `AIOS_EMBEDDING_URL` is unset.
    pub fn from_env() -> Option<Self> {
        let url = std::env::var("AIOS_EMBEDDING_URL").ok()?;
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }

        let model = std::env::var("AIOS_EMBEDDING_MODEL")
            .ok()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "nomic-embed-text".to_string());

        let dims = std::env::var("AIOS_EMBEDDING_DIMS")
            .ok()
            .and_then(|d| d.trim().parse::<usize>().ok())
            .filter(|&d| d > 0)
            .unwrap_or(768);

        let mut embedder = Self::new(trimmed.to_string(), model, dims);
        if let Ok(key) = std::env::var("AIOS_EMBEDDING_API_KEY") {
            embedder = embedder.with_api_key(key);
        }
        Some(embedder)
    }

    pub fn dims(&self) -> usize {
        self.dims
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn endpoint_url(&self) -> String {
        let trimmed = self.base_url.trim_end_matches('/');
        if trimmed.ends_with("/v1/embeddings") || trimmed.ends_with("/embeddings") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/v1/embeddings")
        }
    }

    /// Calls `{base_url}/v1/embeddings` asynchronously and returns the dense embedding vector.
    pub async fn embed_remote(&self, text: &str) -> Result<Vec<f32>, String> {
        let url = self.endpoint_url();
        let body = EmbeddingRequest {
            model: &self.model,
            input: text,
        };

        let mut req = self.client.post(&url).json(&body);
        if let Some(key) = &self.api_key {
            req = req.bearer_auth(key);
        }

        let resp = req
            .send()
            .await
            .map_err(|err| format!("remote embedding request to '{url}' failed: {err}"))?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(format!(
                "remote embedding endpoint '{url}' returned HTTP {status}: {err_body}"
            ));
        }

        let parsed: EmbeddingResponse = resp
            .json()
            .await
            .map_err(|err| format!("failed to parse embedding response from '{url}': {err}"))?;

        let mut vec = parsed
            .data
            .into_iter()
            .next()
            .map(|item| item.embedding)
            .ok_or_else(|| format!("remote embedding response from '{url}' had empty data"))?;

        if vec.is_empty() {
            return Err(format!(
                "remote embedding response from '{url}' returned zero-length vector"
            ));
        }

        l2_normalize(&mut vec);
        Ok(vec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigram_embedder_gives_high_similarity_for_turkish_agglutinative_forms() {
        let embedder = LocalTrigramEmbedder::default();
        assert_eq!(embedder.dims(), 256);

        let v_root = embedder.embed("İstanbul sözleşme tazminat");
        let v_inflected = embedder.embed("istanbul sözleşmedeki tazminatı");
        let v_unrelated = embedder.embed("PipeWire WebRTC acoustic echo cancellation");

        let sim_related = cosine_similarity(&v_root, &v_inflected);
        let sim_unrelated = cosine_similarity(&v_root, &v_unrelated);

        assert!(
            sim_related > 0.5,
            "expected high Turkish morphological similarity, got {sim_related}"
        );
        assert!(
            sim_related > sim_unrelated + 0.3,
            "related ({sim_related}) should strongly beat unrelated ({sim_unrelated})"
        );
    }

    #[test]
    fn blob_roundtrip_preserves_embedding_values() {
        let embedder = LocalTrigramEmbedder::default();
        let original = embedder.embed("Güvenli öğrenme ve çalışma");
        let blob = encode_embedding_blob(&original);
        assert_eq!(blob.len(), original.len() * 4);
        let decoded = decode_embedding_blob(&blob);
        assert_eq!(decoded, original);
    }

    #[tokio::test]
    async fn openai_compat_embedder_calls_v1_embeddings_and_normalizes() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = socket.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("POST /v1/embeddings "));

            let body = r#"{"data":[{"embedding":[3.0,4.0]}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(resp.as_bytes()).await.unwrap();
        });

        let embedder = OpenAiCompatEmbedder::new(
            format!("http://{addr}"),
            "nomic-embed-text",
            2,
        );
        assert_eq!(
            embedder.endpoint_url(),
            format!("http://{addr}/v1/embeddings")
        );

        let vec = embedder.embed_remote("merhaba dünya").await.unwrap();
        assert_eq!(vec.len(), 2);
        assert!((vec[0] - 0.6).abs() < 1e-5);
        assert!((vec[1] - 0.8).abs() < 1e-5);
        server.await.unwrap();
    }
}
