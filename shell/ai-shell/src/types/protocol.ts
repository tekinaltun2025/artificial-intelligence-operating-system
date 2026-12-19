export type SurfaceMode = 'ambient' | 'split' | 'immersive';

export type EmbeddedLayout = 'left_70' | 'right_70' | 'fullscreen';

export type CardType =
  | 'summary'
  | 'action_list'
  | 'approval'
  | 'system_control'
  | 'embedded_surface'
  | 'media_or_timer';

export type CardSeverity = 'info' | 'medium' | 'high';

export type RiskTier = 0 | 1 | 2;

export interface CardAction {
  id: string;
  label: string;
  tier: RiskTier;
  tool?: string;
  target?: string;
  snippet?: string;
}

export interface MemorySearchHit {
  id: string;
  path: string;
  title: string;
  snippet: string;
  score: number;
}

export interface MemorySearchResponse {
  hits: MemorySearchHit[];
}

export interface CardItem {
  title: string;
  detail: string;
  severity?: CardSeverity;
}

export interface CardMetric {
  label: string;
  value: number;
  max?: number;
  unit?: string;
}

export interface Card {
  id: string;
  type: CardType;
  title: string;
  subtitle?: string;
  body?: string;
  status?: string;
  items?: CardItem[];
  actions?: CardAction[];
  table_columns?: string[];
  table_rows?: string[][];
  metrics?: CardMetric[];
}

export interface EmbeddedSurface {
  app_id: string;
  target?: string;
  layout: EmbeddedLayout;
}

export interface AgentResponse {
  turn_id: string;
  surface_mode: SurfaceMode;
  spoken_text: string;
  cards: Card[];
  embedded_surface?: EmbeddedSurface | null;
}

export interface ApprovalToken {
  token_id: string;
  action: string;
  target: string;
  tier: RiskTier;
  issued_at: string;
  signature: string;
}

export interface AgentTurnRequest {
  utterance: string;
  silent_mode?: boolean;
  approval_token?: ApprovalToken;
}

export interface AgentConfig {
  air_gapped_mode: boolean;
  local_llm_url: string;
  cloud_llm_url?: string | null;
  wake_word_enabled: boolean;
  local_llm_model?: string;
  cloud_api_key?: string | null;
  language?: 'tr' | 'en';
}

export interface McpToolDef {
  name: string;
  description: string;
  risk_tier: RiskTier;
}

export interface SystemTelemetry {
  battery_percent: number;
  battery_state: string;
  wifi_enabled: boolean;
  bluetooth_connected: boolean;
  power_profile: string;
  llm_ready: boolean;
  voice_models_ready: boolean;
  mcp_tools?: McpToolDef[];
  tpm2_present?: boolean;
  biometric_available?: boolean;
  active_jobs?: number;
}

export interface WifiNetwork {
  ssid: string;
  signal: number;
  security: string;
  in_use: boolean;
}

export interface WifiScanResult {
  ok: boolean;
  available: boolean;
  networks: WifiNetwork[];
  error?: string;
}

export interface WifiConnectResult {
  ok: boolean;
  ssid: string;
  summary: string;
}

export interface SnapshotInfo {
  id: string;
  label: string;
  target: string;
  backend: string;
  created_at: string;
  size_bytes: number;
}

export interface BackgroundJob {
  id: string;
  kind: string;
  title: string;
  status: 'running' | 'completed' | 'failed' | string;
  started_at: string;
  finished_at?: string | null;
  summary?: string | null;
}

export interface MemoryStats {
  document_count: number;
  watched_dirs: string[];
}

export interface ScreenAnalysisResult {
  ok: boolean;
  image_path: string;
  size_bytes?: number;
  used_vision_llm: boolean;
  analysis?: string;
  summary: string;
}

export interface LlmTestResult {
  ok: boolean;
  endpoint: string;
  latency_ms: number;
  status_code?: number;
  message: string;
}

export interface KernelStats {
  scheduler: {
    max_concurrency: number;
    active_slots: number;
    total_scheduled: number;
    total_tokens: number;
    per_agent_tokens: Record<string, number>;
  };
  contexts_count: number;
  blackboard_count: number;
  mcp_servers_count: number;
  trigger_events_count: number;
}

