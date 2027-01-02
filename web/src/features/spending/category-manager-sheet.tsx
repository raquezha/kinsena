"use client";

import { useEffect, useMemo, useState } from "react";
import { Search, ArrowRightLeft, Pencil } from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api, formatMoney } from "@/lib/api";
import type { CategorySummary } from "@/lib/types";

interface CategoryManagerSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onChanged: () => void;
}

export function CategoryManagerSheet({
  open,
  onOpenChange,
  onChanged,
}: CategoryManagerSheetProps) {
  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={onOpenChange}
      title="Categories"
      description="Manage your recorded Spending categories"
    >
      {open ? <CategoryManagerBody onChanged={onChanged} /> : null}
    </ResponsiveSheet>
  );
}

function CategoryManagerBody({ onChanged }: { onChanged: () => void }) {
  const [categories, setCategories] = useState<CategorySummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [selectedName, setSelectedName] = useState<string>("");
  const [mode, setMode] = useState<"rename" | "merge">("rename");
  const [renameTo, setRenameTo] = useState("");
  const [mergeTarget, setMergeTarget] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [feedback, setFeedback] = useState("");

  function applySelection(nextCat: CategorySummary | null, list: CategorySummary[]) {
    if (!nextCat) {
      setSelectedName("");
      setRenameTo("");
      setMergeTarget("");
      return;
    }
    setSelectedName(nextCat.name);
    setRenameTo(nextCat.name);
    const other = list.find(
      (c) => c.name.toLowerCase() !== nextCat.name.toLowerCase(),
    );
    setMergeTarget(other?.name ?? "");
  }

  async function refresh(preferredName?: string) {
    setLoading(true);
    try {
      const list = await api.get<CategorySummary[]>("/api/v1/spending/categories");
      setCategories(list);
      const targetName = preferredName ?? selectedName;
      const found =
        (targetName
          ? list.find((c) => c.name.toLowerCase() === targetName.toLowerCase())
          : undefined) ??
        list[0] ??
        null;
      applySelection(found, list);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not load categories.");
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    let alive = true;
    api
      .get<CategorySummary[]>("/api/v1/spending/categories")
      .then((list) => {
        if (!alive) return;
        setCategories(list);
        const first = list[0] ?? null;
        if (first) {
          setSelectedName(first.name);
          setRenameTo(first.name);
          const other = list.find(
            (c) => c.name.toLowerCase() !== first.name.toLowerCase(),
          );
          setMergeTarget(other?.name ?? "");
        }
      })
      .catch((err) => {
        if (alive) {
          setError(
            err instanceof Error ? err.message : "Could not load categories.",
          );
        }
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const selected = useMemo(
    () =>
      categories.find(
        (c) => c.name.toLowerCase() === selectedName.toLowerCase(),
      ) ?? null,
    [categories, selectedName],
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return categories;
    return categories.filter((c) => c.name.toLowerCase().includes(q));
  }, [categories, query]);

  const otherCategories = useMemo(() => {
    if (!selected) return [];
    return categories.filter(
      (c) => c.name.toLowerCase() !== selected.name.toLowerCase(),
    );
  }, [categories, selected]);

  async function confirmRename() {
    if (!selected || busy) return;
    const next = renameTo.trim();
    if (!next) {
      setError("Enter a category name.");
      return;
    }
    setBusy(true);
    setError("");
    setFeedback("");
    try {
      const res = await api.post<{ updatedCount: number; toCategory: string }>(
        "/api/v1/spending/categories/rename",
        { fromCategory: selected.name, toCategory: next },
      );
      setFeedback(
        `Renamed ${res.updatedCount} ${res.updatedCount === 1 ? "entry" : "entries"} to ${res.toCategory}.`,
      );
      await refresh(res.toCategory);
      onChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not rename category.");
    } finally {
      setBusy(false);
    }
  }

  async function confirmMerge() {
    if (!selected || busy) return;
    const target = mergeTarget.trim();
    if (!target) {
      setError("Choose a target category to merge into.");
      return;
    }
    setBusy(true);
    setError("");
    setFeedback("");
    try {
      const res = await api.post<{ movedCount: number; targetCategory: string }>(
        "/api/v1/spending/categories/merge",
        { sourceCategory: selected.name, targetCategory: target },
      );
      setFeedback(
        `Merged ${res.movedCount} ${res.movedCount === 1 ? "entry" : "entries"} into ${res.targetCategory}.`,
      );
      await refresh(res.targetCategory);
      onChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not merge category.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="relative">
        <Search
          className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-[var(--ink-muted)]"
          aria-hidden="true"
        />
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search categories"
          aria-label="Search categories"
          className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] pr-3.5 pl-10 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
        />
      </div>

      {feedback && (
        <p className="rounded-[12px] bg-[var(--bg-canvas)] px-3.5 py-2.5 text-[13px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)]">
          {feedback}
        </p>
      )}

      {error && (
        <p
          role="alert"
          className="rounded-[12px] bg-[var(--danger-soft)] px-3.5 py-2.5 text-[13px] font-medium text-[var(--danger)]"
        >
          {error}
        </p>
      )}

      <div className="max-h-[240px] overflow-y-auto rounded-[16px] bg-[var(--bg-surface)] ring-1 ring-inset ring-[var(--line)]">
        {loading && categories.length === 0 ? (
          <p className="px-4 py-6 text-center text-[13px] text-[var(--ink-muted)]">
            Loading categories...
          </p>
        ) : filtered.length === 0 ? (
          <p className="px-4 py-6 text-center text-[13px] text-[var(--ink-muted)]">
            {categories.length === 0
              ? "No recorded Spending categories yet."
              : "No categories match your search."}
          </p>
        ) : (
          <ul className="divide-y divide-[var(--line)]">
            {filtered.map((cat) => {
              const isSelected =
                selected?.name.toLowerCase() === cat.name.toLowerCase();
              return (
                <li key={cat.name}>
                  <button
                    type="button"
                    onClick={() => {
                      setError("");
                      applySelection(cat, categories);
                    }}
                    className={`flex min-h-12 w-full items-center justify-between gap-3 px-4 py-2.5 text-left transition-colors ${
                      isSelected
                        ? "bg-[var(--bg-canvas)]"
                        : "hover:bg-[var(--bg-subtle)]"
                    }`}
                  >
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[14px] font-semibold text-[var(--ink)]">
                        {cat.name}
                      </p>
                      <p className="tabular text-[12px] text-[var(--ink-muted)]">
                        {formatMoney(cat.netRecorded, cat.currency)}
                      </p>
                    </div>
                    <span className="shrink-0 text-[12px] font-semibold text-[var(--ink-secondary)]">
                      {cat.entryCount}{" "}
                      {cat.entryCount === 1 ? "entry" : "entries"}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      {selected && (
        <div className="space-y-3 rounded-[16px] bg-[var(--bg-canvas)] p-4 ring-1 ring-inset ring-[var(--line)]">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                setMode("rename");
                setError("");
              }}
              className={`inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-[13px] font-semibold transition-colors ${
                mode === "rename"
                  ? "bg-[var(--ink)] text-[var(--bg-surface)]"
                  : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)]"
              }`}
            >
              <Pencil className="size-3.5" aria-hidden="true" />
              Rename
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("merge");
                setError("");
              }}
              className={`inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-[13px] font-semibold transition-colors ${
                mode === "merge"
                  ? "bg-[var(--ink)] text-[var(--bg-surface)]"
                  : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)]"
              }`}
            >
              <ArrowRightLeft className="size-3.5" aria-hidden="true" />
              Merge
            </button>
          </div>

          {mode === "rename" ? (
            <div className="space-y-3">
              <label className="block space-y-1.5">
                <span className="text-[12px] font-medium text-[var(--ink-muted)]">
                  New name
                </span>
                <input
                  type="text"
                  value={renameTo}
                  maxLength={50}
                  onChange={(e) => setRenameTo(e.target.value)}
                  placeholder="Category name"
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-surface)] px-3.5 text-[14px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
                />
              </label>
              <p className="text-[12px] leading-relaxed text-[var(--ink-muted)]">
                Renames {selected.entryCount} existing{" "}
                {selected.entryCount === 1 ? "entry" : "entries"}. Amounts and
                dates stay unchanged.
              </p>
              <button
                type="button"
                disabled={busy}
                onClick={() => void confirmRename()}
                className="flex h-11 w-full items-center justify-center rounded-full bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {busy ? "Renaming..." : "Confirm rename"}
              </button>
            </div>
          ) : (
            <div className="space-y-3">
              <label className="block space-y-1.5">
                <span className="text-[12px] font-medium text-[var(--ink-muted)]">
                  Merge into
                </span>
                {otherCategories.length > 0 ? (
                  <select
                    value={mergeTarget}
                    onChange={(e) => setMergeTarget(e.target.value)}
                    className="h-11 w-full rounded-[12px] bg-[var(--bg-surface)] px-3.5 text-[14px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
                  >
                    {otherCategories.map((c) => (
                      <option key={c.name} value={c.name}>
                        {c.name} ({c.entryCount})
                      </option>
                    ))}
                  </select>
                ) : (
                  <input
                    type="text"
                    value={mergeTarget}
                    maxLength={50}
                    onChange={(e) => setMergeTarget(e.target.value)}
                    placeholder="Target category name"
                    className="h-11 w-full rounded-[12px] bg-[var(--bg-surface)] px-3.5 text-[14px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
                  />
                )}
              </label>
              <p className="text-[12px] leading-relaxed text-[var(--ink-muted)]">
                Moves {selected.entryCount} existing{" "}
                {selected.entryCount === 1 ? "entry" : "entries"} into{" "}
                {mergeTarget || "the target category"}. Totals, dates, and
                budget participation stay unchanged.
              </p>
              <button
                type="button"
                disabled={busy || !mergeTarget.trim()}
                onClick={() => void confirmMerge()}
                className="flex h-11 w-full items-center justify-center rounded-full bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {busy ? "Merging..." : "Confirm merge"}
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
