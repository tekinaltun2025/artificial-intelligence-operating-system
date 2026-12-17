//! Full-stack multi-daemon end-to-end integration tests over real Unix Domain Sockets.
//! Spins up `voiced`, `memoryd`, and `os-agentd` together and verifies the complete
//! Voice -> Agent -> Policy -> Memory -> Embedded Surface pipeline.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aios_policy::PolicyEngine;
use aios_protocol::{
    AgentResponse, AgentTurnRequest, ApprovalToken, CardType, EmbeddedLayout, JsonRpcRequest,
    MemoryDocument, SurfaceMode, VoiceEvent, uds_rpc_call,
};
use chrono::Utc;
use memoryd::MemoryDaemon;
use os_agentd::{AgentDaemon, MockOsToolBridge};
use serde_json::json;
use tempfile::tempdir;
use voiced::VoiceDaemon;

#[tokio::test]
async fn e2e_voice_ptt_tier0_command_and_barge_in_pipeline() {
    let tmp = tempdir().expect("create tempdir");
    let voiced_sock = tmp.path().join("voiced.sock");
    let agent_sock = tmp.path().join("agent.sock");
    let audit_path = tmp.path().join("audit.jsonl");

    let voiced = Arc::new(VoiceDaemon::with_mocks());
    let mut voice_events = voiced.subscribe_events();
    let voiced_handle = voiced.clone().serve_uds(voiced_sock.clone()).await.expect("start voiced");

    let policy = Arc::new(PolicyEngine::new("e2e-signing-secret", Some(audit_path.clone())));
    let tools = Arc::new(MockOsToolBridge::new());
    let agent = Arc::new(AgentDaemon::new(policy.clone(), tools.clone(), None));
    let agent_handle = agent.clone().serve_uds(agent_sock.clone()).await.expect("start agent");

    // 1. Push-to-Talk start & stop producing a Turkish Tier 0 command.
    let ptt_start = uds_rpc_call(&voiced_sock, &JsonRpcRequest::new("voice.ptt_start", json!({})))
        .await
        .expect("ptt_start rpc");
    assert_eq!(ptt_start.result.unwrap()["state"], "listening");

    let ptt_stop = uds_rpc_call(
        &voiced_sock,
        &JsonRpcRequest::new(
            "voice.ptt_stop",
            json!({ "simulated_transcript": "sesi %35 yap" }),
        ),
    )
    .await
    .expect("ptt_stop rpc");
    let transcript = ptt_stop.result.unwrap()["transcript"]
        .as_str()
        .expect("transcript string")
        .to_string();
    assert_eq!(transcript, "sesi %35 yap");

    // 2. Submit transcript to os-agentd and assert Tier 0 fast deterministic latency (< 300ms).
    let start = Instant::now();
    let turn_resp = uds_rpc_call(
        &agent_sock,
        &JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: transcript,
                silent_mode: false,
                approval_token: None,
            })
            .unwrap(),
        ),
    )
    .await
    .expect("agent.turn rpc");
    assert!(
        start.elapsed() < Duration::from_millis(300),
        "Tier 0 deterministic command exceeded 300ms budget"
    );

    let agent_resp: AgentResponse =
        serde_json::from_value(turn_resp.result.expect("agent result")).expect("parse AgentResponse");
    assert_eq!(agent_resp.surface_mode, SurfaceMode::Ambient);
    assert!(!agent_resp.spoken_text.is_empty());
    assert_eq!(agent_resp.cards[0].card_type, CardType::SystemControl);
    assert_eq!(tools.snapshot().volume, 35);

    // 3. Stream TTS response and immediately interrupt with barge-in.
    let speak_resp = uds_rpc_call(
        &voiced_sock,
        &JsonRpcRequest::new("voice.speak", json!({ "text": agent_resp.spoken_text })),
    )
    .await
    .expect("voice.speak rpc");
    assert_eq!(speak_resp.result.unwrap()["speaking"], true);

    tokio::time::sleep(Duration::from_millis(15)).await;
    let barge_resp = uds_rpc_call(
        &voiced_sock,
        &JsonRpcRequest::new("voice.barge_in", json!({ "reason": "user_voice_detected" })),
    )
    .await
    .expect("voice.barge_in rpc");
    assert_eq!(barge_resp.result.unwrap()["interrupted"], true);

    // Confirm a TtsInterrupted event was broadcast.
    let mut saw_interrupted = false;
    while let Ok(ev) = voice_events.try_recv() {
        if matches!(ev, VoiceEvent::TtsInterrupted { .. }) {
            saw_interrupted = true;
            break;
        }
    }
    assert!(saw_interrupted, "expected VoiceEvent::TtsInterrupted on barge-in");

    // 4. Laptop battery policy: drop below 20% -> wake-word auto-suspended; restore -> re-enabled.
    let low_batt = uds_rpc_call(
        &voiced_sock,
        &JsonRpcRequest::new("voice.set_battery", json!({ "percent": 15 })),
    )
    .await
    .expect("set_battery low");
    assert_eq!(low_batt.result.unwrap()["wake_word_enabled"], false);

    let ok_batt = uds_rpc_call(
        &voiced_sock,
        &JsonRpcRequest::new("voice.set_battery", json!({ "percent": 65 })),
    )
    .await
    .expect("set_battery ok");
    assert_eq!(ok_batt.result.unwrap()["wake_word_enabled"], true);

    voiced_handle.abort();
    agent_handle.abort();
}

