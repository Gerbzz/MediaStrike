import React from 'react';
import mediaStrikeLogoUrl from '../../assets/branding/MediaStrike-geometric.png';
import pwdsOrangeLogoUrl from '../../assets/branding/PWDS-logo-orange.svg';

export function MediaStrikeBrandMark({ className = 'ms-brand-logo' }: { className?: string }) {
  return (
    <img
      src={mediaStrikeLogoUrl}
      alt="MediaStrike logo"
      className={className}
      draggable={false}
    />
  );
}

export function PwdsPublisherLogo({ height = 22 }: { height?: number }) {
  return (
    <img
      src={pwdsOrangeLogoUrl}
      alt="Published by ProWebDevSolutions"
      style={{ height, width: 'auto', display: 'block' }}
      draggable={false}
    />
  );
}

interface IconProps {
  size?: number;
}

const baseSvg = (size: number, children: React.ReactNode) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.85}
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    {children}
  </svg>
);

export const IconPlay = ({ size = 16 }: IconProps) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d="M6.5 4.8a1.2 1.2 0 0 1 1.82-1.03l11.4 6.95a1.2 1.2 0 0 1 0 2.05l-11.4 6.95A1.2 1.2 0 0 1 6.5 18.7V4.8Z" />
  </svg>
);

export const IconPause = ({ size = 16 }: IconProps) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <rect x="6" y="4.5" width="4.2" height="15" rx="1.2" />
    <rect x="13.8" y="4.5" width="4.2" height="15" rx="1.2" />
  </svg>
);

export const IconPrev = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <polygon points="19 20 9 12 19 4 19 20" />
      <line x1="5" y1="19" x2="5" y2="5" />
    </>,
  );

export const IconNext = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <polygon points="5 4 15 12 5 20 5 4" />
      <line x1="19" y1="5" x2="19" y2="19" />
    </>,
  );

/** Clear -5s circular rewind icon with crisp vector "5" numeral */
export const IconStepBack = ({ size = 16 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M3.2 12a8.8 8.8 0 1 0 8.8-8.8 9.2 9.2 0 0 0-6.3 2.5L3.2 8.2" />
      <path d="M3.2 3.5v4.7h4.7" />
      <path d="M14.2 9.6h-3.6l-.4 2.7c.5-.3 1.1-.5 1.8-.5 1.4 0 2.4.8 2.4 2.1s-1 2.2-2.5 2.2c-1 0-1.9-.4-2.3-1" />
    </>,
  );

/** Clear +5s circular forward icon with crisp vector "5" numeral */
export const IconStepForward = ({ size = 16 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M20.8 12a8.8 8.8 0 1 1-8.8-8.8c2.4 0 4.6.9 6.3 2.5l2.5 2.5" />
      <path d="M20.8 3.5v4.7h-4.7" />
      <path d="M14.2 9.6h-3.6l-.4 2.7c.5-.3 1.1-.5 1.8-.5 1.4 0 2.4.8 2.4 2.1s-1 2.2-2.5 2.2c-1 0-1.9-.4-2.3-1" />
    </>,
  );

/** Unmistakable +1 single-frame step icon: film frame bracket + step arrow */
export const IconFrameStep = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <line x1="5" y1="5" x2="5" y2="19" />
      <polygon points="9 6 17 12 9 18 9 6" />
      <line x1="20" y1="5" x2="20" y2="19" />
    </>,
  );

export const IconVolumeHigh = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
      <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
      <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
    </>,
  );

export const IconVolumeLow = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
      <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
    </>,
  );

export const IconVolumeMuted = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
      <line x1="22" y1="9" x2="16" y2="15" />
      <line x1="16" y1="9" x2="22" y2="15" />
    </>,
  );

export const IconSubtitles = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <rect x="2.5" y="5" width="19" height="14" rx="2.5" />
      <path d="M7 15h4" />
      <path d="M13 15h4" />
      <path d="M7 11h2" />
      <path d="M11 11h6" />
    </>,
  );

