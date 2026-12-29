export function effectiveItemAmount(item: {
  decision: string;
  chosenAmount: number;
  fullAmount: number;
}): number {
  if (item.decision === "SKIPPED") return 0;
  if (item.decision === "PENDING") return item.fullAmount;
  return item.chosenAmount;
}
