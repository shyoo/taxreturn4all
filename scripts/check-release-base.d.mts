export interface ReleaseBaseFacts {
	trunk: string;
	trunkBranch: string;
	trunkAhead: number;
	trunkBehind: number;
	headBehind: number;
	trunkDirty: string[];
}

export function measure(
	repo: string,
	options?: {
		target?: string;
		fetch?: boolean;
	}
): ReleaseBaseFacts;

export function judge(
	facts: Pick<ReleaseBaseFacts, 'trunkAhead' | 'headBehind' | 'trunkDirty' | 'trunkBranch'>,
	target?: string
): string[];