export interface A2AMessage {
  id: string;
  from_agent: string;
  to_agent: string;
  topic: string;
  payload: unknown;
  created_at: string;
}

export interface McpServerEntry {
  id: string;
  name: string;
  transport: string;
  endpoint: string;
  enabled: boolean;
}

export interface AmbientTriggerRule {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
}

export interface AmbientEvent {
  id: string;
  rule_id: string;
  severity: string;
  title: string;
  detail: string;
  suggested_command?: string | null;
  timestamp: string;
}

export interface SemanticViewResult {
  ok: boolean;
  view_name: string;
  path: string;
  linked_count: number;
  summary: string;
}

export interface InstalledApp {
  id: string;
  name: string;
  category: string;
  launch_id: string;
  kind: 'gui' | 'tui' | 'cli' | string;
}

export interface FsEntry {
  name: string;
  path: string;
  is_dir: boolean;
  size_bytes: number;
  modified_at: string;
}

export interface FsListResult {
  ok: boolean;
  path: string;
  home: string;
  parent: string | null;
  entries: FsEntry[];
}

export interface VoiceModelStatus {
  whisper_ready: boolean;
  piper_ready: boolean;
  vad_ready?: boolean;
  memory_ready?: boolean;
  whisper_model?: string;
  piper_voice?: string;
}

export type CatalogCategory =
  | 'AI Kodlama Ajanları'
  | 'Yerel LLM & Fine-Tuning'
  | 'Geliştirme & Otomasyon'
  | 'Sistem & Uzak Erişim'
  | (string & {});

export interface CatalogPackage {
  id: string;
  name: string;
  category: CatalogCategory;
  description: string;
  method: string;
  source: string;
  default_selected: boolean;
}

export interface CatalogInstallItemResult {
  id: string;
  name?: string;
  status: 'installed' | 'simulated' | 'skipped' | 'failed' | string;
  message?: string;
}

export interface CatalogInstallResult {
  ok: boolean;
  dry_run: boolean;
  installed: string[];
  failed: string[];
  results: CatalogInstallItemResult[];
  summary?: string;
}

export type VoiceState = 'idle' | 'listening' | 'processing' | 'speaking';

export type ShellUxState =
  | 'ambient'
  | 'listening'
  | 'streaming'
  | 'card_canvas'
  | 'embedded_split'
  | 'approval';

export interface VoiceModelsFetchResult {
  ok: boolean;
  voice_models_ready: boolean;
  summary: string;
}

export interface BluetoothDevice {
  mac: string;
  name: string;
  connected: boolean;
}

export interface BluetoothListResult {
  ok: boolean;
  devices: BluetoothDevice[];
  error?: string;
}

export interface AudioNode {
  id: number;
  name: string;
  is_default: boolean;
}

export interface AudioListResult {
  ok: boolean;
  sinks: AudioNode[];
  sources: AudioNode[];
  error?: string;
}

export interface DisplayOutput {
  name: string;
  description: string;
  enabled: boolean;
  scale: number;
  current_mode: string;
  modes: string[];
}

export interface DisplayListResult {
  ok: boolean;
  outputs: DisplayOutput[];
  night_light_active: boolean;
  error?: string;
}

export interface LoadedLlmModel {
  name: string;
  size_mb: number;
  size_vram_mb: number;
}

export interface SystemMetricsResult {
  ok: boolean;
  cpu_load_1m: number;
  cpu_cores: number;
  cpu_temp_c: number | null;
  ram_used_mb: number;
  ram_total_mb: number;
  disk_used_gb: number;
  disk_total_gb: number;
  gpu_name: string | null;
  vram_used_mb: number;
  vram_total_mb: number;
  loaded_models: LoadedLlmModel[];
}

export interface RecordingStatusResult {
  active: boolean;
  id?: string;
  label?: string;
  started_at?: string;
  audio_path?: string;
  video_path?: string | null;
}

export interface RecordingStopResult {
  ok: boolean;
  active: boolean;
  note_path?: string;
  has_transcript?: boolean;
  has_summary?: boolean;
  summary: string;
}

export interface VaultEntry {
  key: string;
  masked: string;
}

export interface PhysicalDisk {
  name: string;
  path: string;
  size_gb: number;
  model: string;
  transport: string;
  removable: boolean;
  is_running_os_disk: boolean;
}

