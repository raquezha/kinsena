"use client";

import * as Dialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Drawer } from "vaul";

interface ResponsiveSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  children: ReactNode;
  footer?: ReactNode;
  focusOnMobile?: boolean;
  mobileDialog?: boolean;
}

// Last element that received focus anywhere in the app. Used as a fallback
// opener when a sheet opens after focus already fell back to <body>.
let lastFocusedElement: HTMLElement | null = null;
if (typeof document !== "undefined") {
  document.addEventListener(
    "focusin",
    (event) => {
      const target = event.target;
      if (target instanceof HTMLElement && target !== document.body && !target.closest('[role="dialog"]')) {
        lastFocusedElement = target;
      }
    },
    true,
  );
}
function useViewportMode(): "mobile" | "tablet" | "desktop" {
  const [mode, setMode] = useState<"mobile" | "tablet" | "desktop">("mobile");

  useEffect(() => {
    const mqDesktop = window.matchMedia("(min-width: 1100px)");
    const mqTablet = window.matchMedia("(min-width: 768px)");
    const update = () => {
      if (mqDesktop.matches) setMode("desktop");
      else if (mqTablet.matches) setMode("tablet");
      else setMode("mobile");
    };
    update();
    mqDesktop.addEventListener("change", update);
    mqTablet.addEventListener("change", update);
    return () => {
      mqDesktop.removeEventListener("change", update);
      mqTablet.removeEventListener("change", update);
    };
  }, []);

  return mode;
}

export function ResponsiveSheet({
  open,
  onOpenChange,
  title,
  description,
  children,
  footer,
  focusOnMobile = false,
  mobileDialog = false,
}: ResponsiveSheetProps) {
  const mode = useViewportMode();
  // Sheets are opened from state (no Dialog.Trigger), so remember the opener
  // ourselves and hand focus back to it when the sheet closes. Some sheets are
  // keyed and mount already open (or unmount on close), so capture the opener
  // during the render that opens the sheet, before focus moves into it.
  const openerRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  useLayoutEffect(() => {
    if (open && !wasOpenRef.current && typeof document !== "undefined") {
      // Dialog.Content may have already moved focus inside the sheet on mount,
      // so prefer lastFocusedElement if activeElement is inside a dialog/drawer.
      const active = document.activeElement;
      const inOverlay =
        active instanceof HTMLElement &&
        Boolean(active.closest('[role="dialog"]'));
      if (active instanceof HTMLElement && active !== document.body && !inOverlay) {
        openerRef.current = active;
      } else if (lastFocusedElement?.isConnected) {
        openerRef.current = lastFocusedElement;
      }
    }
    wasOpenRef.current = open;
  }, [open]);

  const restoreFocus = useCallback((event?: Event) => {
    event?.preventDefault();
    const target = openerRef.current;
    if (!target || !target.isConnected) return;
    requestAnimationFrame(() => {
      if (target.isConnected) target.focus({ preventScroll: true });
    });
  }, []);

  useEffect(() => {
    if (!open && openerRef.current) {
      const target = openerRef.current;
      openerRef.current = null;
      requestAnimationFrame(() => {
        if (target.isConnected && document.activeElement === document.body) {
          target.focus({ preventScroll: true });
        }
      });
    }
  }, [open]);

  if (mode === "desktop" || mode === "tablet" || mobileDialog) {
    const contentClass =
      mode === "desktop"
        ? "surface-popover fixed inset-y-3 right-3 z-50 flex w-[420px] max-w-[calc(100vw-24px)] flex-col overflow-hidden outline-none"
        : mode === "tablet"
          ? "surface-popover fixed top-1/2 left-1/2 z-50 flex max-h-[86dvh] w-[520px] max-w-[calc(100vw-48px)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden outline-none"
          : "surface-popover fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100dvh-24px)] w-[calc(100vw-24px)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-[22px] outline-none";
    return (
      <Dialog.Root open={open} onOpenChange={onOpenChange}>
        <Dialog.Portal>
          <Dialog.Overlay className="fixed inset-0 z-40 bg-black/45" />
          <Dialog.Content className={contentClass} onCloseAutoFocus={restoreFocus}>
            <div className="flex items-start justify-between gap-4 border-b border-[var(--line)] px-6 pt-5 pb-4">
              <div className="min-w-0">
                <Dialog.Title className="text-[17px] font-semibold text-[var(--ink)]">
                  {title}
                </Dialog.Title>
                {description && (
                  <Dialog.Description className="mt-0.5 text-[13px] text-[var(--ink-muted)]">
                    {description}
                  </Dialog.Description>
                )}
              </div>
              <Dialog.Close
                aria-label="Close"
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
              >
                <X className="h-4 w-4" strokeWidth={2} />
              </Dialog.Close>
            </div>
            <div className="flex-1 overflow-y-auto overscroll-contain px-6 py-5">{children}</div>
            {footer && (
              <div className="border-t border-[var(--line)] bg-[var(--bg-surface)] px-6 py-4">
                {footer}
              </div>
            )}
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    );
  }

  return (
    <Drawer.Root open={open} onOpenChange={onOpenChange} autoFocus={focusOnMobile} repositionInputs>
      <Drawer.Portal>
        <Drawer.Overlay className="fixed inset-0 z-40 bg-black/45" />
        <Drawer.Content
          onCloseAutoFocus={restoreFocus}
          className="surface-popover fixed inset-x-0 bottom-0 z-50 flex max-h-[92dvh] flex-col rounded-b-none rounded-t-[24px] outline-none"
        >
          <div className="mx-auto mt-2.5 h-1 w-9 shrink-0 rounded-full bg-[var(--line-strong)]" />
          <div className="flex items-start justify-between gap-4 border-b border-[var(--line)] px-5 pt-3 pb-3.5">
            <div className="min-w-0">
              <Drawer.Title className="text-[17px] font-semibold text-[var(--ink)]">
                {title}
              </Drawer.Title>
              {description && (
                <Drawer.Description className="mt-0.5 text-[13px] text-[var(--ink-muted)]">
                  {description}
                </Drawer.Description>
              )}
            </div>
            <Drawer.Close
              aria-label="Close"
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-hover)]"
            >
              <X className="h-4 w-4" strokeWidth={2} />
            </Drawer.Close>
          </div>
          <div className="flex-1 overflow-y-auto overscroll-contain px-5 py-4">{children}</div>
          {footer && (
            <div className="border-t border-[var(--line)] bg-[var(--bg-surface)] px-5 pt-3 pb-[max(16px,env(safe-area-inset-bottom))]">
              {footer}
            </div>
          )}
        </Drawer.Content>
      </Drawer.Portal>
    </Drawer.Root>
  );
}
