import type {
  AgentConfig,
  AgentResponse,
  AgentTurnRequest,
  ApprovalToken,
  CardAction,
  CatalogInstallItemResult,
  CatalogInstallResult,
  CatalogPackage,
  IpcNotificationMethod,
  IpcRequestMethod,
  JsonRpcNotification,
  JsonRpcRequest,
  JsonRpcResponse,
  McpToolDef,
  MemorySearchHit,
  MemorySearchResponse,
  SurfaceCommand,
  SystemTelemetry,
  VoiceModelStatus,
  VoiceStateNotificationParams,
} from '../types/protocol';

export type ConnectionMode = 'connecting' | 'live' | 'demo';

export type NotificationHandler = (notification: JsonRpcNotification) => void;
export type ConnectionListener = (mode: ConnectionMode, endpoint: string) => void;

export interface DemoScenarioMeta {
  id: string;
  label: string;
  prompt: string;
  badge: string;
}

export const DEFAULT_MCP_TOOLS: McpToolDef[] = [
  {
    name: 'flatpak.list_apps',
    description: 'List installed Flatpak desktop applications',
    risk_tier: 0,
  },
  {
    name: 'flatpak.install_app',
    description: 'Install a Flatpak application (Tier 1 PolicyEngine gated)',
    risk_tier: 1,
  },
  {
    name: 'screen.capture_context',
    description: 'Capture current screen context via grim/portal (Tier 1 PolicyEngine gated)',
    risk_tier: 1,
  },
  {
    name: 'notes.quick_capture',
    description: 'Append a timestamped markdown note to quick-notes.md',
    risk_tier: 0,
  },
];

