import { useEffect, useRef } from "react";

export type TriState = "checked" | "indeterminate" | "unchecked";

export interface TriStateCheckboxProps {
  state: TriState;
  onChange: () => void;
  ariaLabel: string;
  disabled?: boolean;
}

export function TriStateCheckbox({
  state,
  onChange,
  ariaLabel,
  disabled = false,
}: TriStateCheckboxProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (inputRef.current) {
      inputRef.current.indeterminate = state === "indeterminate";
    }
  }, [state]);

  return (
    <label className="inline-flex min-h-7 min-w-7 shrink-0 cursor-pointer items-center justify-center rounded-[6px] has-[:disabled]:cursor-not-allowed">
      <input
        ref={inputRef}
        type="checkbox"
        checked={state === "checked"}
        disabled={disabled}
        onChange={onChange}
        aria-label={ariaLabel}
        aria-checked={state === "indeterminate" ? "mixed" : state === "checked"}
        className="h-4 w-4 shrink-0 cursor-pointer rounded accent-[var(--acc-bg)] disabled:cursor-not-allowed disabled:opacity-45"
      />
    </label>
  );
}
