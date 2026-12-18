import React from 'react';

interface IconProps {
  size?: number;
  className?: string;
  strokeWidth?: number;
}

const baseProps = (size: number, strokeWidth: number, className?: string) => ({
  width: size,
  height: size,
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
  className,
  'aria-hidden': true as const,
});

export const IconPrismLogo: React.FC<{ size?: number }> = ({ size = 14 }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <polygon points="12 3 21 19 3 19" />
  </svg>
);

export const IconMic: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
    <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
    <line x1="12" x2="12" y1="19" y2="22" />
  </svg>
);

export const IconMicOff: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <line x1="2" x2="22" y1="2" y2="22" />
    <path d="M18.89 13.23A7.12 7.12 0 0 0 19 12v-2" />
    <path d="M5 10v2a7 7 0 0 0 12 5" />
    <path d="M15 9.34V5a3 3 0 0 0-5.68-1.33" />
    <path d="M9 9v3a3 3 0 0 0 5.12 2.12" />
    <line x1="12" x2="12" y1="19" y2="22" />
  </svg>
);

export const IconWifi: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M5 12.55a11 11 0 0 1 14.08 0" />
    <path d="M1.42 9a16 16 0 0 1 21.16 0" />
    <path d="M8.53 16.11a6 6 0 0 1 6.95 0" />
    <line x1="12" x2="12.01" y1="20" y2="20" />
  </svg>
);

export const IconHeadphones: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3" />
  </svg>
);

export const IconBluetooth: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="m7 7 10 10-5 5V2l5 5L7 17" />
  </svg>
);

export const IconSpeaker: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="16" height="20" x="4" y="2" rx="2" />
    <circle cx="12" cy="14" r="4" />
    <line x1="12" x2="12.01" y1="6" y2="6" />
  </svg>
);

export const IconBattery: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="16" height="10" x="2" y="7" rx="2" ry="2" />
    <line x1="22" x2="22" y1="11" y2="13" />
    <line x1="6" x2="6" y1="10" y2="14" />
    <line x1="10" x2="10" y1="10" y2="14" />
    <line x1="14" x2="14" y1="10" y2="14" />
  </svg>
);

export const IconSettings: React.FC<IconProps> = ({ size = 14, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
  </svg>
);

export const IconLock: React.FC<IconProps> = ({ size = 14, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="18" height="11" x="3" y="11" rx="2" ry="2" />
    <path d="M7 11V7a5 5 0 0 1 10 0v4" />
  </svg>
);

export const IconSun: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2" />
    <path d="M12 20v2" />
    <path d="m4.93 4.93 1.41 1.41" />
    <path d="m17.66 17.66 1.41 1.41" />
    <path d="M2 12h2" />
    <path d="M20 12h2" />
    <path d="m6.34 17.66-1.41 1.41" />
    <path d="m19.07 4.93-1.41 1.41" />
  </svg>
);

export const IconVolume: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
    <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
    <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
  </svg>
);

export const IconTimer: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <line x1="10" x2="14" y1="2" y2="2" />
    <line x1="12" x2="15" y1="14" y2="11" />
    <circle cx="12" cy="14" r="8" />
  </svg>
);

export const IconPlay: React.FC<IconProps> = ({ size = 18, strokeWidth = 2, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <polygon points="6 4 20 12 6 20 6 4" />
  </svg>
);

export const IconShieldAlert: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
    <path d="M12 8v4" />
    <path d="M12 16h.01" />
  </svg>
);

export const IconShieldCheck: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
    <path d="m9 12 2 2 4-4" />
  </svg>
);

