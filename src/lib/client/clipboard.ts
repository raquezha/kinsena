/** Copy text to the clipboard; falls back for non-secure origins. */
export async function copyText(text: string): Promise<boolean> {
	try {
		if (navigator.clipboard?.writeText) {
			await navigator.clipboard.writeText(text);
			return true;
		}
	} catch {
		// Fall through to execCommand for non-HTTPS / older browsers.
	}
	return fallbackCopy(text);
}

function fallbackCopy(text: string): boolean {
	const area = document.createElement('textarea');
	area.value = text;
	area.setAttribute('readonly', '');
	area.style.position = 'fixed';
	area.style.opacity = '0';
	document.body.appendChild(area);
	area.select();
	area.setSelectionRange(0, area.value.length);
	const copied = document.execCommand('copy');
	document.body.removeChild(area);
	return copied;
}
