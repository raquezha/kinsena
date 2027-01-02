export type PaydayCadence = "MID_MONTH" | "MONTH_END" | "OTHER";
export type FundFrom = "BEFORE_DUE" | "MID_MONTH" | "MONTH_END" | "EVERY";
export type Decision = "PENDING" | "FULL" | "MINIMUM" | "CUSTOM" | "SKIPPED";
export type DestinationKind = "ACCOUNT" | "BILLER";
export type IncomeSource = "SALARY" | "OTHER";

export interface PayRule {
  daysOfMonth: [number, number];
  shortMonthPolicy: "LAST_DAY";
  shiftOnNonWorking: boolean;
  shift: "PREVIOUS" | "NEXT";
  weekendDays: number[];
  includeNationalHolidays: boolean;
  includeLocalHolidays: boolean;
}

export interface Settings {
  spendingEnabled: boolean;
  currency: string;
  midMonthSalary: number | null;
  monthEndSalary: number | null;
  payRule: PayRule;
}

export interface DestinationCurrencyBalance {
  currency: string;
  balance: number;
  transactionCount: number;
}

export interface Destination {
  id: number;
  name: string;
  kind: DestinationKind;
  openingBalance?: number;
  openingBalanceCurrencyKnown?: boolean;
  currentBalance?: number | null;
  currentBalanceCurrency?: string | null;
  balancesByCurrency?: DestinationCurrencyBalance[];
  isArchived: boolean;
  createdAt: number;
}

export interface TemplateItem {
  id: number;
  name: string;
  defaultAmount: number | null;
  minimumAmount: number | null;
  dueDay: number | null;
  fundFrom: FundFrom;
  destinationId: number | null;
  installmentCount: number | null;
  installmentsCompleted: number;
  installmentPerPayday: boolean;
  isActive: boolean;
  icon: string | null;
  isArchived: boolean;
  balanceSnapshot: number | null;
  balanceUpdatedAt: string | null;
  createdAt: number;
}

export interface Payday {
  id: number;
  title: string;
  cadence: PaydayCadence;
  scheduledDate: string;
  payDate: string;
  expectedAmount: number | null;
  receivedAmount: number | null;
  receivedAt: string | null;
  note: string | null;
  isClosed: boolean;
  currency: string | null;
  createdAt: number;
}

export type PayslipLineKind = "EARNING" | "DEDUCTION" | "SAVINGS";

export interface PayslipLine {
  label: string;
  amount: number;
  kind: PayslipLineKind;
  minutes?: number | null;
}

export interface PaydayIncome {
  id: number;
  paydayId: number;
  amount: number;
  source: IncomeSource;
  note: string | null;
  receivedAt: string;
  grossAmount?: number | null;
  breakdown?: PayslipLine[] | null;
  createdAt: number;
}

export interface RouteItem {
  id: number;
  paydayId: number | null;
  destinationId: number | null;
  name: string;
  fullAmount: number;
  fullAmountExpr: string | null;
  minimumAmount: number | null;
  chosenAmount: number;
  decision: Decision;
  decisionReason: string | null;
  dueDate: string | null;
  isDone: boolean;
  revision: number;
  sortOrder: number;
  templateId: number | null;
  icon: string | null;
  linkedTransactionId?: number | null;
  actualPaidAmount?: number | null;
  actualPaidCurrency?: string | null;
  paidOn?: string | null;
  paymentMethod?: string | null;
  hasKeptExpense?: boolean;
  keptExpenseAmount?: number | null;
}

export interface PaydaySummary {
  moneyIn: number;
  planned: number;
  routed: number;
  leftToRoute: number;
  effectivePlanned?: number;
  checkedAmount?: number;
  openAmount?: number;
  actualPaidTotal?: number | null;
  linkedPaymentCount?: number;
  mismatchedPaymentCount?: number;
  doneCount: number;
  openCount: number;
  blankCount: number;
}

export interface HistoryPaydayRow {
  id: number;
  title: string;
  cadence: PaydayCadence;
  scheduledDate: string;
  payDate: string;
  expectedAmount: number | null;
  currency: string | null;
  year: number;
  isClosed: boolean;
  received: number;
  checkedAllocations: number;
  actualPaid: number;
  free: number | null;
  isOverAllocated: boolean | null;
  hasRouting: boolean;
  hasMissingDetails: boolean;
  routingStatus?: "ROUTED" | "INCOME_ONLY" | "MISSING_DETAILS";
}

