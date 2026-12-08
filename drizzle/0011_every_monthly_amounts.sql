-- EVERY non-installment amounts used to mean "per payday". After monthly-split
-- they mean the monthly total (halved onto mid + end). Double existing rows once
-- so spawn keeps the same per-payday pesos users already entered.
UPDATE `template_items`
SET
	`default_amount` = CASE
		WHEN `default_amount` IS NULL THEN NULL
		ELSE `default_amount` * 2
	END,
	`minimum_amount` = CASE
		WHEN `minimum_amount` IS NULL THEN NULL
		ELSE `minimum_amount` * 2
	END
WHERE `fund_from` = 'EVERY'
	AND `installment_count` IS NULL;--> statement-breakpoint
-- Re-seed open, undecided checklist rows from the new monthly totals so current
-- paydays match mid/end shares (closed / decided history stays untouched).
UPDATE `route_items`
SET
	`full_amount` = COALESCE((
		SELECT CASE
			WHEN `t`.`default_amount` IS NULL THEN `route_items`.`full_amount`
			WHEN `p`.`cadence` = 'MID_MONTH' THEN (`t`.`default_amount` / 2)
			WHEN `p`.`cadence` = 'MONTH_END' THEN (`t`.`default_amount` - (`t`.`default_amount` / 2))
			ELSE `t`.`default_amount`
		END
		FROM `template_items` AS `t`
		INNER JOIN `paydays` AS `p` ON `p`.`id` = `route_items`.`payday_id`
		WHERE `t`.`id` = `route_items`.`template_id`
			AND `t`.`fund_from` = 'EVERY'
			AND `t`.`installment_count` IS NULL
			AND `p`.`is_closed` = 0
	), `route_items`.`full_amount`),
	`minimum_amount` = (
		SELECT CASE
			WHEN `t`.`minimum_amount` IS NULL THEN NULL
			WHEN `p`.`cadence` = 'MID_MONTH' THEN (`t`.`minimum_amount` / 2)
			WHEN `p`.`cadence` = 'MONTH_END' THEN (`t`.`minimum_amount` - (`t`.`minimum_amount` / 2))
			ELSE `t`.`minimum_amount`
		END
		FROM `template_items` AS `t`
		INNER JOIN `paydays` AS `p` ON `p`.`id` = `route_items`.`payday_id`
		WHERE `t`.`id` = `route_items`.`template_id`
			AND `t`.`fund_from` = 'EVERY'
			AND `t`.`installment_count` IS NULL
			AND `p`.`is_closed` = 0
	)
WHERE `decision` = 'PENDING'
	AND `template_id` IS NOT NULL
	AND EXISTS (
		SELECT 1
		FROM `template_items` AS `t`
		INNER JOIN `paydays` AS `p` ON `p`.`id` = `route_items`.`payday_id`
		WHERE `t`.`id` = `route_items`.`template_id`
			AND `t`.`fund_from` = 'EVERY'
			AND `t`.`installment_count` IS NULL
			AND `p`.`is_closed` = 0
	);
