-- Money in per payday: SALARY or OTHER (the label, e.g. 13th month, is in note). Any entry makes the
-- payday received. paydays.received_amount / received_at remain as a cache
-- (sum of entries / earliest received_at).
CREATE TABLE IF NOT EXISTS `payday_incomes` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`payday_id` integer NOT NULL,
	`amount` integer NOT NULL,
	`source` text(32) NOT NULL,
	`note` text(128),
	`received_at` text(32) NOT NULL,
	`created_at` integer NOT NULL,
	FOREIGN KEY (`payday_id`) REFERENCES `paydays`(`id`) ON UPDATE no action ON DELETE no action
);--> statement-breakpoint
CREATE INDEX IF NOT EXISTS `payday_incomes_payday_id_idx` ON `payday_incomes` (`payday_id`);--> statement-breakpoint
-- Every payday already marked received becomes one Salary entry so nothing is lost.
INSERT INTO `payday_incomes` (`payday_id`, `amount`, `source`, `note`, `received_at`, `created_at`)
SELECT `p`.`id`, COALESCE(`p`.`received_amount`, 0), 'SALARY', NULL, `p`.`received_at`, `p`.`created_at`
FROM `paydays` AS `p`
WHERE `p`.`received_at` IS NOT NULL
	AND NOT EXISTS (SELECT 1 FROM `payday_incomes` AS `i` WHERE `i`.`payday_id` = `p`.`id`);
