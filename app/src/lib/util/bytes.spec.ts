import { describe, expect, it } from 'vitest';
import { base64ToBytes, bytesToBase64, readFileAsBase64 } from './bytes';

describe('bytes base64 helpers', () => {
	it('roundtrips arbitrary binary bytes and UTF-8 text', () => {
		const binary = new Uint8Array(256);
		for (let i = 0; i < 256; i += 1) binary[i] = i;
		expect(base64ToBytes(bytesToBase64(binary))).toEqual(binary);

		const text = 'Synthetic return UTF-8: café 日本語 §152';
		const utf8Bytes = new TextEncoder().encode(text);
		const decoded = new TextDecoder().decode(base64ToBytes(bytesToBase64(utf8Bytes)));
		expect(decoded).toBe(text);
	});

	it('roundtrips payloads larger than 64 KiB across multiple chunks', () => {
		const large = new Uint8Array(128 * 1024 + 37);
		for (let i = 0; i < large.length; i += 1) {
			large[i] = (i * 31 + 7) & 0xff;
		}
		const b64 = bytesToBase64(large);
		expect(base64ToBytes(b64)).toEqual(large);
	});

	it('reads a File into base64 via readFileAsBase64', async () => {
		const payload = new Uint8Array([0x25, 0x50, 0x44, 0x46, 0x2d, 0x31, 0x2e, 0x34]);
		const file = new File([payload], 'sample.pdf', { type: 'application/pdf' });
		const b64 = await readFileAsBase64(file);
		expect(b64).toBe(bytesToBase64(payload));
		expect(new TextDecoder().decode(base64ToBytes(b64))).toBe('%PDF-1.4');
	});
});