export const DEFAULT_PACKAGE_CATALOG: CatalogPackage[] = [
  // 1. AI Kodlama Ajanları (8)
  {
    id: 'claude-code',
    name: 'Claude Code',
    category: 'AI Kodlama Ajanları',
    description: 'Anthropic terminal tabanlı otonom kodlama ajanı CLI aracı.',
    method: 'npm',
    source: '@anthropic-ai/claude-code',
    default_selected: true,
  },
  {
    id: 'antigravity-agy',
    name: 'Antigravity (agy)',
    category: 'AI Kodlama Ajanları',
    description: 'Google Antigravity ajan orkestrasyon CLI ve çalışma ortamı.',
    method: 'apt',
    source: 'antigravity-agy',
    default_selected: true,
  },
  {
    id: 'opencode',
    name: 'OpenCode',
    category: 'AI Kodlama Ajanları',
    description: 'Çoklu model destekli açık kaynak terminal kodlama ajanı.',
    method: 'npm',
    source: 'opencode-ai',
    default_selected: true,
  },
  {
    id: 'openai-codex',
    name: 'OpenAI Codex',
    category: 'AI Kodlama Ajanları',
    description: 'OpenAI Codex CLI yerel kod üretimi ve düzenleme ajanı.',
    method: 'npm',
    source: '@openai/codex',
    default_selected: false,
  },
  {
    id: 'hermes',
    name: 'Hermes',
    category: 'AI Kodlama Ajanları',
    description: 'NousResearch Hermes otonom ajan ve araç yürütme paketi.',
    method: 'pip',
    source: 'hermes-agent',
    default_selected: false,
  },
  {
    id: 'openclaw',
    name: 'OpenClaw',
    category: 'AI Kodlama Ajanları',
    description: 'Sürekli çalışan kişisel asistan ve ajan geçidi.',
    method: 'npm',
    source: 'openclaw',
    default_selected: false,
  },
  {
    id: 'herdr',
    name: 'Herdr',
    category: 'AI Kodlama Ajanları',
    description: 'Çoklu ajan ve paralel görev gözetim orkestratörü.',
    method: 'cargo',
    source: 'herdr-cli',
    default_selected: false,
  },
  {
    id: 'claude-core-free',
    name: 'Claude Core Free',
    category: 'AI Kodlama Ajanları',
    description: 'Açık uçlu uyumlu uç nokta köprüsü ve ücretsiz çekirdek CLI.',
    method: 'script',
    source: 'claude-core-free',
    default_selected: false,
  },

  // 2. Yerel LLM & Fine-Tuning (6)
  {
    id: 'ollama',
    name: 'Ollama',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel GGUF/LLM modellerini tek komutla çalıştıran servis.',
    method: 'curl',
    source: 'https://ollama.com/install.sh',
    default_selected: true,
  },
  {
    id: 'lm-studio',
    name: 'LM Studio',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel LLM indirme, nicemleme ve API sunucusu masaüstü paketi.',
    method: 'appimage',
    source: 'lmstudio.ai/LM_Studio.AppImage',
    default_selected: false,
  },
  {
    id: 'open-webui',
    name: 'Open WebUI',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Ollama ve OpenAI uyumlu modeller için yerel web arayüzü.',
    method: 'pip',
    source: 'open-webui',
    default_selected: true,
  },
  {
    id: 'unsloth',
    name: 'Unsloth',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Düşük VRAM tüketimli hızlı LoRA/QLoRA model ince ayarı.',
    method: 'pip',
    source: 'unsloth',
    default_selected: false,
  },
  {
    id: 'bionci',
    name: 'Bionci',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel model değerlendirme, veri kümesi hazırlama ve ayar aracı.',
    method: 'pip',
    source: 'bionci',
    default_selected: false,
  },
  {
    id: 'tekno-router',
    name: 'Tekno Router',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel ve bulut LLM uç noktaları arasında akıllı istek yönlendirici.',
    method: 'npm',
    source: 'tekno-router',
    default_selected: false,
  },

  // 3. Geliştirme & Otomasyon (5)
  {
    id: 'vscode',
    name: 'VS Code',
    category: 'Geliştirme & Otomasyon',
    description: 'Visual Studio Code geliştirme ortamı (Microsoft APT deposu).',
    method: 'apt',
    source: 'code',
    default_selected: true,
  },
  {
    id: 'google-chrome',
    name: 'Google Chrome (Son Sürüm)',
    category: 'Geliştirme & Otomasyon',
    description: 'Google Chrome kararlı son sürüm web tarayıcı ve DevTools.',
    method: 'apt',
    source: 'google-chrome-stable',
    default_selected: true,
  },
  {
    id: 'magnitude',
    name: 'Magnitude',
    category: 'Geliştirme & Otomasyon',
    description: 'Görsel AI destekli uçtan uca tarayıcı test ve otomasyon çerçevesi.',
    method: 'npm',
    source: 'magnitude-test',
    default_selected: false,
  },
  {
    id: 'hex',
    name: 'Hex',
    category: 'Geliştirme & Otomasyon',
    description: 'Hızlı ikili dosya inceleme, hex düzenleyici ve geliştirici aracı.',
    method: 'cargo',
    source: 'hex',
    default_selected: false,
  },
  {
    id: 'kickside',
    name: 'Kickside',
    category: 'Geliştirme & Otomasyon',
    description: 'Proje iskeleti ve otomasyon iş akışı yardımcı CLI paketi.',
    method: 'npm',
    source: 'kickside',
    default_selected: false,
  },

  // 4. Sistem & Uzak Erişim (3)
  {
    id: 'remmina',
    name: 'Remmina',
    category: 'Sistem & Uzak Erişim',
    description: 'RDP, VNC, SPICE ve SSH destekli uzak masaüstü istemcisi.',
    method: 'apt',
    source: 'remmina',
    default_selected: false,
  },
  {
    id: 'gparted',
    name: 'GParted',
    category: 'Sistem & Uzak Erişim',
    description: 'Grafiksel disk bölümleme ve dosya sistemi yönetim aracı.',
    method: 'apt',
    source: 'gparted',
    default_selected: false,
  },
  {
    id: 'tailscale',
    name: 'Tailscale',
    category: 'Sistem & Uzak Erişim',
    description: 'WireGuard tabanlı sıfır yapılandırmalı mesh VPN ağı.',
    method: 'apt',
    source: 'tailscale',
    default_selected: true,
  },
];

export const DEMO_SCENARIOS: DemoScenarioMeta[] = [
  {
    id: 'bt-contract-pdf',
    label: 'Bluetooth + Sözleşme PDF',
    prompt: "Bluetooth kulaklığı bağla ve geçen haftaki sözleşme PDF'ini özetle",
    badge: 'Split %70 + Kartlar',
  },
  {
    id: 'brightness-60',
    label: 'Parlaklık %60',
    prompt: 'Ekran parlaklığını %60 yap ve sessiz profili aç',
    badge: 'Tier 0 Kontrol',
  },
  {
    id: 'tier2-delete',
    label: 'Tier 2 Dosya Silme Onayı',
    prompt: 'Eski yedek klasörünü (/home/user/Archive/2024-backups) kalıcı olarak sil',
    badge: 'Tier 2 Onay',
  },
  {
    id: 'focus-timer',
    label: 'Odak Zamanlayıcı & Medya',
    prompt: '25 dakikalık odak zamanlayıcısı başlat ve ambient sesi kıs',
    badge: 'Timer + Medya',
  },
];

interface PendingRpc {
  resolve: (value: unknown) => void;
  reject: (err: Error) => void;
  timer: number;
}