export const IconArrowUpRight: React.FC<IconProps> = ({ size = 16, strokeWidth = 2, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M7 17 17 7" />
    <path d="M7 7h10v10" />
  </svg>
);

export const IconArrowRight: React.FC<IconProps> = ({ size = 16, strokeWidth = 2, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M5 12h14" />
    <path d="m12 5 7 7-7 7" />
  </svg>
);

export const IconArrowLeft: React.FC<IconProps> = ({ size = 15, strokeWidth = 2, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="m12 19-7-7 7-7" />
    <path d="M19 12H5" />
  </svg>
);

export const IconUndo: React.FC<IconProps> = ({ size = 14, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M9 14 4 9l5-5" />
    <path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5v0a5.5 5.5 0 0 1-5.5 5.5H11" />
  </svg>
);

export const IconFileText: React.FC<IconProps> = ({ size = 18, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z" />
    <polyline points="14 2 14 8 20 8" />
    <line x1="16" x2="8" y1="13" y2="13" />
    <line x1="16" x2="8" y1="17" y2="17" />
  </svg>
);

export const IconTable: React.FC<IconProps> = ({ size = 18, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M3 9h18" />
    <path d="M9 21V9" />
  </svg>
);

export const IconEdit: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M12 20h9" />
    <path d="M16.5 3.5a2.121 2.121 0 1 1 3 3L7 19l-4 1 1-4Z" />
  </svg>
);

export const IconGrid: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="7" height="7" x="3" y="3" rx="1" />
    <rect width="7" height="7" x="14" y="3" rx="1" />
    <rect width="7" height="7" x="14" y="14" rx="1" />
    <rect width="7" height="7" x="3" y="14" rx="1" />
  </svg>
);

export const IconScan: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M3 7V5a2 2 0 0 1 2-2h2" />
    <path d="M17 3h2a2 2 0 0 1 2 2v2" />
    <path d="M21 17v2a2 2 0 0 1-2 2h-2" />
    <path d="M7 21H5a2 2 0 0 1-2-2v-2" />
    <circle cx="12" cy="12" r="3" />
  </svg>
);

export const IconCpu: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="14" height="14" x="5" y="5" rx="2" />
    <rect width="6" height="6" x="9" y="9" rx="1" />
    <path d="M15 2v3" /><path d="M15 19v3" /><path d="M9 2v3" /><path d="M9 19v3" />
    <path d="M2 9h3" /><path d="M19 9h3" /><path d="M2 15h3" /><path d="M19 15h3" />
  </svg>
);

export const IconSearch: React.FC<IconProps> = ({ size = 17, strokeWidth = 1.9, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="11" cy="11" r="7" />
    <path d="m20 20-3.5-3.5" />
  </svg>
);

export const IconCheck: React.FC<IconProps> = ({ size = 14, strokeWidth = 2.4, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <polyline points="20 6 9 17 4 12" />
  </svg>
);

export const IconDownload: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.9, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
    <polyline points="7 10 12 15 17 10" />
    <line x1="12" x2="12" y1="15" y2="3" />
  </svg>
);

export const IconTrash: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M3 6h18" />
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
    <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
  </svg>
);

export const IconMail: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="20" height="16" x="2" y="4" rx="2" />
    <path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7" />
  </svg>
);

export const IconUser: React.FC<IconProps> = ({ size = 34, strokeWidth = 1.6, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="12" cy="8" r="4" />
    <path d="M4 20c0-4 3.6-7 8-7s8 3 8 7" />
  </svg>
);

export const IconFingerprint: React.FC<IconProps> = ({ size = 18, strokeWidth = 1.75, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4" />
    <path d="M14 13.12c0 2.38 0 6.38-1 8.88" />
    <path d="M17.29 21.02c.12-.6.43-2.3.5-3.02" />
    <path d="M2 12a10 10 0 0 1 18-6" />
    <path d="M2 16h.01" />
    <path d="M21.8 16c.2-2 .131-5.354 0-6" />
    <path d="M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2" />
    <path d="M8.65 22c.21-.66.45-1.32.57-2" />
    <path d="M9 6.8a6 6 0 0 1 9 5.2v2" />
  </svg>
);

export const IconGlobe: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18" />
    <path d="M12 3a14 14 0 0 0 0 18" />
    <path d="M12 3a14 14 0 0 1 0 18" />
  </svg>
);

export const IconClock: React.FC<IconProps> = ({ size = 16, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <circle cx="12" cy="12" r="9" />
    <polyline points="12 7 12 12 15 14" />
  </svg>
);

export const IconTerminal: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <polyline points="4 17 10 11 4 5" />
    <line x1="12" x2="20" y1="19" y2="19" />
  </svg>
);

export const IconNetwork: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect x="9" y="2" width="6" height="6" rx="1" />
    <rect x="2" y="16" width="6" height="6" rx="1" />
    <rect x="16" y="16" width="6" height="6" rx="1" />
    <path d="M12 8v4" /><path d="M5 16v-4h14v4" />
  </svg>
);

export const IconSliders: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <line x1="4" x2="4" y1="21" y2="14" /><line x1="4" x2="4" y1="10" y2="3" />
    <line x1="12" x2="12" y1="21" y2="12" /><line x1="12" x2="12" y1="8" y2="3" />
    <line x1="20" x2="20" y1="21" y2="16" /><line x1="20" x2="20" y1="12" y2="3" />
    <line x1="1" x2="7" y1="14" y2="14" /><line x1="9" x2="15" y1="8" y2="8" /><line x1="17" x2="23" y1="16" y2="16" />
  </svg>
);

export const IconCloud: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" />
  </svg>
);

export const IconSidebarRight: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M15 3v18" />
    <path d="m8 9 3 3-3 3" />
  </svg>
);

export const IconMaximize: React.FC<IconProps> = ({ size = 14, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <path d="M8 3H5a2 2 0 0 0-2 2v3" />
    <path d="M21 8V5a2 2 0 0 0-2-2h-3" />
    <path d="M3 16v3a2 2 0 0 0 2 2h3" />
    <path d="M16 21h3a2 2 0 0 0 2-2v-3" />
  </svg>
);

export const IconColumns: React.FC<IconProps> = ({ size = 15, strokeWidth = 1.85, className }) => (
  <svg {...baseProps(size, strokeWidth, className)}>
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M12 3v18" />
  </svg>
);