export const IconRepeat = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="m17 2 4 4-4 4" />
      <path d="M3 11v-1a4 4 0 0 1 4-4h14" />
      <path d="m7 22-4-4 4-4" />
      <path d="M21 13v1a4 4 0 0 1-4 4H3" />
    </>,
  );

export const IconRepeatOne = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="m17 2 4 4-4 4" />
      <path d="M3 11v-1a4 4 0 0 1 4-4h14" />
      <path d="m7 22-4-4 4-4" />
      <path d="M21 13v1a4 4 0 0 1-4 4H3" />
      <path d="M11 10h1v4" />
    </>,
  );

export const IconFolderOpen = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2" />
    </>,
  );

export const IconFilePlus = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" />
      <path d="M14 2v4a2 2 0 0 0 2 2h4" />
      <path d="M9 15h6" />
      <path d="M12 12v6" />
    </>,
  );

export const IconQueue = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <line x1="8" y1="6" x2="21" y2="6" />
      <line x1="8" y1="12" x2="21" y2="12" />
      <line x1="8" y1="18" x2="21" y2="18" />
      <line x1="3" y1="6" x2="3.01" y2="6" />
      <line x1="3" y1="12" x2="3.01" y2="12" />
      <line x1="3" y1="18" x2="3.01" y2="18" />
    </>,
  );

export const IconInspector = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <rect width="18" height="18" x="3" y="3" rx="2" />
      <path d="M9 3v18" />
      <path d="M13 8h4" />
      <path d="M13 12h4" />
      <path d="M13 16h2" />
    </>,
  );

export const IconFocus = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M8 3H5a2 2 0 0 0-2 2v3" />
      <path d="M21 8V5a2 2 0 0 0-2-2h-3" />
      <path d="M3 16v3a2 2 0 0 0 2 2h3" />
      <path d="M16 21h3a2 2 0 0 0 2-2v-3" />
    </>,
  );

export const IconMinimize = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M8 3v3a2 2 0 0 1-2 2H3" />
      <path d="M21 8h-3a2 2 0 0 1-2-2V3" />
      <path d="M3 16h3a2 2 0 0 1 2 2v3" />
      <path d="M16 21v-3a2 2 0 0 1 2-2h3" />
    </>,
  );

export const IconSearch = ({ size = 14 }: IconProps) =>
  baseSvg(
    size,
    <>
      <circle cx="11" cy="11" r="8" />
      <path d="m21 21-4.3-4.3" />
    </>,
  );

