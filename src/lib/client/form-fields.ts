export function str(fd: FormData, key: string): string {
	const v = fd.get(key);
	return typeof v === 'string' ? v : '';
}

export function optStr(fd: FormData, key: string): string | undefined {
	const v = str(fd, key).trim();
	return v === '' ? undefined : v;
}

export function num(fd: FormData, key: string): number {
	return Number(str(fd, key));
}

export function optNum(fd: FormData, key: string): number | null {
	const raw = str(fd, key).trim();
	if (!raw) return null;
	const n = Number(raw);
	return Number.isFinite(n) ? n : null;
}

export function flag(fd: FormData, key: string): boolean {
	return fd.getAll(key).some((raw) => {
		const v = typeof raw === 'string' ? raw.trim().toLowerCase() : '';
		return v === 'true' || v === '1' || v === 'on' || v === 'yes';
	});
}
