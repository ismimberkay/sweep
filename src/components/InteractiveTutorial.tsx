import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  FolderOpen,
  GitBranch,
  Globe,
  HardDrive,
  Languages,
  Lock,
  Radar,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import type { AppLocale } from "../types/sweep";
import { BrandLogo } from "./BrandLogo";

export const TUTORIAL_STORAGE_KEY = "sweep.tutorialSeen.v2";

export interface InteractiveTutorialProps {
  open: boolean;
  showLanguageGate?: boolean;
  locale: AppLocale;
  onLocaleChange: (next: AppLocale) => void;
  step: number;
  dormancyDays: number;
  onStepChange: (nextStep: number) => void;
  onDismiss: () => void;
}

interface TutorialStepMeta {
  id: string;
  targetSelector: string | null;
  titleKey: string;
  bodyKey: string;
}

const TUTORIAL_STEPS: readonly TutorialStepMeta[] = [
  {
    id: "welcome",
    targetSelector: null,
    titleKey: "tutorial.step1Title",
    bodyKey: "tutorial.step1Body",
  },
  {
    id: "disk-selector",
    targetSelector: '[data-tour="disk-selector"]',
    titleKey: "tutorial.step2Title",
    bodyKey: "tutorial.step2Body",
  },
  {
    id: "explorer-filters",
    targetSelector: '[data-tour="explorer-filters"]',
    titleKey: "tutorial.step3Title",
    bodyKey: "tutorial.step3Body",
  },
  {
    id: "row-actions",
    targetSelector: '[data-tour="row-actions"]',
    titleKey: "tutorial.step4Title",
    bodyKey: "tutorial.step4Body",
  },
  {
    id: "clean-dock",
    targetSelector: '[data-tour="clean-dock"]',
    titleKey: "tutorial.step5Title",
    bodyKey: "tutorial.step5Body",
  },
] as const;

