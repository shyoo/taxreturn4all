export interface PromotableAssetsResult {
	ok: boolean;
	files: string[];
	reason?: string;
}

export function findMatchingRcTags(options: {
	tags: Array<{ name: string; commit: string }>;
	commit: string;
	targetVersion: string;
}): string[];

export function validatePromotableAssets(
	sha256sumsText: string,
	coreVersion: string
): PromotableAssetsResult;
