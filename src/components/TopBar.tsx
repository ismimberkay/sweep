import { useTranslation } from "react-i18next";
import {
  Activity,
  BookOpen,
  Compass,
  Cpu,
  FolderSearch,
  Languages,
  Monitor,
  Moon,
  ShieldCheck,
  Sparkles,
  Sun,
} from "lucide-react";
import type { AppLocale, AppView, SystemOverview, ThemeMode } from "../types/sweep";
import { formatBytes } from "../lib/format";
import { BrandLogo } from "./BrandLogo";

export interface TopBarProps {
  overview: SystemOverview | null;
  view: AppView;
  discoveredCount: number;
  theme: ThemeMode;
  locale: AppLocale;
  onViewChange: (view: AppView) => void;
  onThemeToggle: () => void;
  onLocaleChange: (locale: AppLocale) => void;
  onOpenGuide: () => void;
  onStartTour?: () => void;
}

export function TopBar({
  overview,
  view,
  discoveredCount,
  theme,
  locale,
  onViewChange,
  onThemeToggle,
  onLocaleChange,
  onOpenGuide,
  onStartTour,
}: TopBarProps) {
  const { t } = useTranslation();
  const nextLocale: AppLocale = locale === "en" ? "tr" : "en";

  const navItems: { id: AppView; label: string; icon: typeof Activity }[] = [
    { id: "overview", label: t("nav.overview"), icon: Activity },
    { id: "explorer", label: t("nav.explorer"), icon: FolderSearch },
    { id: "ai_stores", label: t("nav.aiStores"), icon: Cpu },
    { id: "history_settings", label: t("nav.historySettings"), icon: ShieldCheck },
  ];

  const themeToggleLabel =
    theme === "dark" ? t("theme.switchToLight") : t("theme.switchToDark");

  return (
    <header
      className="flex shrink-0 select-none flex-wrap items-center justify-between gap-2.5 border-b px-4 py-2"
      style={{ backgroundColor: "var(--bg-panel)", borderColor: "var(--line-1)" }}
    >
      <div className="flex min-w-0 items-center gap-2.5">
        <BrandLogo size={32} className="shrink-0" />
        <span
          translate="no"
          className="text-[16px] font-bold tracking-[-0.025em]"
          style={{ color: "var(--ink-1)" }}
        >
          {t("app.name")}
        </span>

        {overview && (
          <span className="sw-badge sw-badge-neutral hidden sm:inline-flex">
            <Monitor size={11} aria-hidden="true" />
            <span>
              {overview.os_name} {overview.os_version} · {overview.arch}
            </span>
          </span>
        )}
      </div>

      <nav aria-label={t("app.primaryNav")} className="sw-seg-deck order-3 w-full justify-center overflow-x-auto lg:order-2 lg:w-auto">
        {navItems.map((nav) => {
          const Icon = nav.icon;
          const isActive = view === nav.id;
          return (
            <button
              key={nav.id}
              type="button"
              aria-current={isActive ? "page" : undefined}
              onClick={() => onViewChange(nav.id)}
              className={
                isActive ? "sw-seg-pill sw-seg-pill-active" : "sw-seg-pill"
              }
            >
              <Icon size={14} aria-hidden="true" />
              <span>{nav.label}</span>
              {nav.id === "explorer" && discoveredCount > 0 && (
                <span
                  className="tabular rounded-full px-1.5 py-0.5 text-[10.5px] font-semibold leading-none"
                  style={{
                    backgroundColor: isActive ? "var(--acc-bg)" : "var(--bg-panel)",
                    color: isActive ? "var(--acc-on-bg)" : "var(--ink-2)",
                  }}
                >
                  {discoveredCount}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="order-2 flex shrink-0 items-center gap-1.5 lg:order-3">
        {overview && (
          <span className="sw-badge sw-badge-acc hidden md:inline-flex tabular">
            <Sparkles size={11} aria-hidden="true" />
            <span>
              {t("app.reclaimedLifetime", {
                size: formatBytes(overview.lifetime_reclaimed_bytes, locale),
              })}
            </span>
          </span>
        )}

        <button
          type="button"
          className="sw-btn sw-btn-sm"
          onClick={() => onLocaleChange(nextLocale)}
          aria-label={`${t("app.language")}: ${locale.toUpperCase()} → ${nextLocale.toUpperCase()}`}
        >
          <Languages size={13} aria-hidden="true" />
          <span className="font-semibold uppercase">{locale}</span>
        </button>

        <button
          type="button"
          className="sw-btn sw-btn-sm px-2.5"
          onClick={onThemeToggle}
          aria-label={themeToggleLabel}
          title={themeToggleLabel}
        >
          {theme === "dark" ? (
            <Sun size={14} aria-hidden="true" />
          ) : (
            <Moon size={14} aria-hidden="true" />
          )}
        </button>

        {onStartTour && (
          <button
            type="button"
            className="sw-btn sw-btn-sm sw-btn-soft-acc"
            data-tour="topbar-tour"
            aria-label={t("app.tourAria")}
            title={t("app.tourAria")}
            onClick={onStartTour}
          >
            <Compass size={13} aria-hidden="true" />
            <span>{t("app.tour")}</span>
          </button>
        )}

        <button
          type="button"
          className="sw-btn sw-btn-sm"
          aria-label={t("app.guide")}
          onClick={onOpenGuide}
        >
          <BookOpen size={13} aria-hidden="true" />
          <span className="hidden xl:inline">{t("app.guide")}</span>
        </button>
      </div>
    </header>
  );
}