interface RectBox {
  top: number;
  left: number;
  width: number;
  height: number;
}

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(
    container.querySelectorAll<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  );
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function InteractiveTutorial({
  open,
  showLanguageGate = false,
  locale,
  onLocaleChange,
  step,
  dormancyDays,
  onStepChange,
  onDismiss,
}: InteractiveTutorialProps) {
  const { t } = useTranslation();
  const titleId = useId();
  const descId = useId();

  const [pickingLanguage, setPickingLanguage] = useState<boolean>(Boolean(showLanguageGate));
  const cardRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onDismissRef = useRef(onDismiss);
  onDismissRef.current = onDismiss;
  const onStepChangeRef = useRef(onStepChange);
  onStepChangeRef.current = onStepChange;

  const safeStep = Math.max(0, Math.min(TUTORIAL_STEPS.length - 1, step));
  const currentMeta = TUTORIAL_STEPS[safeStep];

  const [targetRect, setTargetRect] = useState<RectBox | null>(null);
  const [cardSize, setCardSize] = useState<{ width: number; height: number }>({
    width: 420,
    height: 340,
  });
  const [viewport, setViewport] = useState<{ width: number; height: number }>(() => ({
    width: typeof window !== "undefined" ? window.innerWidth : 1280,
    height: typeof window !== "undefined" ? window.innerHeight : 840,
  }));

  const measureTarget = useCallback(
    (shouldScroll: boolean) => {
      if (!open || typeof window === "undefined") {
        setTargetRect(null);
        return;
      }

      setViewport({ width: window.innerWidth, height: window.innerHeight });

      if (!currentMeta.targetSelector) {
        setTargetRect(null);
        return;
      }

      const el = document.querySelector<HTMLElement>(currentMeta.targetSelector);
      if (!el) {
        setTargetRect(null);
        return;
      }

      if (shouldScroll && typeof el.scrollIntoView === "function") {
        el.scrollIntoView({
          block: "nearest",
          inline: "nearest",
          behavior: prefersReducedMotion() ? "auto" : "smooth",
        });
      }

      const raw = el.getBoundingClientRect();
      if (raw.width <= 0 || raw.height <= 0) {
        setTargetRect(null);
        return;
      }

      const pad = 8;
      const left = Math.max(4, raw.left - pad);
      const top = Math.max(4, raw.top - pad);
      const right = Math.min(window.innerWidth - 4, raw.right + pad);
      const bottom = Math.min(window.innerHeight - 4, raw.bottom + pad);

      setTargetRect({
        top,
        left,
        width: Math.max(24, right - left),
        height: Math.max(24, bottom - top),
      });
    },
    [open, currentMeta.targetSelector],
  );

  useEffect(() => {
    if (open) {
      setPickingLanguage(Boolean(showLanguageGate));
    }
  }, [open, showLanguageGate]);

  useEffect(() => {
    if (!open || pickingLanguage) {
      return;
    }

    let rafId = 0;
    const scheduleMeasure = (scroll = false) => {
      window.cancelAnimationFrame(rafId);
      rafId = window.requestAnimationFrame(() => measureTarget(scroll));
    };

    scheduleMeasure(true);

    const onResize = () => scheduleMeasure(false);
    window.addEventListener("resize", onResize);

    const targetEl = currentMeta.targetSelector
      ? document.querySelector<HTMLElement>(currentMeta.targetSelector)
      : null;

    let resizeObserver: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver(() => scheduleMeasure(false));
      if (targetEl) {
        resizeObserver.observe(targetEl);
      }
      if (cardRef.current) {
        resizeObserver.observe(cardRef.current);
      }
    }

    let mutationObserver: MutationObserver | null = null;
    if (typeof MutationObserver !== "undefined" && document.body) {
      mutationObserver = new MutationObserver(() => scheduleMeasure(false));
      mutationObserver.observe(document.body, {
        childList: true,
        subtree: true,
      });
    }

    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("resize", onResize);
      resizeObserver?.disconnect();
      mutationObserver?.disconnect();
    };
  }, [open, pickingLanguage, safeStep, currentMeta.targetSelector, measureTarget]);

  useEffect(() => {
    if (!open || !cardRef.current) {
      return;
    }
    const rect = cardRef.current.getBoundingClientRect();
    if (rect.width > 0 && rect.height > 0) {
      setCardSize({ width: rect.width, height: rect.height });
    }
  }, [open, safeStep]);

  useEffect(() => {
    if (!open) {
      return;
    }

    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    return () => {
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

  useEffect(() => {
    if (!open) {
      return;
    }

    const rafId = window.requestAnimationFrame(() => {
      const container = cardRef.current;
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

    return () => {
      window.cancelAnimationFrame(rafId);
    };
  }, [open, pickingLanguage]);

  useEffect(() => {
    if (!open) {
      return;
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onDismissRef.current();
        return;
      }
      if (event.key === "ArrowRight") {
        if (pickingLanguage) {
          return;
        }
        if (safeStep < TUTORIAL_STEPS.length - 1) {
          event.preventDefault();
          onStepChangeRef.current(safeStep + 1);
        }
        return;
      }
      if (event.key === "ArrowLeft") {
        if (pickingLanguage) {
          return;
        }
        if (safeStep > 0) {
          event.preventDefault();
          onStepChangeRef.current(safeStep - 1);
        }
        return;
      }
      if (event.key === "Tab" && cardRef.current) {
        const focusables = getFocusableElements(cardRef.current);
        if (focusables.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active =
          document.activeElement instanceof HTMLElement ? document.activeElement : null;

        if (event.shiftKey) {
          if (
            !active ||
            active === cardRef.current ||
            active === first ||
            !cardRef.current.contains(active)
          ) {
            event.preventDefault();
            last.focus();
          }
        } else if (!active || active === last || !cardRef.current.contains(active)) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
    };
  }, [open, pickingLanguage, safeStep]);

  if (!open) {
    return null;
  }

  const margin = 12;
  const gap = 14;
  const maxCardW = Math.min(420, Math.max(280, viewport.width - margin * 2));
  const estCardW = Math.min(maxCardW, cardSize.width > 0 ? cardSize.width : maxCardW);
  const estCardH = Math.min(
    viewport.height - margin * 2,
    cardSize.height > 0 ? cardSize.height : 340,
  );

  let coachLeft = Math.round((viewport.width - estCardW) / 2);
  let coachTop = Math.round((viewport.height - estCardH) / 2);

  if (targetRect) {
    const spaceBelow = viewport.height - (targetRect.top + targetRect.height + gap) - margin;
    const spaceAbove = targetRect.top - gap - margin;
    const spaceRight = viewport.width - (targetRect.left + targetRect.width + gap) - margin;
    const spaceLeft = targetRect.left - gap - margin;

    const centeredLeft = targetRect.left + targetRect.width / 2 - estCardW / 2;
    const centeredTop = targetRect.top + targetRect.height / 2 - estCardH / 2;

    if (spaceBelow >= estCardH) {
      coachTop = targetRect.top + targetRect.height + gap;
      coachLeft = centeredLeft;
    } else if (spaceAbove >= estCardH) {
      coachTop = targetRect.top - estCardH - gap;
      coachLeft = centeredLeft;
    } else if (spaceRight >= estCardW) {
      coachLeft = targetRect.left + targetRect.width + gap;
      coachTop = centeredTop;
    } else if (spaceLeft >= estCardW) {
      coachLeft = targetRect.left - estCardW - gap;
      coachTop = centeredTop;
    } else if (spaceAbove >= spaceBelow) {
      coachTop = margin;
      coachLeft = centeredLeft;
    } else {
      coachTop = viewport.height - estCardH - margin;
      coachLeft = centeredLeft;
    }
  }

  coachLeft = Math.max(margin, Math.min(coachLeft, viewport.width - estCardW - margin));
  coachTop = Math.max(margin, Math.min(coachTop, viewport.height - estCardH - margin));

  const renderIllustration = () => {
    if (safeStep === 0) {
      return (
        <div
          aria-hidden="true"
          className="sw-raised flex items-center justify-between gap-3 overflow-hidden px-3.5 py-3"
        >
          <div className="relative flex h-12 w-12 shrink-0 items-center justify-center rounded-full border"
            style={{ borderColor: "var(--acc-border)", backgroundColor: "var(--acc-soft)" }}
          >
            <div
              className="sw-tour-radar-sweep absolute inset-1 rounded-full border-t-2"
              style={{ borderColor: "var(--acc-fg)" }}
            />
            <Radar size={18} style={{ color: "var(--acc-fg)" }} />
          </div>

          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <div className="sw-tour-float-block flex items-center gap-1.5">
              <span className="sw-badge sw-badge-neutral font-mono-code">Temp</span>
              <span className="sw-badge sw-badge-neutral font-mono-code">DXCache</span>
              <span className="sw-badge sw-badge-neutral font-mono-code">target/</span>
            </div>
            <div className="flex flex-wrap gap-1">
              <span className="sw-badge sw-badge-acc">{t("tutorial.step1Chip1")}</span>
              <span className="sw-badge sw-badge-ok">{t("tutorial.step1Chip2")}</span>
            </div>
          </div>

          <div
            className="flex h-11 w-11 shrink-0 items-center justify-center rounded-[10px] border"
            style={{ backgroundColor: "var(--ok-soft)", borderColor: "var(--ok-border)" }}
          >
            <ShieldCheck size={18} style={{ color: "var(--ok-fg)" }} />
          </div>
        </div>
      );
    }

    if (safeStep === 1) {
      return (
        <div
          aria-hidden="true"
          className="sw-raised flex flex-wrap items-center justify-between gap-2 px-3 py-2.5"
        >
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="sw-badge sw-badge-neutral">{t("tutorial.step2MockAll")}</span>
            <span className="sw-badge sw-badge-neutral font-mono-code">C:\</span>
            <span className="sw-badge sw-badge-neutral font-mono-code">D:\</span>
            <span className="sw-badge sw-badge-acc sw-tour-pill-focus font-mono-code">
              <HardDrive size={11} />
              <span>E:\</span>
            </span>
          </div>
          <span className="sw-badge sw-badge-ok">{t("tutorial.step2MockScope")}</span>
        </div>
      );
    }

    if (safeStep === 2) {
      return (
        <div
          aria-hidden="true"
          className="sw-raised relative space-y-1.5 overflow-hidden px-3 py-2.5"
        >
          <div
            className="sw-tour-guard-scan pointer-events-none absolute inset-x-3 top-2 h-0.5 rounded-full"
            style={{ backgroundColor: "var(--acc-fg)" }}
          />
          <div className="flex items-center justify-between text-[11.5px]">
            <span className="font-mono-code" style={{ color: "var(--ink-1)" }}>
              legacy / target
            </span>
            <span className="sw-badge sw-badge-ok">
              <Check size={10} />
              <span>{t("tutorial.step3MockSafe")}</span>
            </span>
          </div>
          <div className="flex items-center justify-between text-[11.5px]">
            <span className="font-mono-code" style={{ color: "var(--ink-2)" }}>
              sweep / node_modules
            </span>
            <span className="sw-badge sw-badge-warn">
              <Lock size={10} />
              <span>{t("tutorial.step3MockActive")}</span>
            </span>
          </div>
          <div className="flex items-center justify-between text-[11.5px]">
            <span className="font-mono-code" style={{ color: "var(--ink-2)" }}>
              parser / .venv
            </span>
            <span className="sw-badge sw-badge-warn">
              <GitBranch size={10} />
              <span>{t("tutorial.step3MockDirty")}</span>
            </span>
          </div>
        </div>
      );
    }

    if (safeStep === 3) {
      return (
        <div
          aria-hidden="true"
          className="sw-raised flex flex-wrap items-center justify-between gap-2 px-3 py-2.5"
        >
          <div className="flex items-center gap-1.5">
            <span className="sw-badge sw-badge-neutral">
              <FolderOpen size={11} />
              <span>{t("tutorial.step4MockReveal")}</span>
            </span>
            <span className="sw-badge sw-badge-acc sw-tour-pill-focus">
              <Globe size={11} />
              <span>{t("tutorial.step4MockSearch")}</span>
            </span>
          </div>

          <div
            className="sw-tour-search-beam h-0.5 w-6 rounded-full"
            style={{ backgroundColor: "var(--acc-fg)" }}
          />

          <span className="sw-badge sw-badge-ok font-mono-code">
            {t("tutorial.step4MockQuery")}
          </span>
        </div>
      );
    }

    return (
      <div
        aria-hidden="true"
        className="sw-raised flex items-center justify-between gap-2 px-3 py-2.5"
      >
        <div className="flex items-center gap-2">
          <span className="sw-badge sw-badge-ok">
            <Trash2 size={11} />
            <span>{t("tutorial.step5MockBadge")}</span>
          </span>
        </div>
        <span className="sw-badge sw-badge-acc sw-tour-pill-focus">
          <Sparkles size={11} />
          <span>{t("tutorial.step5MockCta")}</span>
          <ArrowRight size={11} />
        </span>
      </div>
    );
  };

  const isLastStep = safeStep === TUTORIAL_STEPS.length - 1;

  if (pickingLanguage) {
    return (
      <div
        className="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-[3px]"
        style={{ backgroundColor: "var(--bg-overlay)" }}
      >
        <div
          ref={cardRef}
          role="dialog"
          aria-modal="true"
          aria-labelledby={titleId}
          aria-describedby={descId}
          tabIndex={-1}
          className="sw-panel sw-animate-dialog relative z-10 flex w-full max-w-md flex-col gap-5 p-5"
          style={{
            borderColor: "var(--acc-border)",
            boxShadow: "var(--shadow-modal)",
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <BrandLogo size={26} />
              <span className="text-[15px] font-bold tracking-tight" style={{ color: "var(--ink-1)" }}>
                Sweep
              </span>
            </div>
            <button
              type="button"
              className="sw-btn sw-btn-ghost sw-btn-xs"
              aria-label="Close · Kapat"
              onClick={onDismiss}
            >
              <X size={14} aria-hidden="true" />
            </button>
          </div>

          <div className="flex flex-col items-center gap-2 text-center">
            <BrandLogo size={54} />
            <h2
              id={titleId}
              className="text-[19px] font-bold tracking-tight"
              style={{ color: "var(--ink-1)" }}
            >
              Choose Your Language · Dilinizi Seçin
            </h2>
            <p
              id={descId}
              className="max-w-sm text-[12.5px] leading-relaxed"
              style={{ color: "var(--ink-2)" }}
            >
              Pick your preferred language to start the interactive tour. İnteraktif tura başlamak için dilinizi seçin.
            </p>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
              onClick={() => {
                onLocaleChange("tr");
                setPickingLanguage(false);
              }}
              className="sw-mode-card flex flex-col items-center gap-1.5 rounded-[var(--radius-panel)] border p-4 text-center"
              style={{
                borderColor: "var(--line-2)",
                backgroundColor: "var(--bg-raised)",
              }}
            >
              <span className="sw-badge sw-badge-acc font-mono-code">TR</span>
              <span className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
                Türkçe
              </span>
              <span className="text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                Türkçe turu başlat
              </span>
            </button>

            <button
              type="button"
              onClick={() => {
                onLocaleChange("en");
                setPickingLanguage(false);
              }}
              className="sw-mode-card flex flex-col items-center gap-1.5 rounded-[var(--radius-panel)] border p-4 text-center"
              style={{
                borderColor: "var(--line-2)",
                backgroundColor: "var(--bg-raised)",
              }}
            >
              <span className="sw-badge sw-badge-acc font-mono-code">EN</span>
              <span className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
                English
              </span>
              <span className="text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                Start English tour
              </span>
            </button>
          </div>

          <div
            className="flex items-center justify-center border-t pt-3"
            style={{ borderColor: "var(--line-1)" }}
          >
            <button
              type="button"
              className="sw-btn sw-btn-ghost sw-btn-xs"
              onClick={onDismiss}
            >
              Skip Tour · Turu Geç
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div
      className="fixed inset-0 z-50"
      style={{
        backgroundColor: targetRect ? "transparent" : "var(--bg-overlay)",
      }}
    >
      {targetRect && (
        <div
          aria-hidden="true"
          className="sw-tour-spotlight fixed z-[51]"
          style={{
            top: `${targetRect.top}px`,
            left: `${targetRect.left}px`,
            width: `${targetRect.width}px`,
            height: `${targetRect.height}px`,
          }}
        >
          <div className="sw-tour-radar-ring h-full w-full" />
        </div>
      )}

      {/* focus-trapped dialog container */}
      <div
        ref={cardRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descId}
        tabIndex={-1}
        className="sw-panel sw-tour-coach fixed z-[52] flex flex-col gap-3.5 overflow-y-auto p-4"
        style={{
          top: `${coachTop}px`,
          left: `${coachLeft}px`,
          width: `${maxCardW}px`,
          maxHeight: `calc(100dvh - ${margin * 2}px)`,
          borderColor: "var(--acc-border)",
          boxShadow: "var(--shadow-modal)",
        }}
      >
        <div className="flex items-center justify-between gap-2">
          <span className="sw-badge sw-badge-acc tabular">
            <Sparkles size={11} aria-hidden="true" />
            <span>
              {t("tutorial.stepOf", {
                current: safeStep + 1,
                total: TUTORIAL_STEPS.length,
              })}
            </span>
          </span>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              className="sw-btn sw-btn-ghost sw-btn-xs font-mono-code"
              aria-label={t("app.language")}
              onClick={() => onLocaleChange(locale === "en" ? "tr" : "en")}
            >
              <Languages size={12} aria-hidden="true" />
              <span>{locale.toUpperCase()}</span>
            </button>
            <button
              type="button"
              className="sw-btn sw-btn-ghost sw-btn-xs"
              onClick={onDismiss}
            >
              {t("tutorial.skip")}
            </button>
            <button
              type="button"
              className="sw-btn sw-btn-ghost sw-btn-xs"
              aria-label={t("tutorial.close")}
              onClick={onDismiss}
            >
              <X size={14} aria-hidden="true" />
            </button>
          </div>
        </div>

        {renderIllustration()}

        <div className="space-y-1.5">
          <h2
            id={titleId}
            className="text-[16px] font-semibold leading-snug"
            style={{ color: "var(--ink-1)" }}
          >
            {t(currentMeta.titleKey)}
          </h2>
          <p
            id={descId}
            className="text-[12.5px] leading-relaxed"
            style={{ color: "var(--ink-2)" }}
          >
            {t(currentMeta.bodyKey, { days: dormancyDays })}
          </p>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t pt-3" style={{ borderColor: "var(--line-1)" }}>
          <div className="flex items-center gap-1.5" role="group" aria-label={t("tutorial.dialogLabel")}>
            {TUTORIAL_STEPS.map((s, idx) => {
              const active = idx === safeStep;
              return (
                <button
                  key={s.id}
                  type="button"
                  aria-label={t("tutorial.goToStep", { step: idx + 1 })}
                  aria-current={active ? "step" : undefined}
                  onClick={() => onStepChange(idx)}
                  className="flex h-6 w-6 items-center justify-center rounded-full"
                  style={{
                    backgroundColor: active ? "var(--acc-soft)" : "transparent",
                  }}
                >
                  <span
                    aria-hidden="true"
                    className="h-2 rounded-full"
                    style={{
                      width: active ? "12px" : "6px",
                      backgroundColor: active ? "var(--acc-fg)" : "var(--line-2)",
                    }}
                  />
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={safeStep === 0}
              onClick={() => onStepChange(safeStep - 1)}
              className="sw-btn sw-btn-sm"
            >
              <ArrowLeft size={13} aria-hidden="true" />
              <span>{t("tutorial.back")}</span>
            </button>

            {isLastStep ? (
              <button
                type="button"
                onClick={onDismiss}
                className="sw-btn sw-btn-primary sw-btn-sm"
              >
                <Check size={13} aria-hidden="true" />
                <span>{t("tutorial.finish")}</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => onStepChange(safeStep + 1)}
                className="sw-btn sw-btn-primary sw-btn-sm"
              >
                <span>{t("tutorial.next")}</span>
                <ArrowRight size={13} aria-hidden="true" />
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
