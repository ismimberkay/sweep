import { useTranslation } from "react-i18next";
import { GitBranch, HardDrive, Lock, Trash2 } from "lucide-react";
import { Modal } from "./Modal";

export interface GuideModalProps {
  open: boolean;
  onClose: () => void;
}

export function GuideModal({ open, onClose }: GuideModalProps) {
  const { t } = useTranslation();

  const rules = [
    { icon: Trash2, title: t("guide.rule1Title"), body: t("guide.rule1Body") },
    { icon: GitBranch, title: t("guide.rule2Title"), body: t("guide.rule2Body") },
    { icon: Lock, title: t("guide.rule3Title"), body: t("guide.rule3Body") },
    { icon: HardDrive, title: t("guide.rule4Title"), body: t("guide.rule4Body") },
  ];

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={t("guide.title")}
      subtitle={t("guide.intro")}
      closeLabel={t("app.close")}
      maxWidthClass="max-w-[600px]"
    >
      <div className="space-y-3">
        {rules.map((rule) => {
          const Icon = rule.icon;
          return (
            <div key={rule.title} className="sw-raised flex items-start gap-3 p-3.5">
              <div
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[7px]"
                style={{ backgroundColor: "var(--acc-soft)", color: "var(--acc-fg)" }}
              >
                <Icon size={16} aria-hidden="true" />
              </div>
              <div>
                <h3 className="text-[13.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                  {rule.title}
                </h3>
                <p className="mt-1 text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                  {rule.body}
                </p>
              </div>
            </div>
          );
        })}
      </div>
    </Modal>
  );
}