#[tokio::test]
async fn e2e_memory_search_secret_block_split_embedded_and_tier2_gate() {
    let tmp = tempdir().expect("create tempdir");
    let memory_sock = tmp.path().join("memory.sock");
    let agent_sock = tmp.path().join("agent.sock");
    let audit_path = tmp.path().join("audit.jsonl");

    let memory = Arc::new(MemoryDaemon::new());
    let memory_handle = memory
        .clone()
        .serve_uds(memory_sock.clone())
        .await
        .expect("start memoryd");

    let policy = Arc::new(PolicyEngine::new("e2e-signing-secret", Some(audit_path.clone())));
    let tools = Arc::new(MockOsToolBridge::new());
    let agent = Arc::new(AgentDaemon::new(
        policy.clone(),
        tools.clone(),
        Some(memory_sock.clone()),
    ));
    let agent_handle = agent
        .clone()
        .serve_uds(agent_sock.clone())
        .await
        .expect("start agent");

    // 1. Secret path MUST be refused by memoryd with JSON-RPC error -32003.
    let secret_doc = MemoryDocument {
        id: "doc_secret".to_string(),
        path: "/home/user/.ssh/id_rsa".to_string(),
        title: "Private Key".to_string(),
        content: "-----BEGIN OPENSSH PRIVATE KEY-----".to_string(),
        tags: vec!["ssh".to_string()],
        updated_at: Utc::now(),
    };
    let secret_resp = uds_rpc_call(
        &memory_sock,
        &JsonRpcRequest::new("memory.index", serde_json::to_value(secret_doc).unwrap()),
    )
    .await
    .expect("secret index rpc");
    assert_eq!(secret_resp.error.expect("expected secret denial").code, -32003);

    // 2. Index a legitimate contract PDF and trigger a split-screen embedded surface via os-agentd.
    let contract_doc = MemoryDocument {
        id: "doc_contract_2026".to_string(),
        path: "/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf".to_string(),
        title: "Tedarik Sözleşmesi 2026".to_string(),
        content: "Madde 7.2 tek taraflı fesih cezası %20. Madde 11.4 sınırsız tazminat sorumluluğu içerir."
            .to_string(),
        tags: vec!["sözleşme".to_string(), "pdf".to_string()],
        updated_at: Utc::now(),
    };
    let idx_resp = uds_rpc_call(
        &memory_sock,
        &JsonRpcRequest::new("memory.index", serde_json::to_value(contract_doc).unwrap()),
    )
    .await
    .expect("contract index rpc");
    assert!(idx_resp.error.is_none());

    let doc_turn = uds_rpc_call(
        &agent_sock,
        &JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: "geçen haftaki sözleşme pdf belgesini aç ve özetle".to_string(),
                silent_mode: false,
                approval_token: None,
            })
            .unwrap(),
        ),
    )
    .await
    .expect("contract turn rpc");
    let doc_resp: AgentResponse =
        serde_json::from_value(doc_turn.result.expect("doc result")).unwrap();
    assert_eq!(doc_resp.surface_mode, SurfaceMode::Split);
    let embedded = doc_resp
        .embedded_surface
        .expect("expected embedded surface for PDF");
    assert_eq!(embedded.app_id, "org.gnome.Evince");
    assert_eq!(embedded.layout, EmbeddedLayout::Left70);
    assert_eq!(
        embedded.target.as_deref(),
        Some("/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf")
    );
    assert!(!tools.snapshot().launched_apps.is_empty());

    // 3. Tier 2 high-risk file delete MUST be blocked without approval token.
    let target_file = "/home/user/Documents/eski_rapor.txt";
    let denied_turn = uds_rpc_call(
        &agent_sock,
        &JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: format!("dosya sil {target_file}"),
                silent_mode: false,
                approval_token: None,
            })
            .unwrap(),
        ),
    )
    .await
    .expect("denied delete rpc");
    let denied_resp: AgentResponse =
        serde_json::from_value(denied_turn.result.expect("denied result")).unwrap();
    assert_eq!(denied_resp.cards[0].card_type, CardType::Approval);
    assert!(
        tools.snapshot().deleted_files.is_empty(),
        "file must NOT be deleted without approval token"
    );

    // 4. Obtain signed approval token via `agent.approve`, retry Tier 2 delete, and verify audit log.
    let approve_rpc = uds_rpc_call(
        &agent_sock,
        &JsonRpcRequest::new(
            "agent.approve",
            json!({
                "action": "files.delete",
                "target": target_file,
                "tier": 2
            }),
        ),
    )
    .await
    .expect("agent.approve rpc");
    let token: ApprovalToken =
        serde_json::from_value(approve_rpc.result.expect("token result")).unwrap();

    let allowed_turn = uds_rpc_call(
        &agent_sock,
        &JsonRpcRequest::new(
            "agent.turn",
            serde_json::to_value(AgentTurnRequest {
                utterance: format!("dosya sil {target_file}"),
                silent_mode: false,
                approval_token: Some(token),
            })
            .unwrap(),
        ),
    )
    .await
    .expect("allowed delete rpc");
    let allowed_resp: AgentResponse =
        serde_json::from_value(allowed_turn.result.expect("allowed result")).unwrap();
    assert_eq!(allowed_resp.cards[0].card_type, CardType::Summary);
    assert_eq!(tools.snapshot().deleted_files, vec![target_file.to_string()]);

    let audit_contents = std::fs::read_to_string(&audit_path).expect("read JSONL audit log");
    let audit_lines: Vec<&str> = audit_contents.lines().collect();
    assert!(
        audit_lines.len() >= 2,
        "expected both denied and allowed Tier 2 decisions in JSONL audit log"
    );

    memory_handle.abort();
    agent_handle.abort();
}
