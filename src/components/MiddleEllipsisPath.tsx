export interface MiddleEllipsisPathProps {
  path: string;
  maxChars?: number;
  className?: string;
}

export function MiddleEllipsisPath({
  path,
  maxChars = 54,
  className = "",
}: MiddleEllipsisPathProps) {
  let display = path;
  if (path.length > maxChars && maxChars > 14) {
    const keepStart = Math.max(12, Math.floor(maxChars * 0.44));
    const keepEnd = Math.max(10, maxChars - keepStart - 1);
    display = `${path.slice(0, keepStart)}…${path.slice(-keepEnd)}`;
  }

  return (
    <span
      title={path}
      className={`font-mono-code text-[12px] ${className}`.trim()}
      style={{ color: "var(--ink-2)" }}
    >
      {display}
    </span>
  );
}
