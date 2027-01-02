"use client";

import { AmountField } from "@/components/amount-editor";

/**
 * Money input backed by the dedicated AmountEditor keypad.
 * Keeps the existing ScalingMoneyInput prop surface while guaranteeing no
 * mobile/tablet system keyboard ever appears for monetary amounts.
 */
export function ScalingMoneyInput({
  value,
  onChange,
  currency,
  placeholder = "0.00",
  error,
  id,
  className,
  label = "Enter amount",
  subtitle,
  allowZero = false,
  allowEmpty = false,
}: {
  value: string;
  onChange: (next: string) => void;
  currency: string;
  placeholder?: string;
  required?: boolean;
  error?: string | null;
  shakeKey?: number;
  id?: string;
  className?: string;
  label?: string;
  subtitle?: string;
  allowZero?: boolean;
  allowEmpty?: boolean;
}) {
  return (
    <AmountField
      id={id}
      value={value}
      onChange={onChange}
      currency={currency}
      placeholder={placeholder}
      label={label}
      subtitle={subtitle}
      allowZero={allowZero}
      allowEmpty={allowEmpty}
      error={error}
      className={className}
    />
  );
}
