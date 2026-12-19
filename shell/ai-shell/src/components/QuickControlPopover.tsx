import React, { useCallback, useEffect, useState } from 'react';
import { useI18n } from '../i18n';
import type { AiosIpcClient, ConnectionMode } from '../ipc/client';
import type {
  AudioNode,
  BluetoothDevice,
  SystemTelemetry,
  WifiNetwork,
} from '../types/protocol';
import {
  IconBattery,
  IconBluetooth,
  IconCheck,
  IconCpu,
  IconLock,
  IconMic,
  IconSun,
  IconVolume,
  IconWifi,
} from './Icons';

interface QuickControlPopoverProps {
  open: boolean;
  ipc: AiosIpcClient;
  telemetry: SystemTelemetry | null;
  connectionMode: ConnectionMode;
  brightness: number;
  volume: number;
  powerSave: boolean;
  recordingActive: boolean;
  onRecordingChange: (active: boolean) => void;
  onToggleWifi: () => void;
  onChangeBrightness: (v: number) => void;
  onCommitBrightness: (v: number) => void;
  onChangeVolume: (v: number) => void;
  onCommitVolume: (v: number) => void;
  onChangePowerSave: (low: boolean) => void;
  onLaunchApp: (appId: string, label: string) => void;
  onRefreshTelemetry: () => void;
  onStatusNotice: (msg: string) => void;
  onReconnect: () => void;
  onClose: () => void;
}

