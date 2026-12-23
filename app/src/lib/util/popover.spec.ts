import { describe, expect, it } from 'vitest';
import { computePopoverPosition } from './popover';

describe('computePopoverPosition', () => {
	it('places popover to the right of anchor when horizontal space permits', () => {
		const pos = computePopoverPosition(
			{ top: 320, left: 680, right: 702, bottom: 342 },
			{ width: 340, height: 110 },
			{ width: 1480, height: 960 }
		);

		expect(pos).toEqual({
			top: 312,
			left: 710,
			placement: 'right'
		});
	});

	it('right-aligns below anchor when horizontal space on the right is tight', () => {
		const pos = computePopoverPosition(
			{ top: 320, left: 1180, right: 1202, bottom: 342 },
			{ width: 340, height: 110 },
			{ width: 1480, height: 960 }
		);

		expect(pos).toEqual({
			top: 350,
			left: 862,
			placement: 'bottom'
		});
	});

	it('flips above anchor when near bottom and right edge of viewport', () => {
		const pos = computePopoverPosition(
			{ top: 860, left: 1180, right: 1202, bottom: 882 },
			{ width: 340, height: 120 },
			{ width: 1480, height: 960 }
		);

		expect(pos).toEqual({
			top: 732,
			left: 862,
			placement: 'top'
		});
	});

	it('clamps horizontally inside viewport margins on narrow screens', () => {
		const leftEdgePos = computePopoverPosition(
			{ top: 100, left: 40, right: 62, bottom: 122 },
			{ width: 340, height: 110 },
			{ width: 390, height: 844 }
		);
		expect(leftEdgePos.left).toBe(12);

		const rightEdgePos = computePopoverPosition(
			{ top: 100, left: 1460, right: 1482, bottom: 122 },
			{ width: 340, height: 110 },
			{ width: 1480, height: 960 }
		);
		expect(rightEdgePos.left).toBe(1480 - 12 - 340);
	});
});
