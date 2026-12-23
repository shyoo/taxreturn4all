/**
 * Encode a byte array as standard base64, chunked in 32 KiB slices so large
 * PDFs and `.t4a` archives never hit `Function.prototype.apply` stack limits.
 */
export function bytesToBase64(bytes: Uint8Array): string {
	const CHUNK_SIZE = 0x8000;
	let binary = '';
	for (let offset = 0; offset < bytes.length; offset += CHUNK_SIZE) {
		const slice = bytes.subarray(offset, offset + CHUNK_SIZE);
		binary += String.fromCharCode(...slice);
	}
	return btoa(binary);
}

/**
 * Decode a standard base64 string into raw bytes.
 */
export function base64ToBytes(b64: string): Uint8Array {
	const binary = atob(b64);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i += 1) {
		bytes[i] = binary.charCodeAt(i);
	}
	return bytes;
}

/**
 * Read a browser/mobile `File` object into a base64-encoded string.
 */
export async function readFileAsBase64(file: File): Promise<string> {
	const buffer = await file.arrayBuffer();
	return bytesToBase64(new Uint8Array(buffer));
}

/**
 * Trigger a browser/WebView file download from raw bytes using a temporary object URL.
 */
export function downloadBytesAsFile(bytes: Uint8Array, filename: string, mimeType: string): void {
	const copy = new Uint8Array(bytes.byteLength);
	copy.set(bytes);
	const blob = new Blob([copy], { type: mimeType });
	const url = URL.createObjectURL(blob);
	const anchor = document.createElement('a');
	anchor.href = url;
	anchor.download = filename;
	anchor.style.display = 'none';
	document.body.appendChild(anchor);
	try {
		anchor.click();
	} finally {
		anchor.remove();
		// Defer revocation slightly in case the browser reads the blob asynchronously.
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}
}
