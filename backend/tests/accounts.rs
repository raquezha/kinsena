use kinsena_server::{accounts, db::Db};
use tempfile::TempDir;

#[test]
fn user_credentials_are_hashed_and_disabled_accounts_cannot_authenticate() {
	let dir = TempDir::new().unwrap();
	let path = dir.path().join("test.db");
	let db = Db::open(&path).unwrap();
	let password = "a long owner passphrase";
	accounts::create_user(&db, "person", password, "user", 1).unwrap();
	assert!(accounts::verify_password(&db, "PERSON", password).unwrap());
	assert!(!accounts::verify_password(&db, "person", "incorrect password").unwrap());
	assert!(!accounts::verify_password(&db, "missing", password).unwrap());
	assert!(accounts::create_user(&db, "person", password, "user", 2).is_err());
	db.with_conn(|conn| {
		let hash: String = conn
			.query_row(
				"SELECT password_hash FROM users WHERE username = 'person'",
				[],
				|r| r.get(0),
			)
			.map_err(|e| e.to_string())?;
		assert!(hash.starts_with("$argon2id$"));
		assert!(!hash.contains(password));
		conn.execute("UPDATE users SET enabled = 0", [])
			.map_err(|e| e.to_string())?;
		Ok(())
	})
	.unwrap();
	assert!(!accounts::verify_password(&db, "person", password).unwrap());
}
