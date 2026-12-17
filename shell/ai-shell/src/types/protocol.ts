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

export interface Card {
  id: string;
  type: CardType;
  title: string;
  subtitle?: string;
  body?: string;
  status?: string;
  items?: CardItem[];
  actions?: CardAction[];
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

export type VoiceState = 'idle' | 'listening' | 'processing' | 'speaking';

export type ShellUxState =
  | 'ambient'
  | 'listening'
  | 'streaming'
  | 'card_canvas'
  | 'embedded_split'
  | 'approval';

export type IpcRequestMethod =
  | 'voice.ptt_start'
  | 'voice.ptt_stop'
  | 'voice.barge_in'
  | 'voice.speak'
  | 'voice.set_battery'
  | 'voice.get_state'
  | 'agent.turn'
  | 'agent.approve'
  | 'memory.index'
  | 'memory.search'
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
  | { action: 'close_embedded'; app_id: string };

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
