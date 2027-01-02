import test from "node:test";
import assert from "node:assert/strict";
import {
  appendKeypadToken,
  evaluateAmountExpression,
  formatCentsPlain,
} from "./amount-expression.ts";

test("evaluates plain and arithmetic expressions with exact centavo math", () => {
  assert.deepEqual(evaluateAmountExpression("420"), {
    ok: true,
    cents: 42000,
    hasOperator: false,
  });
  assert.deepEqual(evaluateAmountExpression("300 + 120"), {
    ok: true,
    cents: 42000,
    hasOperator: true,
  });
  assert.deepEqual(evaluateAmountExpression("500 - 80"), {
    ok: true,
    cents: 42000,
    hasOperator: true,
  });
  assert.deepEqual(evaluateAmountExpression("0.10 + 0.20"), {
    ok: true,
    cents: 30,
    hasOperator: true,
  });
  assert.deepEqual(evaluateAmountExpression("0.005"), {
    ok: true,
    cents: 1,
    hasOperator: false,
  });
  assert.equal(evaluateAmountExpression("10 - 20").ok, false);
  assert.equal(evaluateAmountExpression("0").ok, false);
  assert.equal(evaluateAmountExpression("0", { allowZero: true }).ok, true);
  assert.equal(evaluateAmountExpression("", { allowEmpty: true }).ok, true);
  assert.equal(formatCentsPlain(42050), "420.50");
});

test("keypad token rules prevent malformed decimals and duplicate operators", () => {
  let expr = "";
  expr = appendKeypadToken(expr, "3");
  expr = appendKeypadToken(expr, "0");
  expr = appendKeypadToken(expr, "0");
  expr = appendKeypadToken(expr, "+");
  expr = appendKeypadToken(expr, "-");
  assert.equal(expr, "300 - ");
  expr = appendKeypadToken(expr, "+");
  expr = appendKeypadToken(expr, "1");
  expr = appendKeypadToken(expr, "2");
  expr = appendKeypadToken(expr, "0");
  assert.equal(expr, "300 + 120");
  expr = appendKeypadToken(expr, ".");
  expr = appendKeypadToken(expr, ".");
  expr = appendKeypadToken(expr, "5");
  expr = appendKeypadToken(expr, "0");
  expr = appendKeypadToken(expr, "9");
  assert.equal(expr, "300 + 120.50");
  expr = appendKeypadToken(expr, "BACK");
  assert.equal(expr, "300 + 120.5");
  expr = appendKeypadToken(expr, "AC");
  assert.equal(expr, "");
});