export interface DiskInstallResult {
  ok: boolean;
  dry_run: boolean;
  target: string;
  output: string;
  summary: string;
}

export interface HardwareInfoResult {
  ok: boolean;
  gpus: string[];
  recommended_drivers: string[];
  power_profile: string;
  keyboard_layout: string;
  timezone: string;
  available_tools: string[];
}

export type IpcRequestMethod =
  | 'voice.ptt_start'
  | 'voice.ptt_stop'
  | 'voice.barge_in'
  | 'voice.speak'
  | 'voice.set_battery'
  | 'voice.get_state'
  | 'voice.get_models'
  | 'agent.turn'
  | 'agent.approve'
  | 'agent.get_config'
  | 'agent.set_config'
  | 'agent.get_telemetry'
  | 'agent.get_catalog'
  | 'agent.install_catalog'
  | 'agent.fetch_voice_models'
  | 'agent.wifi_scan'
  | 'agent.wifi_connect'
  | 'agent.list_snapshots'
  | 'agent.create_snapshot'
  | 'agent.restore_snapshot'
  | 'agent.analyze_screen'
  | 'agent.test_llm'
  | 'agent.list_jobs'
  | 'agent.kernel_stats'
  | 'agent.context_save'
  | 'agent.context_restore'
  | 'agent.context_list'
  | 'agent.a2a_post'
  | 'agent.a2a_read'
  | 'agent.mcp_list'
  | 'agent.mcp_upsert'
  | 'agent.mcp_remove'
  | 'agent.capability_issue'
  | 'agent.list_triggers'
  | 'agent.toggle_trigger'
  | 'agent.semantic_view_create'
  | 'agent.recall'
  | 'agent.list_installed_apps'
  | 'agent.fs_list'
  | 'agent.bt_list'
  | 'agent.bt_connect'
  | 'agent.audio_list'
  | 'agent.audio_set_default'
  | 'agent.display_list'
  | 'agent.display_apply'
  | 'agent.night_light'
  | 'agent.system_metrics'
  | 'agent.unload_llm'
  | 'agent.recording_status'
  | 'agent.recording_start'
  | 'agent.recording_stop'
  | 'agent.vault_list'
  | 'agent.vault_set'
  | 'agent.vault_delete'
  | 'agent.disk_list'
  | 'agent.disk_install'
  | 'agent.hardware_info'
  | 'agent.set_power_profile'
  | 'agent.set_keyboard_layout'
  | 'agent.install_drivers'
  | 'memory.index'
  | 'memory.search'
  | 'memory.stats'
  | 'surface.command';

export type IpcNotificationMethod =
  | 'voice.state_changed'
  | 'voice.transcript_partial'
  | 'voice.transcript_final'
  | 'voice.tts_interrupted'
  | 'agent.card_stream'
  | 'policy.audit_event';

export interface JsonRpcError {
  code: number;
  message: string;
  data?: unknown;
}

export interface JsonRpcRequest<P = Record<string, unknown>> {
  jsonrpc: '2.0';
  id: string;
  method: IpcRequestMethod;
  params?: P;
}

export interface JsonRpcResponse<R = unknown> {
  jsonrpc: '2.0';
  id: string;
  result?: R;
  error?: JsonRpcError;
}

export interface JsonRpcNotification<P = Record<string, unknown>> {
  jsonrpc: '2.0';
  method: IpcNotificationMethod;
  params: P;
}

export type SurfaceCommand =
  | { action: 'set_mode'; mode: SurfaceMode }
  | { action: 'launch_embedded'; app_id: string; target?: string; layout: EmbeddedLayout }
  | { action: 'focus_embedded'; app_id: string }
  | { action: 'close_embedded'; app_id: string }
  | { action: 'lock_screen' };

export interface VoiceStateNotificationParams {
  state: VoiceState;
  wake_word_enabled: boolean;
  battery_percent: number;
}

export interface TranscriptNotificationParams {
  text: string;
}

export interface TtsInterruptedNotificationParams {
  reason: string;
  elapsed_ms: number;
}

export interface PolicyAuditEventParams {
  action: string;
  target: string;
  tier: RiskTier;
  decision: 'allowed' | 'denied' | 'pending_approval';
  timestamp: string;
}
