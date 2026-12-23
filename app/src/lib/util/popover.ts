export interface PopoverAnchorRect {
	top: number;
	left: number;
	right: number;
	bottom: number;
}

export interface PopoverSize {
	width: number;
	height: number;
}

export interface ViewportSize {
	width: number;
	height: number;
}

export interface PopoverPosition {
	top: number;
	left: number;
	placement: 'right' | 'bottom' | 'top';
}

/**
 * Computes fixed viewport coordinates for a help popover anchored to its trigger
 * button. Prefers placing to the right on wide viewports so choices directly below
 * the question stay clickable; otherwise falls back to bottom/top with clamping.
 */
export function computePopoverPosition(
	anchor: PopoverAnchorRect,
	popover: PopoverSize,
	viewport: ViewportSize,
	gap = 8,
	margin = 12
): PopoverPosition {
	const spaceRight = viewport.width - margin - (anchor.right + gap);
	if (popover.width <= spaceRight) {
		const maxTop = Math.max(margin, viewport.height - margin - popover.height);
		const top = Math.round(Math.min(Math.max(margin, anchor.top - 8), maxTop));
		return { top, left: Math.round(anchor.right + gap), placement: 'right' };
	}

	const maxLeft = Math.max(margin, viewport.width - margin - popover.width);
	const left = Math.round(Math.min(Math.max(margin, anchor.right - popover.width), maxLeft));

	const spaceBelow = viewport.height - margin - (anchor.bottom + gap);
	const spaceAbove = anchor.top - gap - margin;
	const preferBottom = popover.height <= spaceBelow || spaceBelow >= spaceAbove;

	if (preferBottom) {
		const maxTop = Math.max(margin, viewport.height - margin - popover.height);
		const top = Math.round(Math.min(Math.max(margin, anchor.bottom + gap), maxTop));
		return { top, left, placement: 'bottom' };
	}

	const top = Math.round(Math.max(margin, anchor.top - gap - popover.height));
	return { top, left, placement: 'top' };
}
