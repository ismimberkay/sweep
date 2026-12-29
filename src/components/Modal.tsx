import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";

export interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: string;
  subtitle?: string;
  closeLabel: string;
  maxWidthClass?: string;
  children: ReactNode;
}

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(
    container.querySelectorAll<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  );
}

export function Modal({
  open,
  onClose,
  title,
  subtitle,
  closeLabel,
  maxWidthClass = "max-w-[660px]",
  children,
}: ModalProps) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) {
      return;
    }
    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const rafId = window.requestAnimationFrame(() => {
      const container = dialogRef.current;
      if (!container) {
        return;
      }
      const focusables = getFocusableElements(container);
      if (focusables.length > 0) {
        focusables[0].focus();
      } else {
        container.focus();
      }
    });

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onCloseRef.current();
        return;
      }
      if (event.key === "Tab" && dialogRef.current) {
        const focusables = getFocusableElements(dialogRef.current);
        if (focusables.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active =
          document.activeElement instanceof HTMLElement ? document.activeElement : null;

        if (event.shiftKey) {
          if (!active || active === dialogRef.current || active === first || !dialogRef.current.contains(active)) {
            event.preventDefault();
            last.focus();
          }
        } else if (!active || active === last || !dialogRef.current.contains(active)) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("keydown", handleKeyDown, true);
      const prev = previousFocusRef.current;
      const isFocusablePrev =
        prev !== null &&
        prev !== document.body &&
        prev !== document.documentElement &&
        prev.isConnected &&
        !prev.hasAttribute("disabled") &&
        !(prev as HTMLButtonElement).disabled;
      if (isFocusablePrev) {
        prev.focus();
      } else {
        document.getElementById("main-content")?.focus();
      }
    };
  }, [open]);

  if (!open) {
    return null;
  }

  return (
    <div
      className="sw-animate-fade fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-[3px]"
      style={{ backgroundColor: "var(--bg-overlay)" }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onCloseRef.current();
        }
      }}
    >
      {/* focus-trapped dialog container */}
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className={`sw-panel sw-animate-dialog flex max-h-[88dvh] w-full flex-col overflow-hidden ${maxWidthClass}`}
        style={{ borderColor: "var(--line-2)", boxShadow: "var(--shadow-modal)" }}
      >
        <div
          className="flex items-start justify-between gap-3 border-b px-5 py-3.5"
          style={{ borderColor: "var(--line-1)" }}
        >
          <div className="min-w-0">
            <h2 className="text-[16px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {title}
            </h2>
            {subtitle && (
              <p className="mt-0.5 text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                {subtitle}
              </p>
            )}
          </div>
          <button
            type="button"
            className="sw-btn sw-btn-ghost sw-btn-sm shrink-0"
            onClick={onClose}
            aria-label={closeLabel}
          >
            <X size={16} aria-hidden="true" />
          </button>
        </div>

        <div className="sw-scroll flex-1 px-5 py-4">{children}</div>
      </div>
    </div>
  );
}