function makeId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `rpc-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

export class AiosIpcClient {
  private ws: WebSocket | null = null;
  private readonly endpoint: string;
  private mode: ConnectionMode = 'demo';
  private pending = new Map<string, PendingRpc>();
  private notificationListeners = new Set<NotificationHandler>();
  private connectionListeners = new Set<ConnectionListener>();
  private demoBrightness = 60;
  private demoVolume = 45;
  private demoBluetooth = true;
  private demoBatteryPercent = 84;
  private demoConfig: AgentConfig = {
    air_gapped_mode: true,
    local_llm_url: 'http://127.0.0.1:8080/v1/chat/completions',
    cloud_llm_url: '',
    wake_word_enabled: true,
  };

  constructor(endpoint?: string) {
    const envUrl =
      (import.meta as ImportMeta & { env?: Record<string, string | undefined> }).env
        ?.VITE_AIOS_WS_URL;
    this.endpoint = endpoint ?? envUrl ?? 'ws://127.0.0.1:7420/rpc';
  }

  getConnectionMode(): ConnectionMode {
    return this.mode;
  }

  getEndpoint(): string {
    return this.endpoint;
  }

  connect(): void {
    if (typeof WebSocket === 'undefined') {
      this.setMode('demo');
      return;
    }
    if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
      return;
    }

    this.setMode('connecting');
    try {
      const socket = new WebSocket(this.endpoint);
      this.ws = socket;

      const connectTimeout = window.setTimeout(() => {
        if (socket.readyState !== WebSocket.OPEN) {
          socket.close();
          this.setMode('demo');
        }
      }, 900);

      socket.onopen = () => {
        window.clearTimeout(connectTimeout);
        this.setMode('live');
      };

      socket.onmessage = (event) => {
        this.handleMessage(String(event.data));
      };

      socket.onerror = () => {
        window.clearTimeout(connectTimeout);
        this.setMode('demo');
      };

      socket.onclose = () => {
        window.clearTimeout(connectTimeout);
        this.ws = null;
        for (const [id, entry] of this.pending.entries()) {
          window.clearTimeout(entry.timer);
          entry.reject(new Error('IPC socket closed'));
          this.pending.delete(id);
        }
        this.setMode('demo');
      };
    } catch {
      this.setMode('demo');
    }
  }

  disconnect(): void {
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    this.setMode('demo');
  }

  onNotification(handler: NotificationHandler): () => void {
    this.notificationListeners.add(handler);
    return () => {
      this.notificationListeners.delete(handler);
    };
  }

  onConnectionChange(handler: ConnectionListener): () => void {
    this.connectionListeners.add(handler);
    handler(this.mode, this.endpoint);
    return () => {
      this.connectionListeners.delete(handler);
    };
  }

  async call<R = unknown>(method: IpcRequestMethod, params: Record<string, unknown> = {}): Promise<R> {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      const id = makeId();
      const payload: JsonRpcRequest = {
        jsonrpc: '2.0',
        id,
        method,
        params,
      };
      return new Promise<R>((resolve, reject) => {
        const timer = window.setTimeout(() => {
          this.pending.delete(id);
          reject(new Error(`JSON-RPC timeout for ${method}`));
        }, 10000);

        this.pending.set(id, {
          resolve: (val) => resolve(val as R),
          reject,
          timer,
        });
        this.ws!.send(JSON.stringify(payload));
      });
    }

    return this.simulateLocalRpc(method, params) as Promise<R>;
  }

  async submitTurn(req: AgentTurnRequest): Promise<AgentResponse> {
    return this.call<AgentResponse>('agent.turn', { ...req });
  }

  async approveAction(action: CardAction, token: ApprovalToken): Promise<AgentResponse> {
    return this.call<AgentResponse>('agent.approve', {
      action,
      approval_token: token,
    });
  }

  async sendSurfaceCommand(command: SurfaceCommand): Promise<{ ok: boolean }> {
    return this.call<{ ok: boolean }>('surface.command', { ...command });
  }

  async pttStart(): Promise<void> {
    await this.call('voice.ptt_start', {});
  }

  async pttStop(): Promise<void> {
    await this.call('voice.ptt_stop', {});
  }

  async bargeIn(): Promise<void> {
    await this.call('voice.barge_in', { reason: 'user_interrupt' });
  }

  async getVoiceState(): Promise<VoiceStateNotificationParams> {
    return this.call<VoiceStateNotificationParams>('voice.get_state', {});
  }

  async getConfig(): Promise<AgentConfig> {
    return this.call<AgentConfig>('agent.get_config', {});
  }

  async setConfig(cfg: AgentConfig): Promise<AgentConfig> {
    const result = await this.call<AgentConfig | { ok?: boolean; config?: AgentConfig }>(
      'agent.set_config',
      { ...cfg },
    );
    if (result && 'air_gapped_mode' in result) {
      return result;
    }
    if (result && 'config' in result && result.config) {
      return result.config;
    }
    return { ...cfg };
  }

  async getTelemetry(): Promise<SystemTelemetry> {
    return this.call<SystemTelemetry>('agent.get_telemetry', {});
  }

  async getCatalog(): Promise<CatalogPackage[]> {
    const result = await this.call<CatalogPackage[] | { packages?: CatalogPackage[] }>(
      'agent.get_catalog',
      {},
    );
    if (Array.isArray(result)) {
      return result;
    }
    if (result && Array.isArray(result.packages) && result.packages.length > 0) {
      return result.packages;
    }
    return DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg }));
  }

  async installCatalog(packages: string[], dryRun = false): Promise<CatalogInstallResult> {
    return this.call<CatalogInstallResult>('agent.install_catalog', {
      packages,
      dry_run: dryRun,
    });
  }

  async getVoiceModels(): Promise<VoiceModelStatus> {
    return this.call<VoiceModelStatus>('voice.get_models', {});
  }

  async searchMemory(query: string, limit = 5): Promise<MemorySearchHit[]> {
    const result = await this.call<MemorySearchResponse | MemorySearchHit[]>('memory.search', {
      query,
      limit,
    });
    if (Array.isArray(result)) {
      return result.slice(0, limit);
    }
    return (result?.hits ?? []).slice(0, limit);
  }

  private setMode(next: ConnectionMode): void {
    this.mode = next;
    for (const listener of this.connectionListeners) {
      listener(next, this.endpoint);
    }
  }

  private emitNotification(method: IpcNotificationMethod, params: Record<string, unknown>): void {
    const note: JsonRpcNotification = {
      jsonrpc: '2.0',
      method,
      params,
    };
    for (const listener of this.notificationListeners) {
      listener(note);
    }
  }

  private handleMessage(raw: string): void {
    const lines = raw.split('\n').filter((line) => line.trim().length > 0);
    for (const line of lines) {
      try {
        const msg = JSON.parse(line) as Partial<JsonRpcResponse & JsonRpcNotification>;
        if (typeof msg.id === 'string') {
          const entry = this.pending.get(msg.id);
          if (!entry) continue;
          window.clearTimeout(entry.timer);
          this.pending.delete(msg.id);
          if (msg.error) {
            entry.reject(new Error(`${msg.error.code}: ${msg.error.message}`));
          } else {
            entry.resolve(msg.result);
          }
        } else if (typeof msg.method === 'string') {
          for (const listener of this.notificationListeners) {
            listener(msg as JsonRpcNotification);
          }
        }
      } catch {
        // Ignore malformed non-JSON frames from bridge
      }
    }
  }

  private async simulateLocalRpc(
    method: IpcRequestMethod,
    params: Record<string, unknown>,
  ): Promise<unknown> {
    switch (method) {
      case 'voice.ptt_start':
        this.emitNotification('voice.state_changed', {
          state: 'listening',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.ptt_stop':
        this.emitNotification('voice.state_changed', {
          state: 'processing',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.barge_in':
        this.emitNotification('voice.tts_interrupted', {
          reason: String(params.reason ?? 'user_barge_in'),
          elapsed_ms: 420,
        });
        this.emitNotification('voice.state_changed', {
          state: 'idle',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.get_state':
        return {
          state: 'idle',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        };

      case 'agent.get_config':
        return { ...this.demoConfig };

      case 'agent.set_config': {
        const nextConfig: AgentConfig = {
          air_gapped_mode:
            typeof params.air_gapped_mode === 'boolean'
              ? params.air_gapped_mode
              : this.demoConfig.air_gapped_mode,
          local_llm_url:
            typeof params.local_llm_url === 'string' && params.local_llm_url.trim().length > 0
              ? params.local_llm_url.trim()
              : this.demoConfig.local_llm_url,
          cloud_llm_url:
            typeof params.cloud_llm_url === 'string'
              ? params.cloud_llm_url.trim()
              : params.cloud_llm_url === null
                ? ''
                : (this.demoConfig.cloud_llm_url ?? ''),
          wake_word_enabled:
            typeof params.wake_word_enabled === 'boolean'
              ? params.wake_word_enabled
              : this.demoConfig.wake_word_enabled,
        };
        const wakeChanged = nextConfig.wake_word_enabled !== this.demoConfig.wake_word_enabled;
        this.demoConfig = nextConfig;
        if (wakeChanged) {
          this.emitNotification('voice.state_changed', {
            state: 'idle',
            wake_word_enabled: nextConfig.wake_word_enabled,
            battery_percent: this.demoBatteryPercent,
          });
        }
        return { ...this.demoConfig };
      }

      case 'agent.get_telemetry':
        return {
          battery_percent: this.demoBatteryPercent,
          battery_state: 'discharging',
          wifi_enabled: !this.demoConfig.air_gapped_mode,
          bluetooth_connected: this.demoBluetooth,
          power_profile: this.demoBatteryPercent < 20 ? 'power-saver' : 'balanced',
          llm_ready: true,
          voice_models_ready: true,
          mcp_tools: DEFAULT_MCP_TOOLS,
        } satisfies SystemTelemetry;

      case 'voice.get_models':
        return {
          whisper_ready: true,
          piper_ready: true,
          vad_ready: true,
          memory_ready: true,
          whisper_model: 'ggml-small-q5_1',
          piper_voice: 'tr_TR-dfki-medium',
        } satisfies VoiceModelStatus;

      case 'agent.get_catalog':
        return DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg }));

      case 'agent.install_catalog':
        return this.buildDemoCatalogInstall(
          Array.isArray(params.packages) ? params.packages.map((id) => String(id)) : [],
          Boolean(params.dry_run),
        );

      case 'surface.command':
        return { ok: true, applied: params };

      case 'agent.approve': {
        const action = (params.action ?? {}) as Partial<CardAction>;
        const target = action.target ?? '/home/user/Archive/2024-backups';
        this.emitNotification('policy.audit_event', {
          action: action.tool ?? action.id ?? 'approved_action',
          target,
          tier: 2,
          decision: 'allowed',
          timestamp: new Date().toISOString(),
        });
        return {
          turn_id: makeId(),
          surface_mode: 'ambient',
          spoken_text: 'Onay doğrulandı, işlem güvenli denetim kaydıyla tamamlandı.',
          embedded_surface: null,
          cards: [
            {
              id: `done-${Date.now()}`,
              type: 'summary',
              title: 'Tier 2 İşlem Tamamlandı',
              subtitle: action.label ?? 'Onaylı Sistem Eylemi',
              status: 'verified',
              body: `${target} üzerindeki işlem imza doğrulaması ile yürütüldü ve denetim günlüğüne yazıldı.`,
              items: [
                {
                  title: 'Denetim İzi',
                  detail: `Tool: ${action.tool ?? 'os.policy.exec'} • İmza doğrulandı`,
                  severity: 'info',
                },
              ],
            },
          ],
        } satisfies AgentResponse;
      }

      case 'agent.turn':
        return this.buildDemoTurnResponse(
          String(params.utterance ?? ''),
          Boolean(params.silent_mode),
        );

      case 'memory.search':
        return this.buildDemoMemorySearch(
          String(params.query ?? ''),
          typeof params.limit === 'number' ? params.limit : 5,
        );

      default:
        return { ok: true };
    }
  }

  private buildDemoCatalogInstall(packages: string[], dryRun: boolean): CatalogInstallResult {
    const uniqueIds = Array.from(new Set(packages.filter((id) => id.trim().length > 0)));
    const catalogById = new Map(DEFAULT_PACKAGE_CATALOG.map((pkg) => [pkg.id, pkg]));

    const results: CatalogInstallItemResult[] = uniqueIds.map((id) => {
      const pkg = catalogById.get(id);
      if (!pkg) {
        return {
          id,
          status: 'failed',
          message: 'Katalogda eşleşen paket bulunamadı.',
        };
      }
      return {
        id: pkg.id,
        name: pkg.name,
        status: dryRun ? 'simulated' : 'installed',
        message: dryRun
          ? `Dry-run doğrulandı (${pkg.method}: ${pkg.source})`
          : `Demo kurulumu tamamlandı (${pkg.method}: ${pkg.source})`,
      };
    });

    const installed = results
      .filter((item) => item.status === 'installed' || item.status === 'simulated')
      .map((item) => item.id);
    const failed = results
      .filter((item) => item.status === 'failed')
      .map((item) => item.id);

    const summary =
      uniqueIds.length === 0
        ? 'Kurulacak paket seçilmedi.'
        : dryRun
          ? `${installed.length} paket için kurulum planı doğrulandı (dry-run).`
          : `${installed.length} paket başarıyla işlendi${failed.length > 0 ? `, ${failed.length} hata` : ''}.`;

    return {
      ok: failed.length === 0,
      dry_run: dryRun,
      installed,
      failed,
      results,
      summary,
    };
  }

  private buildDemoMemorySearch(query: string, limit: number): MemorySearchResponse {
    const normalized = query.trim().toLocaleLowerCase('tr-TR');
    const tokens = normalized.split(/\s+/).filter((t) => t.length > 0 && t !== '*');

    const corpus: MemorySearchHit[] = [
      {
        id: 'mem-contract-pdf',
        path: '/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf',
        title: 'Tedarik Sözleşmesi 2026',
        snippet:
          'Madde 8.2: 30 gün önceden bildirim yapılmazsa kalan yıllık bedelin %18 oranında tek taraflı fesih cezası uygulanır.',
        score: 0.96,
      },
      {
        id: 'mem-contract-notes',
        path: '/home/user/Notes/Tedarik_Risk_Ozeti.md',
        title: 'Tedarik Risk Özeti & Hukuk Notları',
        snippet:
          'Alt yüklenici erişim loglarının 36 ay boyunca AB bölgesinde saklanması ve denetime açık tutulması gerekiyor.',
        score: 0.91,
      },
      {
        id: 'mem-pipewire-aec',
        path: '/etc/pipewire/pipewire.conf.d/99-aios-aec.conf',
        title: 'PipeWire WebRTC AEC Yapılandırması',
        snippet:
          'aios_mic_clean ve aios_speaker_ref düğümleri ile hoparlörden çıkan TTS sesinin Silero VAD ve STT motoruna sızması engellenir.',
        score: 0.87,
      },
      {
        id: 'mem-aios-arch',
        path: '/home/user/Projects/ai-native-os/docs/architecture.md',
        title: 'Aether AI OS Mimari Tasarım Belgesi',
        snippet:
          'Niri Wayland compositor, wlr-layer-shell tabanlı ai-shell, os-agentd politika katmanı ve memoryd hibrit FTS5/vektör arama servisi.',
        score: 0.84,
      },
      {
        id: 'mem-q4-budget',
        path: '/home/user/Documents/Q4_Butce_Plani_2026.md',
        title: 'Q4 Bütçe Planı ve Altyapı Giderleri',
        snippet:
          'Donanım, bulut yedekleme ve yıllık yazılım lisans yenileme kalemleri toplamı %12 optimizasyon hedefiyle güncellendi.',
        score: 0.79,
      },
      {
        id: 'mem-backup-readme',
        path: '/home/user/Archive/2024-backups/README.txt',
        title: '2024 Yedek Arşivi Manifestosu',
        snippet:
          'Eski çalışma alanı anlık görüntüleri (142 dosya, 3.8 GB). Kalıcı silme işlemleri Tier 2 imza onayı gerektirir.',
        score: 0.74,
      },
    ];

    const scored = corpus
      .map((hit) => {
        if (tokens.length === 0) {
          return { hit, matchScore: hit.score };
        }
        const hay = `${hit.title} ${hit.path} ${hit.snippet}`.toLocaleLowerCase('tr-TR');
        const matched = tokens.filter((tok) => hay.includes(tok)).length;
        if (matched === 0) return null;
        return { hit, matchScore: hit.score + matched };
      })
      .filter((entry): entry is { hit: MemorySearchHit; matchScore: number } => entry !== null)
      .sort((a, b) => b.matchScore - a.matchScore)
      .slice(0, Math.max(1, limit))
      .map((entry) => entry.hit);

    return { hits: scored };
  }

  private buildDemoTurnResponse(utterance: string, silentMode: boolean): AgentResponse {
    const q = utterance.toLocaleLowerCase('tr-TR');
    const turnId = makeId();

    if (q.includes('not al') || q.includes('note:')) {
      const noteText = utterance.replace(/^(not al:|not al|note:)\s*/i, '').trim() || 'hızlı görev';
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode ? '' : `Not kaydedildi: ${noteText}`,
        embedded_surface: null,
        cards: [
          {
            id: 'card-mcp-note',
            type: 'summary',
            title: 'Hızlı Not Kaydedildi',
            subtitle: 'MCP • notes.quick_capture (Tier 0)',
            status: 'captured',
            body: `quick-notes.md dosyasına zaman damgalı not eklendi: "${noteText}"`,
            items: [
              {
                title: 'Hedef Dosya',
                detail: '/tmp/aios-notes/quick-notes.md',
                severity: 'info',
              },
            ],
          },
        ],
      };
    }

    if (
      q.includes('yüklü uygulamalar') ||
      q.includes('yuklu uygulamalar') ||
      q.includes('list apps')
    ) {
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode ? '' : 'Yüklü Flatpak uygulamaları listelendi.',
        embedded_surface: null,
        cards: [
          {
            id: 'card-mcp-flatpak-list',
            type: 'action_list',
            title: 'Yüklü Flatpak Uygulamaları',
            subtitle: 'MCP • flatpak.list_apps (Tier 0)',
            status: 'ready',
            body: 'Flatpak ortamında algılanan masaüstü uygulamaları aşağıda listelenir.',
            actions: [
              {
                id: 'app-evince',
                label: 'Evince Belge Görüntüleyici (org.gnome.Evince)',
                tier: 0,
                tool: 'surface.command',
                target: 'split',
              },
              {
                id: 'app-firefox',
                label: 'Firefox Web Tarayıcı (org.mozilla.firefox)',
                tier: 0,
                tool: 'surface.command',
                target: 'split',
              },
            ],
          },
        ],
      };
    }

    if (
      q.includes('ekran') &&
      (q.includes('hata') || q.includes('açıkla') || q.includes('acikla') || q.includes('capture'))
    ) {
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode ? '' : 'Ekran bağlamı yakalandı ve incelendi.',
        embedded_surface: null,
        cards: [
          {
            id: 'card-mcp-screen-context',
            type: 'summary',
            title: 'Ekran Bağlamı Analizi',
            subtitle: 'MCP • screen.capture_context (Tier 1)',
            status: 'captured',
            body: 'Wayland oturumundan ekran bağlamı yakalandı. Etkin yüzeyde kritik bir sistem hatası saptanmadı.',
            items: [
              {
                title: 'Yakalama Kaynağı',
                detail: 'grim / xdg-desktop-portal-wlr • eDP-1',
                severity: 'info',
              },
            ],
          },
        ],
      };
    }

    if (q.includes('pil') || q.includes('batarya') || q.includes('battery')) {
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode
          ? ''
          : `Pil seviyesi yüzde ${this.demoBatteryPercent}, güç profili dengeli modda.`,
        embedded_surface: null,
        cards: [
          {
            id: 'card-sys-battery',
            type: 'system_control',
            title: 'Pil & Sistem Durumu',
            subtitle: 'Tier 0 UPower + PowerProfiles',
            status: 'ready',
            body: `Pil %${this.demoBatteryPercent} (deşarj). Wake-Word %20 eşiğinin üzerinde olduğu için etkin.`,
            items: [
              {
                title: 'Pil Seviyesi',
                detail: `%${this.demoBatteryPercent} • ${this.demoBatteryPercent < 20 ? 'Güç Tasarrufu' : 'Normal'}`,
                severity: this.demoBatteryPercent < 20 ? 'high' : 'info',
              },
              {
                title: 'Güç Profili',
                detail: this.demoBatteryPercent < 20 ? 'power-saver' : 'balanced',
                severity: 'info',
              },
            ],
            actions: [
              {
                id: 'sys-power-saver',
                label: 'Güç Tasarrufu Profilini Etkinleştir',
                tier: 0,
                tool: 'power.set_profile',
                target: 'power-saver',
              },
            ],
          },
        ],
      };
    }

    if (q.includes('sil') || q.includes('delete') || q.includes('onay') || q.includes('backup')) {
      this.emitNotification('policy.audit_event', {
        action: 'fs.delete_recursive',
        target: '/home/user/Archive/2024-backups',
        tier: 2,
        decision: 'pending_approval',
        timestamp: new Date().toISOString(),
      });
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode
          ? ''
          : 'Bu işlem geri alınamaz. Devam etmeden önce Tier 2 onayınızı bekliyorum.',
        embedded_surface: null,
        cards: [
          {
            id: 'card-tier2-delete',
            type: 'approval',
            title: 'Kalıcı Klasör Silme Onayı',
            subtitle: 'Tier 2 • Geri Alınamaz İşlem',
            status: 'awaiting_approval',
            body: '/home/user/Archive/2024-backups dizini ve içindeki 142 dosya (3.8 GB) kalıcı olarak silinecek.',
            items: [
              {
                title: 'Hedef Dizin',
                detail: '/home/user/Archive/2024-backups',
                severity: 'high',
              },
              {
                title: 'Politika Kontrolü',
                detail: 'aios-policy: ~/.ssh, ~/.gnupg, /etc kara listesi dışında ancak Tier 2 onay zorunlu.',
                severity: 'medium',
              },
            ],
            actions: [
              {
                id: 'approve-delete-backups',
                label: 'Onayla ve Kalıcı Sil',
                tier: 2,
                tool: 'fs.delete_recursive',
                target: '/home/user/Archive/2024-backups',
              },
              {
                id: 'move-to-quarantine',
                label: 'Bunun Yerine Karantinaya Taşı',
                tier: 1,
                tool: 'fs.quarantine',
                target: '/home/user/Archive/2024-backups',
              },
            ],
          },
        ],
      };
    }

    if (q.includes('parlak') || q.includes('brightness') || q.includes('%60') || q.includes('ses')) {
      this.demoBrightness = 60;
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode ? '' : 'Ekran parlaklığı yüzde altmışa ayarlandı.',
        embedded_surface: null,
        cards: [
          {
            id: 'card-sys-brightness',
            type: 'system_control',
            title: 'Sistem & Donanım Kontrolü',
            subtitle: 'Tier 0 Deterministik Yönlendirme',
            status: 'applied',
            body: 'Parlaklık %60 olarak uygulandı. Anlık donanım parametrelerini aşağıdan ince ayarlayabilirsiniz.',
            items: [
              {
                title: 'Ekran Parlaklığı',
                detail: `${this.demoBrightness}% (eDP-1 • HiDPI)`,
                severity: 'info',
              },
              {
                title: 'Ses Çıkışı',
                detail: `${this.demoVolume}% (PipeWire AEC Aktif)`,
                severity: 'info',
              },
              {
                title: 'Bluetooth Ses',
                detail: this.demoBluetooth ? 'Bağlı • Sony WH-1000XM5' : 'Hazır',
                severity: 'info',
              },
            ],
            actions: [
              {
                id: 'sys-quiet-profile',
                label: 'Sessiz Güç Profili',
                tier: 0,
                tool: 'power.set_profile',
                target: 'power-saver',
              },
              {
                id: 'sys-dnd-toggle',
                label: 'Bildirimleri Sustur',
                tier: 0,
                tool: 'shell.dnd',
                target: 'on',
              },
            ],
          },
        ],
      };
    }

    if (q.includes('zamanlay') || q.includes('timer') || q.includes('odak') || q.includes('medya')) {
      return {
        turn_id: turnId,
        surface_mode: 'ambient',
        spoken_text: silentMode ? '' : '25 dakikalık odak zamanlayıcısı başlatıldı.',
        embedded_surface: null,
        cards: [
          {
            id: 'card-focus-timer',
            type: 'media_or_timer',
            title: 'Odak Zamanlayıcısı',
            subtitle: 'Derin Çalışma Oturumu • 25:00',
            status: 'running',
            body: 'PipeWire ambient ses kanalı %25 seviyesinde tutuluyor; arka plan bildirimleri ertelendi.',
            items: [
              {
                title: 'Kalan Süre',
                detail: '25:00',
                severity: 'info',
              },
              {
                title: 'Arka Plan Sesi',
                detail: 'Lo-Fi Obsidian Stream • PipeWire AEC Korumalı',
                severity: 'info',
              },
            ],
            actions: [
              {
                id: 'timer-toggle',
                label: 'Duraklat / Sürdür',
                tier: 0,
                tool: 'timer.toggle',
                target: 'focus-25',
              },
              {
                id: 'timer-reset',
                label: 'Sıfırla',
                tier: 0,
                tool: 'timer.reset',
                target: 'focus-25',
              },
            ],
          },
        ],
      };
    }

    // Default / "Bluetooth + Sözleşme PDF" full multi-card + split embedded surface scenario
    this.demoBluetooth = true;
    return {
      turn_id: turnId,
      surface_mode: 'split',
      spoken_text: silentMode
        ? ''
        : 'Sony kulaklık bağlandı ve sözleşme PDF’i sol alana açıldı. İki kritik risk maddesi buldum.',
      embedded_surface: {
        app_id: 'org.gnome.Evince',
        target: '/home/user/Documents/Tedarik_Sozlesmesi_2026.pdf',
        layout: 'left_70',
      },
      cards: [
        {
          id: 'card-contract-summary',
          type: 'summary',
          title: 'Tedarik Sözleşmesi — Özet & Riskler',
          subtitle: 'memoryd • Tedarik_Sozlesmesi_2026.pdf',
          status: 'ready',
          body: '42 sayfalık tedarik sözleşmesi tarandı. Ödeme vadesi ve fesih tazminatı maddeleri öne çıkıyor.',
          items: [
            {
              title: 'Madde 8.2 — Tek Taraflı Fesih Cezası',
              detail: '30 gün önceden bildirim yapılmazsa kalan yıllık bedelin %18’i oranında ceza öngörülüyor.',
              severity: 'high',
            },
            {
              title: 'Madde 12.1 — Veri Saklama & Denetim',
              detail: 'Alt yüklenici loglarının 36 ay AB bölgesinde tutulması zorunlu.',
              severity: 'medium',
            },
            {
              title: 'Bluetooth Bağlantısı',
              detail: 'Sony WH-1000XM5 (LDAC) bağlandı; PipeWire WebRTC AEC aktif.',
              severity: 'info',
            },
          ],
        },
        {
          id: 'card-contract-actions',
          type: 'action_list',
          title: 'Önerilen Sonraki Adımlar',
          subtitle: 'Bağlamsal Eylemler',
          status: 'interactive',
          actions: [
            {
              id: 'send-legal-email',
              label: 'Hukuk Ekibine Risk Özeti Gönder',
              tier: 2,
              tool: 'mail.send_summary',
              target: 'hukuk@sirket.example',
            },
            {
              id: 'export-markdown-notes',
              label: 'Özet Notunu Belleğe Kaydet',
              tier: 1,
              tool: 'memory.index',
              target: '/home/user/Notes/Tedarik_Risk_Ozeti.md',
            },
          ],
        },
        {
          id: 'card-embedded-evince',
          type: 'embedded_surface',
          title: 'Gömülü Uygulama Yüzeyi',
          subtitle: 'org.gnome.Evince • Çerçevesiz %70',
          status: 'split',
          body: 'Geleneksel PDF okuyucu Wayland yüzeyine gömüldü.',
          actions: [
            {
              id: 'surface-immersive',
              label: 'Tam Ekran (Immersive)',
              tier: 0,
              tool: 'surface.command',
              target: 'immersive',
            },
            {
              id: 'surface-ambient',
              label: 'Ambient Kanvasa Dön',
              tier: 0,
              tool: 'surface.command',
              target: 'ambient',
            },
          ],
        },
      ],
    };
  }
}
