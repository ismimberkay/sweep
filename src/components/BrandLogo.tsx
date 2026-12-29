import { useId } from "react";

export function BrandLogo({
  size = 28,
  className = "",
}: {
  size?: number;
  className?: string;
}) {
  const uid = useId().replace(/:/g, "");
  const discId = `sw-disc-${uid}`;
  const sectorId = `sw-sector-${uid}`;
  const bladeId = `sw-blade-${uid}`;
  const arcId = `sw-arc-${uid}`;
  const coreId = `sw-core-${uid}`;

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      width={size}
      height={size}
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <radialGradient id={discId} cx="24" cy="22" r="38" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1E2A30" />
          <stop offset="55%" stopColor="#11181C" />
          <stop offset="100%" stopColor="#090E11" />
        </radialGradient>
        <linearGradient id={sectorId} x1="32" y1="8" x2="54" y2="30" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#10B981" stopOpacity="0.02" />
          <stop offset="55%" stopColor="#34D399" stopOpacity="0.14" />
          <stop offset="100%" stopColor="#A7F3D0" stopOpacity="0.28" />
        </linearGradient>
        <linearGradient id={bladeId} x1="32" y1="32" x2="50" y2="14" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#059669" />
          <stop offset="48%" stopColor="#10B981" />
          <stop offset="85%" stopColor="#34D399" />
          <stop offset="100%" stopColor="#A7F3D0" />
        </linearGradient>
        <linearGradient id={arcId} x1="18" y1="10" x2="57" y2="27" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#10B981" stopOpacity="0" />
          <stop offset="58%" stopColor="#34D399" stopOpacity="0.88" />
          <stop offset="100%" stopColor="#A7F3D0" />
        </linearGradient>
        <radialGradient id={coreId} cx="31" cy="31" r="4" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#ECFDF5" />
          <stop offset="55%" stopColor="#34D399" />
          <stop offset="100%" stopColor="#059669" />
        </radialGradient>
      </defs>

      <circle cx="32" cy="32" r="29.5" fill={`url(#${discId})`} stroke="#2C3E46" strokeWidth="1.4" />
      <circle cx="32" cy="32" r="23.5" stroke="#1E2D33" strokeWidth="0.9" />
      <circle cx="32" cy="32" r="14.5" stroke="#1C2A30" strokeWidth="0.9" strokeDasharray="2.5 3" />
      <path d="M32 5.2V8.2M58.8 32H55.8M32 58.8V55.8M5.2 32H8.2" stroke="#2D424A" strokeWidth="1.3" strokeLinecap="round" />

      <path d="M32 32L32 5.5A26.5 26.5 0 0 1 58.5 32Z" fill={`url(#${sectorId})`} />

      <path
        d="M17.5 10.6A26 26 0 0 1 57.6 27.2"
        stroke={`url(#${arcId})`}
        strokeWidth="2.4"
        strokeLinecap="round"
      />

      <rect x="14.2" y="19.6" width="2.5" height="2.5" rx="0.5" transform="rotate(45 15.45 20.85)" fill="#52707B" />
      <rect x="10.2" y="34.4" width="3.0" height="3.0" rx="0.6" transform="rotate(20 11.7 35.9)" fill="#34D399" fillOpacity="0.62" />
      <rect x="16.4" y="42.8" width="2.5" height="2.5" rx="0.5" transform="rotate(45 17.65 44.05)" fill="#6EE7B7" fillOpacity="0.75" />
      <circle cx="21.8" cy="15.2" r="1.35" fill="#52707B" />
      <circle cx="23.5" cy="49.2" r="1.4" fill="#34D399" fillOpacity="0.55" />

      <g>
        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1C43.2 17.4 38.6 21.8 35.6 27.0Z"
          fill={`url(#${bladeId})`}
        />
        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1"
          stroke="#A7F3D0"
          strokeWidth="1.1"
          strokeLinecap="round"
        />

        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1C43.2 17.4 38.6 21.8 35.6 27.0Z"
          fill={`url(#${bladeId})`}
          transform="rotate(120 32 32)"
        />
        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1"
          stroke="#A7F3D0"
          strokeWidth="1.1"
          strokeLinecap="round"
          transform="rotate(120 32 32)"
        />

        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1C43.2 17.4 38.6 21.8 35.6 27.0Z"
          fill={`url(#${bladeId})`}
          transform="rotate(240 32 32)"
        />
        <path
          d="M30.4 26.0C31.2 16.8 38.2 11.2 49.7 16.1"
          stroke="#A7F3D0"
          strokeWidth="1.1"
          strokeLinecap="round"
          transform="rotate(240 32 32)"
        />
      </g>

      <circle cx="32" cy="32" r="6.4" fill="#0D1417" stroke="#34D399" strokeWidth="1.5" />
      <circle cx="32" cy="32" r="3.0" fill={`url(#${coreId})`} />
    </svg>
  );
}