export interface HistoryMonthlyTotal {
  key: string;
  label: string;
  year: number;
  received: number;
  checkedAllocations: number;
  actualPaid: number;
  free: number | null;
  isOverAllocated: boolean | null;
  paydayCount: number;
  routedCount: number;
  incomeOnlyCount: number;
  missingRoutingCount?: number;
}

export interface HistoryDestinationRank {
  key: string;
  destinationId: number | null;
  name: string;
  amount: number;
  itemCount: number;
}

export interface HistoryCutoffBucket {
  cadence: PaydayCadence;
  label: string;
  paydayCount: number;
  receivedTotal: number;
  checkedTotal: number;
  averageReceived: number;
  averageChecked: number;
}

export interface HistoryCoverage {
  includedPaydayCount: number;
  finishedCount: number;
  openWithActivityCount: number;
  incomeOnlyCount: number;
  missingRoutingCount: number;
}

export interface HistoryYearlyTotal {
  year: number;
  received: number;
  checkedAllocations: number;
  actualPaid: number;
  free: number | null;
  paydayCount: number;
  finishedCount: number;
  missingRoutingCount: number;
}

export interface HistoryCurrencyTotal {
  currency: string;
  receivedTotal: number;
  checkedAllocationTotal: number;
  actualPaidTotal: number | null;
  freeTotal: number | null;
  paydayCount: number;
  finishedCount: number;
  freeRatePct: number | null;
}

export interface HistorySummary {
  selectedYear: number | null;
  selectedCurrency: string | null;
  availableYears: number[];
  availableCurrencies: string[];
  hasMixedCurrencies: boolean;
  unknownCurrencyCount: number;
  currencyTotals: HistoryCurrencyTotal[];
  receivedTotal: number | null;
  checkedAllocationTotal: number | null;
  actualPaidTotal: number | null;
  averageReceived: number | null;
  freeTotal: number | null;
  averageFree: number | null;
  isOverAllocated: boolean | null;
  freeRatePct: number | null;
  finishedCount: number;
  openWithActivityCount: number;
  coverage: HistoryCoverage;
  monthlyTotals: HistoryMonthlyTotal[];
  yearlyTotals: HistoryYearlyTotal[];
  destinationRanking: HistoryDestinationRank[];
  cutoffComparison: HistoryCutoffBucket[];
  paydays: HistoryPaydayRow[];
}

export interface PaydayDetail {
  spendingBudgetId: number | null;
  payday: Payday;
  items: RouteItem[];
  incomes: PaydayIncome[];
  summary?: PaydaySummary;
}

export interface Holiday {
  id: number;
  date: string;
  name: string;
  kind: "NATIONAL" | "LOCAL";
  createdAt: number;
}

export interface ActivityEvent {
  id: number;
  createdAt: number;
  action: string;
  paydayId: number | null;
  entityType: string;
  entityId: number | null;
  summary: string;
}

export type ResolvedBrandIcon =
  | { kind: "svg"; path: string; color: string }
  | { kind: "monogram"; label: string; color: string };

export interface ReviewUnitTotal {
  unit: string;
  expenseQuantity: string;
  returnQuantity: string;
  netQuantity: string;
  measuredCount: number;
  returnCount: number;
}

export interface ReviewCategorySummary {
  category: string;
  totalExpenses: number;
  totalRefunds: number;
  netRecorded: number;
  budgetIncludedNet: number;
  excludedNet: number;
  recordCount: number;
  expenseCount: number;
  refundCount: number;
  measuredCount: number;
  costOnlyCount: number;
  unitTotals: ReviewUnitTotal[];
  measurementKind: "USAGE" | "PURCHASED" | "MIXED" | "NONE";
}

