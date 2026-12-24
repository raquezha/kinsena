import { createContext, useContext } from "react";

export const SpendingPreference = createContext<{
  enabled: boolean;
  setEnabled: (enabled: boolean) => void;
} | null>(null);

export function useSpendingPreference() {
  const pref = useContext(SpendingPreference);
  if (!pref) throw new Error("Missing SpendingPreference provider");
  return pref;
}