export const IconClose = ({ size = 14 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M18 6 6 18" />
      <path d="m6 6 12 12" />
    </>,
  );

export const IconBookmark = ({ size = 14 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z" />
    </>,
  );

export const IconKeyboard = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <rect width="20" height="16" x="2" y="4" rx="2" />
      <path d="M6 8h.01" />
      <path d="M10 8h.01" />
      <path d="M14 8h.01" />
      <path d="M18 8h.01" />
      <path d="M8 12h.01" />
      <path d="M12 12h.01" />
      <path d="M16 12h.01" />
      <path d="M7 16h10" />
    </>,
  );

export const IconInfo = ({ size = 15 }: IconProps) =>
  baseSvg(
    size,
    <>
      <circle cx="12" cy="12" r="10" />
      <path d="M12 16v-4" />
      <path d="M12 8h.01" />
    </>,
  );

export const IconAlert = ({ size = 16 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" />
      <path d="M12 9v4" />
      <path d="M12 17h.01" />
    </>,
  );

export const IconChevronUp = ({ size = 13 }: IconProps) =>
  baseSvg(size, <path d="m18 15-6-6-6 6" />);

export const IconChevronDown = ({ size = 13 }: IconProps) =>
  baseSvg(size, <path d="m6 9 6 6 6-6" />);

export const IconTrash = ({ size = 14 }: IconProps) =>
  baseSvg(
    size,
    <>
      <path d="M3 6h18" />
      <path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" />
      <path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" />
    </>,
  );

export const IconCheck = ({ size = 13 }: IconProps) =>
  baseSvg(size, <path d="M20 6 9 17l-5-5" />);

export const IconStage = ({ size = 20 }: IconProps) =>
  baseSvg(size, <><rect x="2" y="4" width="20" height="16" rx="3"/><path d="m10 9 5 3-5 3z" fill="currentColor"/></>);
export const IconGrid = ({ size = 20 }: IconProps) =>
  baseSvg(size, <path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z"/>);
export const IconNetwork = ({ size = 20 }: IconProps) =>
  baseSvg(size, <><circle cx="12" cy="12" r="9.5"/><ellipse cx="12" cy="12" rx="4" ry="9.5"/><path d="M3 12h18"/></>);
export const IconEffects = ({ size = 20 }: IconProps) =>
  baseSvg(size, <><path d="M4 3v3m0 5v10M12 3v10m0 5v3m8-18v4m0 5v9"/><circle cx="4" cy="8.5" r="2.5"/><circle cx="12" cy="15.5" r="2.5"/><circle cx="20" cy="9.5" r="2.5"/></>);
export const IconSettings = ({ size = 20 }: IconProps) =>
  baseSvg(size, <><circle cx="12" cy="12" r="3.3"/><path d="M9.8 2h4.4l.6 2.6 2 .9 2.4-1.1 3 5-2.2 1.7v2l2.2 1.7-3 5-2.4-1.1-2 .9-.6 2.4H9.8l-.6-2.4-2-.9-2.4 1.1-3-5L4 13.1v-2L1.8 9.4l3-5 2.4 1.1 2-.9Z"/></>);
export const IconSun = ({ size = 19 }: IconProps) =>
  baseSvg(size, <><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/></>);
export const IconMoon = ({ size = 19 }: IconProps) =>
  baseSvg(size, <path d="M20.5 14A9 9 0 0 1 10 3.5 9 9 0 1 0 20.5 14Z"/>);
export const IconSnapshot = ({ size = 19 }: IconProps) =>
  baseSvg(size, <><path d="M3 7h4l2-3h6l2 3h4a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1Z"/><circle cx="12" cy="13" r="4"/></>);
export const IconShuffle = ({ size = 18 }: IconProps) =>
  baseSvg(size, <path d="M3 6h2c6 0 7 12 13 12h3m-3-3 3 3-3 3M3 18h2c2 0 3-1 5-3.5m4-5C15 7 16 6 18 6h3m-3-3 3 3-3 3"/>);
export const IconStop = ({ size = 18 }: IconProps) =>
  baseSvg(size, <rect x="5" y="5" width="14" height="14" rx="1.8" fill="currentColor"/>);
export const IconAudio = ({ size = 20 }: IconProps) =>
  baseSvg(size, <path d="M2 11v2m4-6v10m4-14v18m4-15v12m4-10v8m4-6v4"/>);
export const IconMenu = ({ size = 19 }: IconProps) =>
  baseSvg(size, <path d="M3 6h18M3 12h18M3 18h18"/>);
export const IconPlus = ({ size = 17 }: IconProps) =>
  baseSvg(size, <path d="M12 4v16M4 12h16"/>);
export const IconSort = ({ size = 17 }: IconProps) =>
  baseSvg(size, <path d="M6 20V4L2 8m4-4 4 4m8-4v16l-4-4m4 4 4-4"/>);

export function ToolButton({ label, tip, active, children, ...props }: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  label: string;
  tip?: string;
  active?: boolean;
}) {
  return (
    <button type="button" className="ms-tool" aria-pressed={active} aria-label={label} title={tip ?? label} {...props}>
      {children}
    </button>
  );
}
