import { ChevronDown } from "lucide-react";
import {
  Children,
  isValidElement,
  type ReactNode,
  type SelectHTMLAttributes,
} from "react";
import { cn } from "@/lib/utils";

function extractText(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(extractText).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) {
    return extractText(node.props.children);
  }
  return "";
}

function resolveSelectedLabel(
  children: ReactNode,
  value: SelectHTMLAttributes<HTMLSelectElement>["value"],
  defaultValue: SelectHTMLAttributes<HTMLSelectElement>["defaultValue"],
): string {
  const target =
    value !== undefined
      ? String(value)
      : defaultValue !== undefined
        ? String(defaultValue)
        : undefined;
  const options: { value: string; label: string }[] = [];

  const visit = (nodes: ReactNode) => {
    Children.forEach(nodes, (child) => {
      if (!isValidElement<{ value?: string | number; children?: ReactNode }>(child)) {
        return;
      }
      if (child.type === "option") {
        const label = extractText(child.props.children);
        const optValue =
          child.props.value !== undefined ? String(child.props.value) : label;
        options.push({ value: optValue, label });
      } else if (child.props.children) {
        visit(child.props.children);
      }
    });
  };
  visit(children);

  if (target !== undefined) {
    const match = options.find((opt) => opt.value === target);
    if (match) return match.label;
  }
  return options[0]?.label ?? "";
}

/**
 * Native `<select>` overlaid on a custom-styled visual trigger so every browser
 * (including Linux Chromium/WebView) renders a single accessible `<ChevronDown />`
 * while preserving native selection, keyboard navigation, and form semantics.
 */
export function Select({
  className,
  wrapperClassName,
  children,
  value,
  defaultValue,
  ...props
}: SelectHTMLAttributes<HTMLSelectElement> & { wrapperClassName?: string }) {
  const selectedLabel = resolveSelectedLabel(children, value, defaultValue);
  return (
    <div className={cn("relative", wrapperClassName)}>
      <select
        {...props}
        value={value}
        defaultValue={defaultValue}
        className="peer absolute inset-0 z-10 h-full w-full cursor-pointer opacity-0 disabled:cursor-not-allowed forced-colors:static forced-colors:opacity-100"
      >
        {children}
      </select>
      <div
        aria-hidden="true"
        className={cn(
          "pointer-events-none flex h-11 w-full items-center rounded-[12px] bg-[var(--bg-subtle)] pr-10 pl-3.5 text-[14px] text-[var(--ink)] peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--ink)] peer-disabled:opacity-50 forced-colors:hidden",
          className,
        )}
      >
        <span className="min-w-0 truncate">{selectedLabel}</span>
      </div>
      <ChevronDown
        className="pointer-events-none absolute top-1/2 right-3.5 h-4 w-4 -translate-y-1/2 text-[var(--ink-muted)] forced-colors:hidden"
        strokeWidth={2}
        aria-hidden="true"
      />
    </div>
  );
}