export interface ReviewEntry {
  id: number;
  type: "EXPENSE" | "REFUND";
  amount: number;
  currency: string;
  category: string;
  merchant: string;
  note: string;
  paymentMethod: string | null;
  quantity: string | null;
  unit: string | null;
  billingPeriodStart: string | null;
  billingPeriodEnd: string | null;
  destinationId?: number | null;
  toDestinationId?: number | null;
  budgetId: number | null;
  routeItemId: number | null;
  detachedFromRouteItemId: number | null;
  source: string;
  occurredOn: string;
  revision: number;
  isMeasured: boolean;
  monthlyBasis: "BILLING_PERIOD" | "OCCURRED_ON" | "MULTI_MONTH_EXCLUDED";
  purchaseGroupId?: number | null;
  purchaseGroupTitle?: string | null;
}

export interface ReviewMonthlyBucket {
  key: string;
  label: string;
  year: number;
  month: number;
  isGap: boolean;
  recordCount: number;
  measuredCount: number;
  costOnlyCount: number;
  totalExpenses: number | null;
  totalRefunds: number | null;
  netRecorded: number | null;
  unit: string | null;
  netQuantity: string | null;
}

export interface SpendingReview {
  currency: string;
  availableCurrencies: string[];
  hasMixedCurrencies: boolean;
  selectedCategory: string | null;
  availableCategories: string[];
  availablePaymentMethods: string[];
  startDate: string | null;
  endDate: string | null;
  paymentMethod: string | null;
  dateBasis: string;
  totalExpenses: number;
  totalRefunds: number;
  netRecorded: number;
  budgetIncludedExpenses: number;
  budgetIncludedRefunds: number;
  budgetIncludedNet: number;
  excludedNet: number;
  recordCount: number;
  expenseCount: number;
  refundCount: number;
  measuredCount: number;
  costOnlyCount: number;
  multiMonthExcludedCount: number;
  unitTotals: ReviewUnitTotal[];
  categories: ReviewCategorySummary[];
  entries: ReviewEntry[];
  monthlySeries: ReviewMonthlyBucket[];
  trendEligible: boolean;
  trendUnit: string | null;
  trendThreshold: number;
  measuredPeriodCount: number;
  seriesTruncated: boolean;
  measurementKind: "USAGE" | "PURCHASED" | "MIXED" | "NONE";
}

export const FUND_FROM_LABELS: Record<FundFrom, string> = {
  BEFORE_DUE: "Before due date",
  MID_MONTH: "Mid-month",
  MONTH_END: "Month end",
  EVERY: "Split monthly",
};

export interface CategorySummary {
  name: string;
  entryCount: number;
  expenseCount: number;
  refundCount: number;
  netRecorded: number;
  lastOccurredOn: string;
  currency: string;
}

export interface MerchantSuggestion {
  label: string;
  category: string;
  paymentMethod: string | null;
  lastOccurredOn: string;
  entryCount: number;
}

export interface PaymentMethodSummary {
  name: string;
  entryCount: number;
  netRecorded: number;
  lastOccurredOn: string;
  lastCurrency: string;
  retired: boolean;
}

export interface SpendingSuggestions {
  categories: CategorySummary[];
  merchants: MerchantSuggestion[];
  paymentMethods: PaymentMethodSummary[];
}

export interface PurchaseGroupReceiptMeta {
  filename: string;
  mimeType: string;
  sizeBytes: number;
  createdAt: number;
}

export interface PurchaseGroupItem {
  id: number;
  type: "EXPENSE" | "REFUND";
  amount: number;
  currency: string;
  budgetId: number | null;
  purchaseGroupId: number | null;
  category: string;
  merchant: string;
  note: string;
  paymentMethod: string | null;
  quantity: string | null;
  unit: string | null;
  billingPeriodStart: string | null;
  billingPeriodEnd: string | null;
  occurredOn: string;
  revision: number;
}

export interface PurchaseGroup {
  id: number;
  title: string;
  occurredOn: string;
  paymentMethod: string | null;
  note: string;
  checkoutTotal: number | null;
  currency: string;
  itemCount: number;
  totalExpenses: number;
  totalRefunds: number;
  netRecorded: number;
  budgetIncludedNet: number;
  excludedNet: number;
  receipt: PurchaseGroupReceiptMeta | null;
  items: PurchaseGroupItem[];
  createdAt: number;
  updatedAt: number;
}