export const QuickControlPopover: React.FC<QuickControlPopoverProps> = ({
  open,
  ipc,
  telemetry,
  connectionMode,
  brightness,
  volume,
  powerSave,
  recordingActive,
  onRecordingChange,
  onToggleWifi,
  onChangeBrightness,
  onCommitBrightness,
  onChangeVolume,
  onCommitVolume,
  onChangePowerSave,
  onLaunchApp,
  onRefreshTelemetry,
  onStatusNotice,
  onReconnect,
}) => {
  const { t } = useI18n();
  const [networks, setNetworks] = useState<WifiNetwork[]>([]);
  const [scanning, setScanning] = useState(false);
  const [scanError, setScanError] = useState<string | null>(null);
  const [selectedSsid, setSelectedSsid] = useState<string | null>(null);
  const [wifiPassword, setWifiPassword] = useState('');
  const [connectingSsid, setConnectingSsid] = useState<string | null>(null);

  const [btDevices, setBtDevices] = useState<BluetoothDevice[]>([]);
  const [btScanning, setBtScanning] = useState(false);
  const [btBusyMac, setBtBusyMac] = useState<string | null>(null);

  const [audioSinks, setAudioSinks] = useState<AudioNode[]>([]);
  const [audioSources, setAudioSources] = useState<AudioNode[]>([]);

  const [nightLight, setNightLight] = useState(false);
  const [recordScreen, setRecordScreen] = useState(false);
  const [recBusy, setRecBusy] = useState(false);

  const runWifiScan = useCallback(async () => {
    if (connectionMode !== 'live') return;
    setScanning(true);
    setScanError(null);
    try {
      const res = await ipc.scanWifi();
      setNetworks(res.networks ?? []);
      if (!res.ok && res.error) {
        setScanError(res.error);
      }
    } catch (err) {
      setScanError(err instanceof Error ? err.message : 'Wi-Fi taraması başarısız.');
    } finally {
      setScanning(false);
    }
  }, [connectionMode, ipc]);

  const loadHardwareQuickState = useCallback(async () => {
    if (connectionMode !== 'live') return;
    const [bt, audio, disp, rec] = await Promise.all([
      ipc.listBluetooth(false).catch(() => null),
      ipc.listAudioDevices().catch(() => null),
      ipc.listDisplays().catch(() => null),
      ipc.getRecordingStatus().catch(() => null),
    ]);
    if (bt?.devices) setBtDevices(bt.devices);
    if (audio) {
      setAudioSinks(audio.sinks ?? []);
      setAudioSources(audio.sources ?? []);
    }
    if (disp) setNightLight(Boolean(disp.night_light_active));
    if (rec) onRecordingChange(Boolean(rec.active));
  }, [connectionMode, ipc, onRecordingChange]);

  useEffect(() => {
    if (!open || connectionMode !== 'live') return;
    void runWifiScan();
    void loadHardwareQuickState();
  }, [open, connectionMode, runWifiScan, loadHardwareQuickState]);

  const handleBtScan = async () => {
    setBtScanning(true);
    try {
      const res = await ipc.listBluetooth(true);
      setBtDevices(res.devices ?? []);
      if (res.error) onStatusNotice(res.error);
    } finally {
      setBtScanning(false);
    }
  };

  const handleBtToggle = async (dev: BluetoothDevice) => {
    setBtBusyMac(dev.mac);
    try {
      const res = await ipc.connectBluetooth(dev.mac, !dev.connected);
      onStatusNotice(res.summary);
      onRefreshTelemetry();
      const refreshed = await ipc.listBluetooth(false).catch(() => null);
      if (refreshed?.devices) setBtDevices(refreshed.devices);
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Bluetooth işlemi başarısız.');
    } finally {
      setBtBusyMac(null);
    }
  };

  const handleAudioSwitch = async (id: number) => {
    try {
      const res = await ipc.setDefaultAudio(id);
      onStatusNotice(res.summary);
      const refreshed = await ipc.listAudioDevices().catch(() => null);
      if (refreshed) {
        setAudioSinks(refreshed.sinks ?? []);
        setAudioSources(refreshed.sources ?? []);
      }
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Ses aygıtı değiştirilemedi.');
    }
  };

  const handleToggleNightLight = async () => {
    const next = !nightLight;
    try {
      const res = await ipc.setNightLight(next, 4000);
      setNightLight(Boolean(res.night_light_active));
      onStatusNotice(res.summary);
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Gece ışığı değiştirilemedi.');
    }
  };

  const handleToggleRecording = async () => {
    if (recBusy) return;
    setRecBusy(true);
    try {
      if (recordingActive) {
        onStatusNotice('Kayıt durduruluyor, Whisper + AI özeti hazırlanıyor...');
        const res = await ipc.stopRecording();
        onRecordingChange(false);
        onStatusNotice(res.summary);
      } else {
        const res = await ipc.startRecording('Toplantı', recordScreen);
        onRecordingChange(Boolean(res.active));
        onStatusNotice(res.summary);
      }
    } catch (err) {
      onStatusNotice(err instanceof Error ? err.message : 'Kayıt işlemi başarısız.');
    } finally {
      setRecBusy(false);
    }
  };

  if (!open) return null;

  const wifiEnabled = telemetry?.wifi_enabled ?? null;
  const btConnected = telemetry?.bluetooth_connected ?? null;

  const handleConnect = async (ssid: string, password?: string) => {
    setConnectingSsid(ssid);
    try {
      const res = await ipc.connectWifi(ssid, password);
      onStatusNotice(res.summary);
      if (res.ok) {
        setSelectedSsid(null);
        setWifiPassword('');
        onRefreshTelemetry();
        void runWifiScan();
      }
    } catch (err) {
      onStatusNotice(
        err instanceof Error ? `Wi-Fi bağlantı hatası: ${err.message}` : 'Wi-Fi bağlantısı başarısız.',
      );
    } finally {
      setConnectingSsid(null);
    }
  };

  return (
    <div className="quick-popover-anchor" role="dialog" aria-label="Hızlı Sistem Denetimi">
      <div className="lg-surface with-glint quick-popover-glass" style={{ maxHeight: 'calc(100vh - 104px)', overflowY: 'auto' }}>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            padding: '0 4px',
          }}
        >
          <span style={{ fontSize: 16, fontWeight: 700, color: '#0f172a' }}>
            {t('Hızlı Denetim', 'Quick Control')}
          </span>
          <span
            className={`tier-tag ${connectionMode === 'live' ? 't0' : 't2'}`}
            style={{ fontSize: 11 }}
          >
            {connectionMode === 'live' ? t('Canlı', 'Live') : t('Çevrimdışı', 'Offline')}
          </span>
        </div>

        {/* Real Wi-Fi Scanner & Connect */}
        <div className="quick-white-box">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <span className="quick-sec-label">{t('WI-FI AĞLARI (NMCLI)', 'WI-FI NETWORKS (NMCLI)')}</span>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <button
                type="button"
                className="audit-filter-btn"
                style={{ height: 24, padding: '0 9px', fontSize: 11 }}
                onClick={() => void runWifiScan()}
                disabled={scanning || connectionMode !== 'live'}
              >
                {scanning ? t('Taranıyor...', 'Scanning...') : t('Tara', 'Scan')}
              </button>
              <button
                type="button"
                className={`toggle-switch ${wifiEnabled ? 'is-on' : ''}`}
                onClick={onToggleWifi}
                role="switch"
                aria-checked={Boolean(wifiEnabled)}
                aria-label="Wi-Fi aç veya kapat"
                disabled={connectionMode !== 'live'}
              >
                <span className="toggle-thumb" />
              </button>
            </div>
          </div>

          {scanError && (
            <div style={{ fontSize: 11.5, color: '#b91c1c', padding: '2px 4px' }}>{scanError}</div>
          )}

          {networks.length === 0 ? (
            <div style={{ fontSize: 12, color: '#64748b', padding: '4px 6px' }}>
              {connectionMode !== 'live'
                ? t('Servis bağlı değil.', 'Service offline.')
                : scanning
                  ? t('Yakındaki Wi-Fi ağları taranıyor...', 'Scanning nearby Wi-Fi networks...')
                  : t('Yakında ağ bulunamadı.', 'No nearby networks found.')}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxHeight: 168, overflowY: 'auto' }}>
              {networks.slice(0, 8).map((net) => {
                const isOpen = net.security === 'Açık';
                const isConnecting = connectingSsid === net.ssid;
                return (
                  <div key={net.ssid}>
                    <button
                      type="button"
                      className={`quick-net-row ${net.in_use ? 'is-active' : ''}`}
                      style={{ width: '100%' }}
                      disabled={isConnecting}
                      onClick={() => {
                        if (net.in_use) return;
                        if (isOpen) {
                          void handleConnect(net.ssid);
                        } else {
                          setSelectedSsid((prev) => (prev === net.ssid ? null : net.ssid));
                          setWifiPassword('');
                        }
                      }}
                    >
                      <span className="quick-net-left" style={{ minWidth: 0 }}>
                        <IconWifi size={14} />
                        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {net.ssid}
                        </span>
                      </span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
                        <span style={{ fontSize: 11.5, color: '#64748b' }}>%{net.signal}</span>
                        {net.in_use ? (
                          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 3, fontSize: 11.5, fontWeight: 600, color: '#059669' }}>
                            <IconCheck size={12} /> Bağlı
                          </span>
                        ) : !isOpen ? (
                          <IconLock size={12} />
                        ) : null}
                      </span>
                    </button>

                    {selectedSsid === net.ssid && (
                      <form
                        style={{ display: 'flex', gap: 6, padding: '6px 6px 4px' }}
                        onSubmit={(e) => {
                          e.preventDefault();
                          void handleConnect(net.ssid, wifiPassword);
                        }}
                      >
                        <input
                          type="password"
                          className="settings-input"
                          style={{ height: 30, fontSize: 12 }}
                          value={wifiPassword}
                          onChange={(e) => setWifiPassword(e.target.value)}
                          placeholder="Wi-Fi parolası"
                          autoFocus
                        />
                        <button
                          type="submit"
                          className="btn-dark-pill"
                          style={{ height: 30, padding: '0 12px', fontSize: 12 }}
                          disabled={isConnecting}
                        >
                          {isConnecting ? '...' : 'Bağlan'}
                        </button>
                      </form>
                    )}
                  </div>
                );
              })}
            </div>
          )}

          <div className="settings-row-divider" />
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '2px 2px 0' }}>
            <span className="quick-sec-label">
              BLUETOOTH ({btConnected ? t('BAĞLI', 'CONNECTED') : btDevices.length})
            </span>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ height: 22, padding: '0 8px', fontSize: 10.5 }}
              disabled={btScanning || connectionMode !== 'live'}
              onClick={() => void handleBtScan()}
            >
              {btScanning ? t('Taranıyor...', 'Scanning...') : t('Tara', 'Scan')}
            </button>
          </div>
          {btDevices.length === 0 ? (
            <div style={{ fontSize: 11.5, color: '#64748b', padding: '2px 6px' }}>
              {btConnected
                ? t('Cihaz bağlı', 'Device connected')
                : t('Eşleşmiş veya yakın Bluetooth cihazı yok.', 'No paired or nearby Bluetooth devices.')}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxHeight: 112, overflowY: 'auto' }}>
              {btDevices.slice(0, 6).map((dev) => (
                <button
                  key={dev.mac}
                  type="button"
                  className={`quick-net-row ${dev.connected ? 'is-active' : ''}`}
                  style={{ width: '100%' }}
                  disabled={btBusyMac === dev.mac}
                  onClick={() => void handleBtToggle(dev)}
                >
                  <span className="quick-net-left" style={{ minWidth: 0 }}>
                    <IconBluetooth size={13} />
                    <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {dev.name}
                    </span>
                  </span>
                  <span style={{ fontSize: 11, fontWeight: 600, color: dev.connected ? '#059669' : '#475569', flexShrink: 0 }}>
                    {btBusyMac === dev.mac ? '...' : dev.connected ? 'Bağlı' : 'Bağlan'}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>

        {/* PipeWire Audio Output / Input Switcher */}
        {(audioSinks.length > 0 || audioSources.length > 0) && (
          <div className="quick-white-box">
            <div className="quick-sec-label">SES ÇIKIŞI &amp; MİKROFON (PIPEWIRE)</div>
            {audioSinks.map((sink) => (
              <button
                key={`sink-${sink.id}`}
                type="button"
                className={`quick-net-row ${sink.is_default ? 'is-active' : ''}`}
                style={{ width: '100%' }}
                onClick={() => void handleAudioSwitch(sink.id)}
              >
                <span className="quick-net-left" style={{ minWidth: 0 }}>
                  <IconVolume size={13} />
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {sink.name}
                  </span>
                </span>
                {sink.is_default && <IconCheck size={12} />}
              </button>
            ))}
            {audioSources.map((src) => (
              <button
                key={`src-${src.id}`}
                type="button"
                className={`quick-net-row ${src.is_default ? 'is-active' : ''}`}
                style={{ width: '100%' }}
                onClick={() => void handleAudioSwitch(src.id)}
              >
                <span className="quick-net-left" style={{ minWidth: 0 }}>
                  <IconMic size={13} />
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {src.name}
                  </span>
                </span>
                {src.is_default && <IconCheck size={12} />}
              </button>
            ))}
          </div>
        )}

        {/* Meeting & Lecture Recorder + Auto Turkish AI Summary */}
        <div className="quick-white-box">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <span className="quick-sec-label">{t('TOPLANTI KAYDI & AI ÖZET', 'MEETING RECORDER & AI SUMMARY')}</span>
            {recordingActive && (
              <span style={{ fontSize: 11, fontWeight: 700, color: '#dc2626' }}>● {t('KAYITTA', 'RECORDING')}</span>
            )}
          </div>
          {!recordingActive && (
            <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12, color: '#475569', padding: '0 2px', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={recordScreen}
                onChange={(e) => setRecordScreen(e.target.checked)}
              />
              <span>{t('Ekran videosunu da kaydet (wf-recorder)', 'Also record screen video (wf-recorder)')}</span>
            </label>
          )}
          <button
            type="button"
            className={recordingActive ? 'btn-amber-cta' : 'btn-dark-pill'}
            style={{ height: 34, justifyContent: 'center', fontSize: 12.5, width: '100%' }}
            disabled={recBusy || connectionMode !== 'live'}
            onClick={() => void handleToggleRecording()}
          >
            {recBusy
              ? t('İşleniyor...', 'Processing...')
              : recordingActive
                ? t('Kaydı Durdur & Özetle', 'Stop & Summarize')
                : t('Toplantı Kaydını Başlat', 'Start Meeting Recording')}
          </button>
        </div>

        {/* Real Battery & Hardware Status */}
        <div className="quick-white-box">
          <div className="quick-sec-label">{t('SİSTEM & DONANIM', 'SYSTEM & HARDWARE')}</div>

          <div className="quick-net-row" style={{ padding: '4px 6px' }}>
            <span className="quick-net-left">
              <IconBattery size={14} />
              <span>{t('Pil', 'Battery')}</span>
            </span>
            <span style={{ fontSize: 12, color: '#0f172a', fontWeight: 600 }}>
              {telemetry
                ? `%${telemetry.battery_percent} (${telemetry.battery_state})`
                : t('Okunamadı', 'Unavailable')}
            </span>
          </div>

          <div className="quick-net-row" style={{ padding: '4px 6px' }}>
            <span className="quick-net-left">
              <IconCpu size={14} />
              <span>{t('LLM / Ses / TPM2', 'LLM / Voice / TPM2')}</span>
            </span>
            <span style={{ fontSize: 11.5, color: '#475569', fontWeight: 600 }}>
              {telemetry
                ? `${telemetry.llm_ready ? 'LLM✓' : 'LLM–'} · ${
                    telemetry.voice_models_ready ? t('Ses✓', 'Voice✓') : t('Ses–', 'Voice–')
                  } · ${telemetry.tpm2_present ? 'TPM2✓' : 'TPM2–'}`
                : t('Servis bekleniyor', 'Waiting for service')}
            </span>
          </div>

          {connectionMode !== 'live' && (
            <button
              type="button"
              className="btn-white-pill"
              style={{ height: 32, fontSize: 12, border: '1px solid #e2e8f0', marginTop: 2 }}
              onClick={onReconnect}
            >
              {t('Sistem Servisine Yeniden Bağlan', 'Reconnect to System Daemon')}
            </button>
          )}
        </div>

        {/* Brightness & Volume Sliders */}
        <div className="quick-white-box" style={{ gap: 12 }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div className="slider-label-row" style={{ fontSize: 13.5 }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <IconSun size={15} /> {t('Parlaklık', 'Brightness')}
              </span>
              <span style={{ fontWeight: 600 }}>%{brightness}</span>
            </div>
            <input
              type="range"
              min={10}
              max={100}
              value={brightness}
              onChange={(e) => onChangeBrightness(Number(e.target.value))}
              onPointerUp={(e) => onCommitBrightness(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitBrightness(Number((e.target as HTMLInputElement).value))}
              className="aether-range"
              style={{ ['--val' as string]: `${brightness}%` }}
              aria-label={t('Ekran parlaklığı', 'Screen brightness')}
            />
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div className="slider-label-row" style={{ fontSize: 13.5 }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                <IconVolume size={15} /> {t('Ses', 'Volume')}
              </span>
              <span style={{ fontWeight: 600 }}>%{volume}</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              value={volume}
              onChange={(e) => onChangeVolume(Number(e.target.value))}
              onPointerUp={(e) => onCommitVolume(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => onCommitVolume(Number((e.target as HTMLInputElement).value))}
              className="aether-range"
              style={{ ['--val' as string]: `${volume}%` }}
              aria-label={t('Ses düzeyi', 'Volume level')}
            />
          </div>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', paddingTop: 2 }}>
            <span style={{ fontSize: 13, fontWeight: 600, color: '#0f172a' }}>{t('Gece Işığı (4000K)', 'Night Light (4000K)')}</span>
            <button
              type="button"
              className={`toggle-switch ${nightLight ? 'is-on' : ''}`}
              onClick={() => void handleToggleNightLight()}
              role="switch"
              aria-checked={nightLight}
              disabled={connectionMode !== 'live'}
            >
              <span className="toggle-thumb" />
            </button>
          </div>
        </div>

        {/* Power Mode Card */}
        <div className="quick-white-box">
          <div className="quick-sec-label">{t('GÜÇ MODU', 'POWER MODE')}</div>
          <div className="power-seg">
            <button
              type="button"
              className={`power-seg-btn ${!powerSave ? 'is-active' : ''}`}
              onClick={() => onChangePowerSave(false)}
            >
              {t('Dengeli', 'Balanced')}
            </button>
            <button
              type="button"
              className={`power-seg-btn ${powerSave ? 'is-active' : ''}`}
              onClick={() => onChangePowerSave(true)}
            >
              {t('Düşük Güç', 'Power Saver')}
            </button>
          </div>
        </div>

        {/* Direct Launchers for Detailed Graphical System Settings */}
        <div className="quick-white-box">
          <div className="quick-sec-label">{t('AYRINTILI AYAR PENCERELERİ', 'DETAILED SETTINGS WINDOWS')}</div>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 6 }}>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ height: 30, fontSize: 11.5 }}
              disabled={connectionMode !== 'live'}
              onClick={() => onLaunchApp('pavucontrol', t('Ses Mikseri', 'Audio Mixer'))}
            >
              {t('Ses Mikseri', 'Audio Mixer')}
            </button>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ height: 30, fontSize: 11.5 }}
              disabled={connectionMode !== 'live'}
              onClick={() => onLaunchApp('wdisplays', t('Ekran Düzeni', 'Display Layout'))}
            >
              {t('Ekran Düzeni', 'Display Layout')}
            </button>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ height: 30, fontSize: 11.5 }}
              disabled={connectionMode !== 'live'}
              onClick={() => onLaunchApp('nm-connection-editor', t('Ağ & VPN', 'Network & VPN'))}
            >
              {t('Ağ & VPN', 'Network & VPN')}
            </button>
            <button
              type="button"
              className="audit-filter-btn"
              style={{ height: 30, fontSize: 11.5 }}
              disabled={connectionMode !== 'live'}
              onClick={() => onLaunchApp('blueman-manager', 'Bluetooth')}
            >
              Bluetooth
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
